//! Bubblegum's own engine: Persian and English behind one model.
//!
//! Persian runs on tinyasr on the CPU. English runs on Parakeet through
//! transcribe.cpp when it has been downloaded, else on tinyasr's small
//! English/Persian model. In Auto, that small model reads the first moments
//! of speech both ways and the reading it's surer of picks the language; until it has, the Persian text is what
//! the preview shows. It goes on listening after that: someone who changes language, or was
//! heard wrong at first, gets the other engine from there on. Each engine is loaded the first time it's needed, so
//! someone who only speaks one language never pays memory for the other.

use super::protocol::{write_message, LoadedInfo, Request, Response};
use log::{info, warn};
use std::io::{self, Write};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};
use tinyasr::{lid, Event, Models, Options, Session as TinySession, Transcription, Word};
use transcribe_cpp::{
    Backend, Capabilities, Model, ModelOptions, RunOptions, Session, StreamText, StreamUpdate,
    TimestampKind, Transcript,
};

pub const ARCH: &str = "bubblegum-duo";

const RATE: usize = 16_000;
/// An English dictation up to this long gets its final text from one pass over
/// all of it: better than the live text, and still instant.
const FULL_PASS: usize = 25 * RATE;
/// How long the end of a dictation may wait for the English model, if it was
/// still loading.
const LOAD_GRACE: Duration = Duration::from_millis(700);
/// When Auto compares the languages, in seconds of audio, and the lead English
/// needs there to be chosen, or to fall below for Persian to be. In between,
/// it listens on. Tuned on 263 clips (bench/policy.py): 3 went wrong, and it
/// took 1.6 s on average.
const CHECKS: [(f32, f32, f32); 4] = [
    (1.2, 0.40, -0.35),
    (2.0, 0.15, 0.0),
    (3.2, 0.0, -0.10),
    (5.0, -0.10, -0.10),
];
/// In Auto the language is looked at again after every stretch of speech: at
/// least this long and then a pause, or the longest.
const STRETCH: std::ops::RangeInclusive<usize> = 3 * RATE..=6 * RATE;
/// The lead that changes the language in the middle of a dictation. Over 1,200
/// stretches (bench/src/bin/stretch.rs) none was on the wrong side of it.
const TURN: f32 = 0.12;
/// The same at the end, for a last stretch that may be short.
const LAST_TURN: f32 = 0.5;
const MIN_TURN_PIECES: usize = 6;
/// Fewer recognized pieces than this say nothing about the language yet.
const MIN_PIECES: usize = 3;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Lang {
    Fa,
    En,
}

impl Lang {
    fn code(self) -> &'static str {
        match self {
            Self::Fa => "fa",
            Self::En => "en",
        }
    }

    fn of(options: &RunOptions) -> Option<Self> {
        match options.language.as_deref()? {
            "fa" => Some(Self::Fa),
            code if code.starts_with("en") => Some(Self::En),
            _ => None,
        }
    }
}

struct Parakeet {
    session: Session,
    path: PathBuf,
}

/// The English model loads beside a running dictation: the first load after
/// an install compiles GPU code and can take many seconds.
enum English {
    Unloaded,
    Loading(Receiver<Option<Parakeet>>),
    Ready(Parakeet),
    /// Not tried again by this process.
    Failed,
}

pub struct Duo {
    dir: PathBuf,
    backend: Backend,
    detector: lid::Model,
    fa: Option<Models>,
    small_en: Option<Models>,
    english: English,
}

/// Whether `path` is Bubblegum's own model.
pub fn is_duo(path: &Path) -> bool {
    path.extension().is_some_and(|ext| ext == "tzf")
}

impl Duo {
    pub fn load(path: &Path, backend: Backend) -> Result<(Self, LoadedInfo), String> {
        let dir = path.parent().ok_or("model has no folder")?.to_path_buf();
        let read = |name: &str| {
            std::fs::read(dir.join(name)).map_err(|e| format!("Failed to read {name}: {e}"))
        };
        let mut detector = lid::Model::from_bytes(&read("tinylid.bin")?)
            .map_err(|e| format!("Failed to load the language detector: {e}"))?;
        detector
            .set_vad(&read("silero_vad.onnx")?)
            .map_err(|e| format!("Failed to load the voice detector: {e}"))?;
        let mut duo = Self {
            dir,
            backend,
            detector,
            fa: None,
            small_en: None,
            english: English::Unloaded,
        };
        // Fails here, not in the middle of a dictation, if the file is bad.
        duo.tiny(Lang::Fa)?;
        let info = LoadedInfo {
            arch: ARCH.into(),
            variant: ARCH.into(),
            backend: "cpu".into(),
            device: "CPU".into(),
            device_uuid: None,
            // English may run on the GPU: a crash there is retried without it.
            on_gpu: backend != Backend::Cpu,
            capabilities: Capabilities {
                native_sample_rate: RATE as i32,
                languages: vec!["fa".into(), "en".into()],
                translate_target_languages: Vec::new(),
                max_timestamp_kind: TimestampKind::None,
                supports_language_detect: true,
                supports_translate: false,
                supports_streaming: true,
                supports_spec_decode: false,
                max_audio_ms: 0,
            },
            supports_initial_prompt: false,
            supports_long_form: true,
            supports_vocabulary: true,
        };
        Ok((duo, info))
    }

    fn tiny(&mut self, lang: Lang) -> Result<&Models, String> {
        let (slot, file) = match lang {
            Lang::Fa => (&mut self.fa, "fa.tzf"),
            Lang::En => (&mut self.small_en, "en-fa.tzf"),
        };
        if slot.is_none() {
            let started = Instant::now();
            let mut models =
                Models::load_file(self.dir.join(file), self.dir.join("silero_vad.onnx"))
                    .map_err(|e| format!("Failed to load {file}: {e}"))?;
            // Only the wait after letting go uses them; listening takes one.
            models.set_threads(4);
            info!("Loaded {file} in {:?}", started.elapsed());
            *slot = Some(models);
        }
        Ok(slot.as_ref().expect("just loaded"))
    }

    /// Starts loading Parakeet if it's on disk and nothing has yet.
    fn prepare_english(&mut self) {
        // Deleted since: it would still work from memory, but was removed on
        // purpose.
        if matches!(&self.english, English::Ready(p) if !p.path.exists()) {
            self.english = English::Unloaded;
        }
        if !matches!(self.english, English::Unloaded) {
            return;
        }
        let Some(path) = crate::managers::model::english_model_path() else {
            return;
        };
        let backend = self.backend;
        let (done, loaded) = mpsc::channel();
        let spawned = std::thread::Builder::new()
            .name("load-english".into())
            .spawn(move || {
                let started = Instant::now();
                let options = ModelOptions {
                    backend,
                    ..Default::default()
                };
                let model = Model::load_with(&path, &options).and_then(|model| model.session());
                let model = match model {
                    Ok(session) => {
                        info!("Loaded the English model in {:?}", started.elapsed());
                        Some(Parakeet { session, path })
                    }
                    Err(e) => {
                        warn!("The English model didn't load, using the small one: {e}");
                        None
                    }
                };
                let _ = done.send(model);
            });
        self.english = match spawned {
            Ok(_) => English::Loading(loaded),
            Err(_) => English::Failed,
        };
    }

    /// Parakeet, if it's ready within `patience`.
    fn parakeet(&mut self, patience: Duration) -> Option<&mut Session> {
        self.prepare_english();
        if let English::Loading(loaded) = &self.english {
            match loaded.recv_timeout(patience) {
                Ok(Some(model)) => self.english = English::Ready(model),
                Ok(None) | Err(mpsc::RecvTimeoutError::Disconnected) => {
                    self.english = English::Failed;
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {}
            }
        }
        match &mut self.english {
            English::Ready(p) => Some(&mut p.session),
            _ => None,
        }
    }

    /// Transcribes a whole recording.
    pub fn run(&mut self, pcm: &[f32], options: &RunOptions) -> Result<Transcript, String> {
        let parts = match Lang::of(options) {
            Some(lang) => vec![(lang, 0..pcm.len())],
            None => self.languages(pcm),
        };
        let mut text = String::new();
        let mut spoken = Spoken::default();
        for (lang, range) in parts {
            spoken.add(lang, range.len());
            // No live text is waiting on this, so give the best model the time.
            let part =
                self.run_in(lang, &pcm[range], &options.vocabulary, Duration::from_secs(30))?;
            append_part(&mut text, &part);
        }
        let lang = spoken.most();
        Ok(Transcript {
            raw_text: text.clone(),
            text,
            language: Some(lang.code().into()),
            ..Default::default()
        })
    }

    /// Which language is spoken where in a whole recording.
    fn languages(&mut self, pcm: &[f32]) -> Vec<(Lang, Range<usize>)> {
        let Ok(models) = self.tiny(Lang::En).map(|_| ()).and_then(|()| {
            self.small_en.as_ref().ok_or_else(String::new)
        }) else {
            return vec![(Lang::Fa, 0..pcm.len())];
        };
        let first = speech_head(&self.detector, pcm)
            .and_then(|head| Some(verdict(head.len(), english_lead(models, head, 1)?)))
            .unwrap_or(Lang::Fa);
        let mut parts = vec![(first, 0..0)];
        let mut from = 0;
        while from < pcm.len() {
            let rest = &pcm[from..];
            let length = (*STRETCH.start()..rest.len())
                .step_by(RATE / 8)
                .find(|&n| stretch_ends(&rest[..n]))
                .unwrap_or(rest.len());
            let (now, part) = parts.last_mut().expect("starts with one");
            match turn(models, *now, &rest[..length], length == rest.len()) {
                Some(lang) => parts.push((lang, from..from + length)),
                None => part.end = from + length,
            }
            from += length;
        }
        parts.retain(|(_, range)| !range.is_empty());
        parts
    }

    fn run_parakeet(&mut self, pcm: &[f32], patience: Duration) -> Option<String> {
        let started = Instant::now();
        match self.parakeet(patience)?.run(pcm, &parakeet_options()) {
            Ok(transcript) => {
                info!(
                    "English pass over {:.1}s took {:?}",
                    pcm.len() as f32 / RATE as f32,
                    started.elapsed()
                );
                Some(transcript.text.trim().to_string()).filter(|text| !text.is_empty())
            }
            Err(e) => {
                warn!("The English model failed, using the small one: {e}");
                self.english = English::Failed;
                None
            }
        }
    }

    fn run_in(
        &mut self,
        lang: Lang,
        pcm: &[f32],
        words: &[String],
        patience: Duration,
    ) -> Result<String, String> {
        if lang == Lang::En {
            if let Some(text) = self.run_parakeet(pcm, patience) {
                return Ok(text);
            }
        }
        let mut job = Transcription::new(self.tiny(lang)?, lang.code(), tinyasr::DEFAULT_BEAM)?;
        job.set_context_phrases(&phrases(words), 0.0);
        job.push(pcm);
        job.finish();
        let mut text = String::new();
        for words in job.by_ref() {
            append(&mut text, &words);
        }
        Ok(text)
    }

    /// Serves one live dictation, from after its `StreamBegin` was answered
    /// to its `Finalize` or `StreamReset`.
    pub fn serve(
        &mut self,
        run: &RunOptions,
        mut next: impl FnMut() -> Option<(Request, Vec<f32>)>,
        output: &mut impl Write,
    ) -> io::Result<()> {
        let mut live = Live::new(Lang::of(run), run.vocabulary.clone());
        if !live.decided {
            // Before the first audio, so no answer waits for it.
            self.tiny(Lang::En).map_err(io::Error::other)?;
        }
        loop {
            // Each engine is borrowed by its session, so one at a time.
            let gpu_english = live.engine == Lang::En && self.parakeet(Duration::ZERO).is_some();
            if !gpu_english {
                self.tiny(live.engine).map_err(io::Error::other)?;
            }
            let judge = self.small_en.as_ref().map(|models| Judge {
                models,
                voice: &self.detector,
            });
            let step = match (live.engine, &mut self.english) {
                (Lang::En, English::Ready(p)) => {
                    serve_parakeet(&mut p.session, judge, &mut live, &mut next, output)?
                }
                (lang, _) => {
                    let models = match lang {
                        Lang::Fa => self.fa.as_ref(),
                        Lang::En => self.small_en.as_ref(),
                    };
                    let models = models.expect("just loaded");
                    serve_tiny(models, judge, &mut live, &mut next, output)?
                }
            };
            match step {
                Step::Done => return Ok(()),
                Step::Switch(lang) => live.start(lang),
                Step::Turn(lang, text) => {
                    let said = live.stretch_at - live.from;
                    let better = match live.engine {
                        Lang::En if (RATE..=live.english.len()).contains(&said) => {
                            self.run_parakeet(&live.english[..said], Duration::ZERO)
                        }
                        _ => None,
                    };
                    live.turn_to(lang, &better.unwrap_or(text));
                }
                Step::Finish(text) => {
                    let better = match live.engine {
                        Lang::En if !live.english.is_empty() => {
                            self.run_parakeet(&live.english, LOAD_GRACE)
                        }
                        _ => None,
                    };
                    let text = better.unwrap_or(text);
                    return write_message(output, &live.finalized(text), None);
                }
            }
        }
    }
}

/// One dictation, across a change of engine.
struct Live {
    engine: Lang,
    /// Nobody chose a language, so it may change.
    auto: bool,
    decided: bool,
    /// The text of the engines before this one, and how long each was used.
    earlier: String,
    spoken: Spoken,
    /// The sample this engine began at.
    from: usize,
    /// What was said since the language was last looked at, from which sample,
    /// and this engine's text by then.
    stretch: Vec<f32>,
    stretch_at: usize,
    stretch_text: String,
    check: usize,
    /// Not before this many samples: looking for speech costs a little.
    ask_at: usize,
    /// All audio until the language is decided, to replay it to the engine
    /// that turns out to be the right one.
    heard: Vec<f32>,
    /// What the English engine heard, while it's short enough for a full pass.
    english: Vec<f32>,
    samples: usize,
    words: Vec<String>,
    /// A request that arrived but wasn't answered before an engine change.
    waiting: Option<Request>,
    shown: StreamText,
    revision: i32,
}

enum Step {
    Done,
    /// The language of the dictation so far, now that it's known.
    Switch(Lang),
    /// The language changed; this is the text before that.
    Turn(Lang, String),
    /// The recording ended with this text; it still has to be answered.
    Finish(String),
}

impl Live {
    fn new(lang: Option<Lang>, words: Vec<String>) -> Self {
        Self {
            engine: lang.unwrap_or(Lang::Fa),
            auto: lang.is_none(),
            decided: lang.is_some(),
            earlier: String::new(),
            spoken: Spoken::default(),
            from: 0,
            stretch: Vec::new(),
            stretch_at: 0,
            stretch_text: String::new(),
            check: 0,
            ask_at: 0,
            heard: Vec::new(),
            english: Vec::new(),
            samples: 0,
            words,
            waiting: None,
            shown: StreamText::default(),
            revision: 0,
        }
    }

    fn seconds(&self) -> f32 {
        self.samples as f32 / RATE as f32
    }

    /// Notes new audio.
    fn hear(&mut self, pcm: &[f32]) {
        self.samples += pcm.len();
        if !self.decided {
            self.heard.extend_from_slice(pcm);
        } else if self.engine == Lang::En {
            // Past the limit it's dropped, and stays dropped.
            if self.samples - self.from <= FULL_PASS {
                self.english.extend_from_slice(pcm);
            } else {
                self.english = Vec::new();
            }
        }
        if self.auto && self.decided {
            self.stretch.extend_from_slice(pcm);
        }
    }

    /// Goes on with the engine that turned out to be the right one from the
    /// beginning.
    fn start(&mut self, lang: Lang) {
        self.engine = lang;
        self.stretch_at = self.samples;
    }

    /// Goes on in another language from where the last stretch began; `text`
    /// is what was said in this one.
    fn turn_to(&mut self, lang: Lang, text: &str) {
        append_part(&mut self.earlier, text);
        self.spoken.add(self.engine, self.stretch_at - self.from);
        info!("Now {} from {:.1}s", lang.code(), self.stretch_at as f32 / RATE as f32);
        self.engine = lang;
        self.from = self.stretch_at;
        self.english = Vec::new();
        self.heard = std::mem::take(&mut self.stretch);
        self.stretch_at = self.samples;
        self.stretch_text = String::new();
    }

    /// The language to change to, if a stretch of speech just ended and was in
    /// the other one. `text`: what this engine has written so far.
    fn turns(&mut self, judge: Option<Judge>, text: &str, last: bool) -> Option<Lang> {
        if !(last || stretch_ends(&self.stretch)) {
            return None;
        }
        if let Some(lang) = turn(judge?.models, self.engine, &self.stretch, last) {
            return Some(lang);
        }
        self.stretch.clear();
        self.stretch_at = self.samples;
        self.stretch_text = text.to_string();
        None
    }

    /// The audio to replay into the engine about to start.
    fn replay(&mut self) -> Vec<f32> {
        let audio = std::mem::take(&mut self.heard);
        if self.engine == Lang::En && self.decided && self.samples - self.from <= FULL_PASS {
            self.english = audio.clone();
        }
        audio
    }

    /// The language to change to, if it's time to ask and the answer isn't
    /// the engine already running. `last`: no more audio is coming.
    fn decide(&mut self, judge: Option<Judge>, last: bool) -> Option<Lang> {
        if self.decided || self.heard.is_empty() {
            return None;
        }
        let judge = judge?;
        let (at, english, persian) = CHECKS[self.check.min(CHECKS.len() - 1)];
        let due = self.heard.len() as f32 >= at * RATE as f32 && self.samples >= self.ask_at;
        if !last && !due {
            return None;
        }
        // Silence so far: ask again once more is heard, about what follows it.
        let Some(head) = speech_head(judge.voice, &self.heard) else {
            self.ask_at = self.samples + RATE / 2;
            let quiet = self.heard.len().saturating_sub(RATE);
            self.heard.drain(..quiet);
            return None;
        };
        if !last && (head.len() as f32) < at * RATE as f32 {
            self.ask_at = self.samples + (at * RATE as f32) as usize - head.len();
            return None;
        }
        let final_check = last || self.check + 1 >= CHECKS.len();
        self.check += 1;
        let lead = english_lead(judge.models, head, if final_check { 1 } else { MIN_PIECES });
        let lang = match lead {
            Some(lead) if final_check => verdict(head.len(), lead),
            Some(lead) if lead > english => Lang::En,
            Some(lead) if lead < persian => Lang::Fa,
            None if final_check => Lang::Fa,
            _ => return None,
        };
        info!(
            "Heard {} (lead {:.2}) after {:.1}s",
            lang.code(),
            lead.unwrap_or(0.0),
            self.seconds()
        );
        self.decided = true;
        self.stretch_at = self.samples;
        if lang == self.engine {
            self.heard = Vec::new();
            return None;
        }
        Some(lang)
    }

    fn update(&mut self, committed: String, tentative: String, last: bool) -> StreamUpdate {
        let committed_changed = committed != self.shown.committed;
        let tentative_changed = tentative != self.shown.tentative;
        if committed_changed || tentative_changed {
            self.revision += 1;
            self.shown = StreamText {
                full: format!("{committed}{tentative}"),
                committed,
                tentative,
            };
        }
        let received = (self.samples * 1000 / RATE) as i64;
        StreamUpdate {
            result_changed: committed_changed || tentative_changed,
            is_final: last,
            revision: self.revision,
            input_received_ms: received,
            audio_committed_ms: received,
            buffered_ms: 0,
            committed_changed,
            tentative_changed,
        }
    }

    fn fed(&mut self, committed: String, tentative: String) -> Response {
        let (committed, tentative) = if committed.is_empty() {
            let gap = if self.earlier.is_empty() || tentative.is_empty() { "" } else { " " };
            (self.earlier.clone(), format!("{gap}{}", tentative.trim_start()))
        } else {
            let mut whole = self.earlier.clone();
            append_part(&mut whole, &committed);
            (whole, tentative)
        };
        let update = self.update(committed, tentative, false);
        let text = update.result_changed.then(|| self.shown.clone());
        Response::Fed { update, text }
    }

    fn finalized(&mut self, text: String) -> Response {
        self.spoken.add(self.engine, self.samples - self.from);
        let mut whole = std::mem::take(&mut self.earlier);
        append_part(&mut whole, &text);
        let update = self.update(whole, String::new(), true);
        Response::Finalized {
            update,
            text: self.shown.clone(),
            language: Some(self.spoken.most().code().into()),
        }
    }
}

/// How much was said in each language, in samples.
#[derive(Default)]
struct Spoken {
    fa: usize,
    en: usize,
}

impl Spoken {
    fn add(&mut self, lang: Lang, samples: usize) {
        match lang {
            Lang::Fa => self.fa += samples,
            Lang::En => self.en += samples,
        }
    }

    fn most(&self) -> Lang {
        if self.en > self.fa {
            Lang::En
        } else {
            Lang::Fa
        }
    }
}

/// Whether `audio` is a stretch to look at: long enough and ending in a pause,
/// or as long as one gets.
fn stretch_ends(audio: &[f32]) -> bool {
    let power = |x: &[f32]| x.iter().map(|v| v * v).sum::<f32>() / x.len().max(1) as f32;
    audio.len() >= *STRETCH.end()
        || (audio.len() >= *STRETCH.start()
            && power(&audio[audio.len() - RATE / 5..]) < 0.05 * power(audio))
}

/// The other language, if `stretch` is clearly in it. `last`: the recording
/// ends with it, so it can be short.
fn turn(models: &Models, now: Lang, stretch: &[f32], last: bool) -> Option<Lang> {
    if stretch.len() < 3 * RATE / 2 {
        return None;
    }
    let short = last && stretch.len() < *STRETCH.start();
    let line = if short { LAST_TURN } else { TURN };
    let lead = english_lead(models, stretch, MIN_TURN_PIECES)?;
    match now {
        Lang::Fa if lead > line => Some(Lang::En),
        Lang::En if lead < -line => Some(Lang::Fa),
        _ => None,
    }
}

/// Appends what was said in another language.
fn append_part(text: &mut String, part: &str) {
    let part = part.trim();
    if !text.is_empty() && !part.is_empty() {
        text.push(' ');
    }
    text.push_str(part);
}

/// What tells Persian from English.
#[derive(Clone, Copy)]
struct Judge<'a> {
    /// The small model that knows both.
    models: &'a Models,
    voice: &'a lid::Model,
}

/// `audio` from where speech starts, at most as much as the last check reads.
/// `None`: nobody spoke.
fn speech_head<'a>(voice: &lid::Model, audio: &'a [f32]) -> Option<&'a [f32]> {
    let look = &audio[..audio.len().min(30 * RATE)];
    let (start, _) = *voice.speech_ranges(look)?.first()?;
    let most = (CHECKS[CHECKS.len() - 1].0 * RATE as f32) as usize;
    let end = audio.len().min(start + most);
    Some(&audio[start..end])
}

/// How much surer the small model is of `audio` as English than as Persian.
/// `None`: fewer than `pieces` were recognized either way.
fn english_lead(models: &Models, audio: &[f32], pieces: usize) -> Option<f32> {
    // Room after the last word, which would otherwise be cut off.
    let mut padded = audio.to_vec();
    padded.resize(audio.len() + RATE / 4, 0.0);
    let read = |lang: &str| models.confidence(&padded, lang).unwrap_or((-9.0, 0));
    let ((en, en_pieces), (fa, fa_pieces)) = (read("en"), read("fa"));
    (en_pieces.max(fa_pieces) >= pieces).then_some(en - fa)
}

/// The language when there is nothing more to wait for.
fn verdict(samples: usize, lead: f32) -> Lang {
    let seconds = samples as f32 / RATE as f32;
    // Between what each length needs for one language and for the other.
    let line = match seconds {
        s if s < 1.6 => 0.05,
        s if s < 2.6 => 0.12,
        s if s < 4.0 => -0.04,
        _ => -0.10,
    };
    if lead > line {
        Lang::En
    } else {
        Lang::Fa
    }
}

/// The custom words tinyasr can lean towards.
fn phrases(words: &[String]) -> Vec<&str> {
    words
        .iter()
        .map(|word| word.trim())
        .filter(|word| !word.is_empty())
        .collect()
}

fn parakeet_options() -> RunOptions {
    RunOptions {
        language: Some("en".into()),
        ..Default::default()
    }
}

/// Appends recognized words to `text`, spaced as the engine says.
fn append(text: &mut String, words: &[Word]) {
    for word in words {
        if !text.is_empty() && !word.join && !text.ends_with(char::is_whitespace) {
            text.push(' ');
        }
        text.push_str(&word.text);
    }
}

/// The text of a live tinyasr session.
#[derive(Default)]
struct TinyText {
    committed: String,
    words: Vec<Word>,
    pending: Vec<Word>,
}

impl TinyText {
    fn apply(&mut self, events: Vec<Event>) {
        for event in events {
            match event {
                Event::Commit(words) => {
                    append(&mut self.committed, &words);
                    self.words.extend(words);
                }
                Event::Replace(words) => {
                    self.committed.clear();
                    append(&mut self.committed, &words);
                    self.words = words;
                }
                Event::Partial { mut open, tail } => {
                    open.extend(tail);
                    self.pending = open;
                }
                Event::Eou { .. } => {}
            }
        }
    }

    /// The words said before `seconds`.
    fn before(&self, seconds: f32) -> String {
        let words = self.words.iter().chain(&self.pending);
        let said: Vec<Word> = words.filter(|w| w.start < seconds).cloned().collect();
        let mut text = String::new();
        append(&mut text, &said);
        text
    }

    /// What follows the committed text, with the space between them.
    fn tentative(&self) -> String {
        let mut text = self.committed.clone();
        append(&mut text, &self.pending);
        text.split_off(self.committed.len())
    }
}

/// The live English model leaves off the last full stop.
fn closed(mut text: String) -> String {
    text.truncate(text.trim_end().len());
    if text.ends_with(char::is_alphanumeric) {
        text.push('.');
    }
    text
}

fn busy() -> Response {
    Response::Error("a stream is active; finalize or reset it first".into())
}

fn serve_tiny(
    models: &Models,
    judge: Option<Judge>,
    live: &mut Live,
    next: &mut impl FnMut() -> Option<(Request, Vec<f32>)>,
    output: &mut impl Write,
) -> io::Result<Step> {
    let options = Options {
        low_cpu: true,
        ..Default::default()
    };
    let mut session =
        TinySession::new(models, live.engine.code(), options).map_err(io::Error::other)?;
    session.set_context_phrases(&phrases(&live.words), 0.0);
    let mut text = TinyText::default();
    let turn_at = |live: &Live| (live.stretch_at - live.from) as f32 / RATE as f32;
    let replay = live.replay();
    if !replay.is_empty() {
        text.apply(session.push(&replay));
    }
    loop {
        let (request, pcm) = match live.waiting.take() {
            Some(request) => (request, Vec::new()),
            None => match next() {
                Some(message) => message,
                None => return Ok(Step::Done),
            },
        };
        let (response, done) = match request {
            Request::Feed => {
                live.hear(&pcm);
                if let Some(lang) = live.decide(judge, false) {
                    live.waiting = Some(Request::Feed);
                    return Ok(Step::Switch(lang));
                }
                if let Some(lang) = live.turns(judge, "", false) {
                    live.waiting = Some(Request::Feed);
                    text.apply(session.finish());
                    return Ok(Step::Turn(lang, text.before(turn_at(live))));
                }
                text.apply(session.push(&pcm));
                (live.fed(text.committed.clone(), text.tentative()), false)
            }
            Request::Finalize { .. } => {
                if let Some(lang) = live.decide(judge, true) {
                    live.waiting = Some(request);
                    return Ok(Step::Switch(lang));
                }
                let turned = live.turns(judge, "", true);
                text.apply(session.finish());
                if let Some(lang) = turned {
                    live.waiting = Some(request);
                    return Ok(Step::Turn(lang, text.before(turn_at(live))));
                }
                let tail = text.tentative();
                return Ok(Step::Finish(text.committed + &tail));
            }
            Request::StreamReset => (Response::Ok, true),
            _ => (busy(), false),
        };
        write_message(output, &response, None)?;
        if done {
            return Ok(Step::Done);
        }
    }
}

fn serve_parakeet(
    session: &mut Session,
    judge: Option<Judge>,
    live: &mut Live,
    next: &mut impl FnMut() -> Option<(Request, Vec<f32>)>,
    output: &mut impl Write,
) -> io::Result<Step> {
    let failed = |e: transcribe_cpp::Error| Response::BackendError(e.to_string());
    let mut stream = match session.stream(&parakeet_options(), &Default::default()) {
        Ok(stream) => stream,
        Err(e) => {
            // Answers whatever is waiting; the app then transcribes the
            // recording in one go.
            write_message(output, &failed(e), None)?;
            return Ok(Step::Done);
        }
    };
    let mut replay = live.replay();
    loop {
        let (request, pcm) = match live.waiting.take() {
            // Its audio is already in the replay.
            Some(request) => (request, std::mem::take(&mut replay)),
            None => match next() {
                Some((request, pcm)) => {
                    live.hear(&pcm);
                    (request, pcm)
                }
                None => return Ok(Step::Done),
            },
        };
        let last = matches!(request, Request::Finalize { .. });
        if last || matches!(request, Request::Feed) {
            let text = stream.text();
            let text = text.committed + &text.tentative;
            if let Some(lang) = live.turns(judge, &text, last) {
                live.waiting = Some(request);
                let said = closed(std::mem::take(&mut live.stretch_text));
                return Ok(Step::Turn(lang, said));
            }
        }
        let (response, done) = match request {
            Request::Feed => match stream.feed(&pcm) {
                Ok(_) => {
                    let text = stream.text();
                    (live.fed(text.committed, text.tentative), false)
                }
                Err(e) => (failed(e), false),
            },
            Request::Finalize { .. } => {
                let fed = if pcm.is_empty() {
                    Ok(())
                } else {
                    stream.feed(&pcm).map(|_| ())
                };
                match fed.and_then(|()| stream.finalize()) {
                    Ok(_) => {
                        let text = stream.text();
                        return Ok(Step::Finish(closed(text.committed + &text.tentative)));
                    }
                    Err(e) => (failed(e), true),
                }
            }
            Request::StreamReset => {
                stream.reset();
                (Response::Ok, true)
            }
            _ => (busy(), false),
        };
        write_message(output, &response, None)?;
        if done {
            return Ok(Step::Done);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn word(text: &str, join: bool) -> Word {
        Word {
            text: text.into(),
            start: 0.0,
            end: 0.0,
            join,
        }
    }

    #[test]
    fn joins_words_as_the_engine_says() {
        let mut text = String::new();
        append(&mut text, &[word("سلام", false), word("،", true), word("خوبی", false)]);
        assert_eq!(text, "سلام، خوبی");
    }

    #[test]
    fn closes_only_an_open_sentence() {
        assert_eq!(closed("Sounds good ".into()), "Sounds good.");
        assert_eq!(closed("Really?".into()), "Really?");
        assert_eq!(closed(String::new()), "");
    }

    #[test]
    fn every_check_leaves_no_language_unreachable() {
        for (_, english, persian) in CHECKS {
            assert!(persian <= english);
        }
        assert_eq!(verdict(5 * RATE, 0.3), Lang::En);
        assert_eq!(verdict(5 * RATE, -0.5), Lang::Fa);
    }

    #[test]
    fn a_change_of_language_keeps_what_was_said_before() {
        let mut live = Live::new(None, Vec::new());
        live.decided = true;
        live.start(Lang::En);
        live.hear(&vec![0.1; 4 * RATE]);
        live.stretch_at = 3 * RATE;
        live.stretch.drain(..3 * RATE);
        live.turn_to(Lang::Fa, "Hello.");
        assert_eq!((live.from, live.replay().len()), (3 * RATE, RATE));
        live.fed(String::new(), "سلام".into());
        assert_eq!(live.shown.full, "Hello. سلام");
        live.fed("سلام".into(), " خوبی".into());
        assert_eq!(live.shown.full, "Hello. سلام خوبی");
        live.hear(&vec![0.1; 9 * RATE]);
        live.finalized("سلام خوبی؟".into());
        assert_eq!(live.shown.full, "Hello. سلام خوبی؟");
        assert_eq!(live.spoken.most(), Lang::Fa);
    }

    #[test]
    fn a_stretch_ends_at_a_pause_or_at_its_longest() {
        let talk = |seconds: usize| vec![0.1; seconds * RATE];
        assert!(!stretch_ends(&talk(4)));
        assert!(stretch_ends(&talk(6)));
        assert!(stretch_ends(&[talk(4), vec![0.0; RATE / 4]].concat()));
        assert!(!stretch_ends(&[talk(2), vec![0.0; RATE / 4]].concat()));
    }

    #[test]
    fn words_after_a_change_are_dropped() {
        let at = |text: &str, start: f32| Word { start, ..word(text, false) };
        let mut text = TinyText::default();
        text.apply(vec![Event::Commit(vec![at("یک", 0.2), at("دو", 1.0), at("three", 3.1)])]);
        assert_eq!(text.before(3.0), "یک دو");
    }

    #[test]
    fn revision_moves_only_with_the_text() {
        let mut live = Live::new(None, Vec::new());
        live.fed("a".into(), " b".into());
        live.fed("a".into(), " b".into());
        assert_eq!(live.revision, 1);
        live.fed("a b".into(), String::new());
        assert_eq!(live.revision, 2);
    }

    #[test]
    fn long_english_dictation_drops_its_copy() {
        let mut live = Live::new(Some(Lang::En), Vec::new());
        live.hear(&vec![0.0; RATE]);
        assert_eq!(live.english.len(), RATE);
        live.hear(&vec![0.0; FULL_PASS]);
        assert!(live.english.is_empty());
        live.hear(&vec![0.0; RATE]);
        assert!(live.english.is_empty());
    }
}
