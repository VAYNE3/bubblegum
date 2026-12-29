//! Bubblegum's own engine: Persian and English behind one model.
//!
//! Persian runs on tinyasr on the CPU. English runs on Parakeet through
//! transcribe.cpp when it has been downloaded, else on tinyasr's small
//! English/Persian model. In Auto, that small model reads the first moments
//! of speech both ways and the reading it's surer of picks the language; until it has, the Persian text is what
//! the preview shows. Each engine is loaded the first time it's needed, so
//! someone who only speaks one language never pays memory for the other.

use super::protocol::{write_message, LoadedInfo, Request, Response};
use log::{info, warn};
use std::io::{self, Write};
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
        let lang = Lang::of(options)
            .or_else(|| {
                let head = speech_head(&self.detector, pcm)?;
                let lead = english_lead(self.tiny(Lang::En).ok()?, head, 1)?;
                Some(verdict(head.len(), lead))
            })
            .unwrap_or(Lang::Fa);
        // No live text is waiting on this, so give the best model the time.
        let text = self.run_in(lang, pcm, &options.vocabulary, Duration::from_secs(30))?;
        Ok(Transcript {
            raw_text: text.clone(),
            text,
            language: Some(lang.code().into()),
            ..Default::default()
        })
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
            let step = match live.engine {
                Lang::En if self.parakeet(Duration::ZERO).is_some() => {
                    let session = self.parakeet(Duration::ZERO).expect("checked above");
                    serve_parakeet(session, &mut live, &mut next, output)?
                }
                lang => {
                    self.tiny(lang).map_err(io::Error::other)?;
                    let models = match lang {
                        Lang::Fa => self.fa.as_ref(),
                        Lang::En => self.small_en.as_ref(),
                    };
                    serve_tiny(
                        models.expect("just loaded"),
                        self.small_en.as_ref().map(|models| Judge {
                            models,
                            voice: &self.detector,
                        }),
                        &mut live,
                        &mut next,
                        output,
                    )?
                }
            };
            match step {
                Step::Done => return Ok(()),
                Step::Switch(lang) => live.engine = lang,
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
    decided: bool,
    check: usize,
    /// Not before this many samples: looking for speech costs a little.
    ask_at: usize,
    /// All audio until the language is decided, to replay it to the engine
    /// that turns out to be the right one.
    heard: Vec<f32>,
    /// An English dictation so far, while it's short enough for a full pass.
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
    Switch(Lang),
    /// The recording ended with this text; it still has to be answered.
    Finish(String),
}

impl Live {
    fn new(lang: Option<Lang>, words: Vec<String>) -> Self {
        Self {
            engine: lang.unwrap_or(Lang::Fa),
            decided: lang.is_some(),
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
            if self.samples <= FULL_PASS {
                self.english.extend_from_slice(pcm);
            } else {
                self.english = Vec::new();
            }
        }
    }

    /// The audio to replay into the engine about to start.
    fn replay(&mut self) -> Vec<f32> {
        let audio = std::mem::take(&mut self.heard);
        if self.engine == Lang::En && self.decided && self.samples <= FULL_PASS {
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
        let update = self.update(committed, tentative, false);
        let text = update.result_changed.then(|| self.shown.clone());
        Response::Fed { update, text }
    }

    fn finalized(&mut self, text: String) -> Response {
        let update = self.update(text, String::new(), true);
        Response::Finalized {
            update,
            text: self.shown.clone(),
            language: Some(self.engine.code().into()),
        }
    }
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
    pending: Vec<Word>,
}

impl TinyText {
    fn apply(&mut self, events: Vec<Event>) {
        for event in events {
            match event {
                Event::Commit(words) => append(&mut self.committed, &words),
                Event::Replace(words) => {
                    self.committed.clear();
                    append(&mut self.committed, &words);
                }
                Event::Partial { mut open, tail } => {
                    open.extend(tail);
                    self.pending = open;
                }
                Event::Eou { .. } => {}
            }
        }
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
                text.apply(session.push(&pcm));
                (live.fed(text.committed.clone(), text.tentative()), false)
            }
            Request::Finalize { .. } => {
                if let Some(lang) = live.decide(judge, true) {
                    live.waiting = Some(request);
                    return Ok(Step::Switch(lang));
                }
                text.apply(session.finish());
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
