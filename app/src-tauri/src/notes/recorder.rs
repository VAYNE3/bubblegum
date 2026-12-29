//! Records a note: one thread listens and cuts out the speech, another
//! writes it down as the model gets to it. No audio is ever saved.

use super::capture::{self, Heard, Source};
use super::cutter::{Cutter, Utterance};
use super::echo::is_echo;
use super::store::{now_ms, NoteStore, Segment, Speaker};
use super::NoteEvent;
use crate::managers::audio::{create_detector, speech_threshold, AudioRecordingManager};
use crate::managers::transcription::{panic_payload_message, TranscriptionManager};
use crate::notices::{self, Notice, NoticeCode, NoticeSource};
use crate::settings::get_settings;
use crate::tray;
use anyhow::{anyhow, Result};
use log::{info, warn};
use serde::{Deserialize, Serialize};
use specta::Type;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};

const POLL: Duration = Duration::from_millis(200);
/// How often the devices are looked at: headphones come and go in a call.
const DEVICE_CHECK: Duration = Duration::from_secs(2);
/// Segments an echo is looked for in.
const RECENT: usize = 24;

/// The note being recorded.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Type)]
pub struct NoteRecording {
    pub note_id: i64,
    /// When the note's clock read zero, in Unix milliseconds.
    pub zero_at: i64,
    /// Stopped, with the last words still being written down.
    pub finishing: bool,
    pub microphone: bool,
    /// Whether anything the computer plays has been heard. Without the
    /// permission macOS hands out silence, not an error.
    pub system_audio: bool,
}

pub struct NoteRecorder {
    app: AppHandle,
    store: NoteStore,
    current: Mutex<Option<Current>>,
}

struct Current {
    state: NoteRecording,
    stop: Arc<AtomicBool>,
}

struct Spoken {
    speaker: Speaker,
    utterance: Utterance,
}

impl NoteRecorder {
    pub fn new(app: &AppHandle, store: NoteStore) -> Arc<Self> {
        Arc::new(Self {
            app: app.clone(),
            store,
            current: Mutex::new(None),
        })
    }

    fn lock(&self) -> MutexGuard<'_, Option<Current>> {
        self.current.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn state(&self) -> Option<NoteRecording> {
        self.lock().as_ref().map(|current| current.state.clone())
    }

    /// Starts recording into a note, after whatever it already holds.
    pub fn start(self: &Arc<Self>, note_id: i64) -> Result<NoteRecording> {
        let note = self.store.note(note_id)?;
        let tm = self.app.state::<Arc<TranscriptionManager>>();
        if get_settings(&self.app).selected_model.is_empty() {
            return Err(anyhow!("Choose a speech model first"));
        }

        let stop = Arc::new(AtomicBool::new(false));
        let state = {
            let mut current = self.lock();
            if current.is_some() {
                return Err(anyhow!("Another note is still recording"));
            }
            let state = NoteRecording {
                note_id,
                zero_at: now_ms() - note.duration_ms,
                finishing: false,
                microphone: false,
                system_audio: false,
            };
            *current = Some(Current {
                state: state.clone(),
                stop: Arc::clone(&stop),
            });
            state
        };
        tm.set_note_active(true);
        tm.initiate_model_load(false);
        tray::update_tray_menu(&self.app);
        info!("Recording note {note_id}");

        let recorder = Arc::clone(self);
        thread::Builder::new()
            .name("note-recorder".into())
            .spawn(move || {
                let run = catch_unwind(AssertUnwindSafe(|| {
                    recorder.run(note_id, note.duration_ms, &stop)
                }))
                .unwrap_or_else(|payload| Err(anyhow!(panic_payload_message(payload.as_ref()))));
                recorder.finish(note_id, run);
            })
            .inspect_err(|_| {
                *self.lock() = None;
                tm.set_note_active(false);
            })?;
        Ok(state)
    }

    /// Stops listening. The recording ends once its last words are written.
    pub fn stop(&self) {
        if let Some(current) = self.lock().as_ref() {
            current.stop.store(true, Ordering::Release);
        }
    }

    fn update(&self, change: impl FnOnce(&mut NoteRecording)) {
        let state = {
            let mut current = self.lock();
            let Some(current) = current.as_mut() else {
                return;
            };
            let before = current.state.clone();
            change(&mut current.state);
            if current.state == before {
                return;
            }
            current.state.clone()
        };
        NoteEvent::Recording { state: Some(state) }.send(&self.app);
    }

    fn finish(&self, note_id: i64, run: Result<()>) {
        *self.lock() = None;
        let tm = self.app.state::<Arc<TranscriptionManager>>();
        tm.set_note_active(false);
        if !tray::dictation_in_progress(&self.app) {
            tm.maybe_unload_immediately("note");
        }
        tray::update_tray_menu(&self.app);
        match run {
            Ok(()) => notices::clear(&self.app, NoticeSource::Note),
            Err(e) => {
                warn!("Recording note {note_id} failed: {e}");
                self.raise(&e);
            }
        }
        NoteEvent::Recording { state: None }.send(&self.app);
        NoteEvent::Changed { id: note_id }.send(&self.app);
    }

    pub fn raise(&self, error: &anyhow::Error) {
        notices::raise(
            &self.app,
            Notice::new(NoticeCode::NoteRecordingFailed, NoticeSource::Note)
                .with_detail(error.to_string()),
        );
    }

    fn run(&self, note_id: i64, offset_ms: i64, stop: &AtomicBool) -> Result<()> {
        let (spoken, to_write) = mpsc::channel();
        thread::scope(|scope| {
            let writer = scope.spawn(move || self.write(note_id, to_write));
            let listened = self.listen(offset_ms, stop, spoken);
            self.update(|state| {
                state.finishing = true;
                state.microphone = false;
                state.system_audio = false;
            });
            let written = writer
                .join()
                .unwrap_or_else(|payload| Err(anyhow!(panic_payload_message(payload.as_ref()))));
            listened.and(written)
        })
    }

    fn cutter(&self) -> Result<Cutter> {
        let backend = get_settings(&self.app).vad_backend;
        Ok(Cutter::new(
            create_detector(backend, &self.app)?,
            speech_threshold(backend),
        ))
    }

    fn listen(&self, offset_ms: i64, stop: &AtomicBool, spoken: Sender<Spoken>) -> Result<()> {
        let started = Instant::now();
        let mut mine = self.cutter()?;
        let mut theirs = self.cutter()?;
        let (to, heard) = mpsc::channel::<Heard>();
        let mut microphone: Option<Source> = None;
        let mut system: Option<Source> = None;
        let mut checked: Option<Instant> = None;
        let mut ever_opened = false;
        let mut system_heard = false;

        while !stop.load(Ordering::Acquire) {
            if checked.is_none_or(|at| at.elapsed() >= DEVICE_CHECK) {
                self.open_sources(&to, &mut microphone, &mut system, checked.is_none())?;
                system_heard &= system.is_some();
                if microphone.is_none() && system.is_none() && !ever_opened {
                    return Err(anyhow!("Neither the microphone nor the sound could be opened"));
                }
                ever_opened = true;
                checked = Some(Instant::now());
            }
            let packet = match heard.recv_timeout(POLL) {
                Ok(packet) => packet,
                Err(RecvTimeoutError::Timeout) => continue,
                Err(RecvTimeoutError::Disconnected) => break,
            };
            let (source, cutter) = match packet.speaker {
                Speaker::Me => (&mut microphone, &mut mine),
                Speaker::Others => (&mut system, &mut theirs),
            };
            if packet.speaker == Speaker::Others
                && !system_heard
                && packet.samples.iter().any(|sample| *sample != 0.0)
            {
                system_heard = true;
                self.update(|state| state.system_audio = true);
            }
            // Left over from a device that was just closed.
            let Some(source) = source.as_mut() else {
                continue;
            };
            let samples = source.resample(packet.samples)?;
            // What's dictated meanwhile goes where it's dictated, not here.
            if packet.speaker == Speaker::Me && tray::dictation_in_progress(&self.app) {
                continue;
            }
            let at_ms = offset_ms + packet.at.saturating_duration_since(started).as_millis() as i64;
            for utterance in cutter.push(&samples, at_ms)? {
                let _ = spoken.send(Spoken {
                    speaker: packet.speaker,
                    utterance,
                });
            }
        }
        for (speaker, mut cutter) in [(Speaker::Others, theirs), (Speaker::Me, mine)] {
            if let Some(utterance) = cutter.flush() {
                let _ = spoken.send(Spoken { speaker, utterance });
            }
        }
        Ok(())
    }

    /// Opens what isn't open, and again what has changed. Only a refused
    /// microphone at the very start is an error; one that goes away in the
    /// middle comes back when it can.
    fn open_sources(
        &self,
        to: &Sender<Heard>,
        microphone: &mut Option<Source>,
        system: &mut Option<Source>,
        first: bool,
    ) -> Result<()> {
        let audio = self.app.state::<Arc<AudioRecordingManager>>();
        let (picked, channel) = audio.picked_microphone();
        let wanted = picked.clone().or_else(capture::default_microphone);
        if microphone.as_ref().is_none_or(|open| open.is_stale(wanted)) {
            *microphone = None;
            match Source::microphone(picked, channel, to.clone()) {
                Ok(source) => *microphone = Some(source),
                Err(e) if first && e.kind() == handy_recorder::ErrorKind::PermissionDenied => {
                    return Err(anyhow!(e));
                }
                Err(e) => {
                    warn!("The note has no microphone: {e}");
                    audio.invalidate_device_cache();
                }
            }
        }
        if system
            .as_ref()
            .is_none_or(|open| open.is_stale(capture::default_output()))
        {
            *system = None;
            match Source::system(to.clone()) {
                Ok(source) => *system = Some(source),
                Err(e) if first => warn!("The note only has the microphone: {e}"),
                Err(_) => {}
            }
        }
        let (has_microphone, has_system) = (microphone.is_some(), system.is_some());
        self.update(|state| {
            state.microphone = has_microphone;
            // Turned on by the first sound that comes in.
            state.system_audio &= has_system;
        });
        Ok(())
    }

    fn write(&self, note_id: i64, spoken: Receiver<Spoken>) -> Result<()> {
        let tm = Arc::clone(&self.app.state::<Arc<TranscriptionManager>>());
        let mut recent: Vec<Segment> = Vec::new();
        let mut failed = None;
        for Spoken { speaker, utterance } in spoken {
            // Dictation goes first, as with files.
            while tray::dictation_in_progress(&self.app) {
                thread::sleep(POLL);
            }
            if !tm.is_model_loaded() {
                tm.initiate_model_load(false);
            }
            let text = match tm.transcribe(utterance.samples) {
                Ok(text) => text,
                Err(e) => {
                    // The next words may well work; say so once.
                    if failed.is_none() {
                        self.raise(&e);
                    }
                    failed = Some(e);
                    continue;
                }
            };
            let text = text.trim();
            if text.is_empty() {
                continue;
            }
            let mut segment = Segment {
                id: 0,
                note_id,
                speaker,
                start_ms: utterance.start_ms,
                end_ms: utterance.end_ms,
                text: text.to_string(),
            };
            if speaker == Speaker::Me && is_echo(&segment, &recent) {
                continue;
            }
            // The note may be deleted while it records.
            if self.store.note(note_id).is_err() {
                self.stop();
                return Ok(());
            }
            segment = self.store.add_segment(
                note_id,
                speaker,
                (segment.start_ms, segment.end_ms),
                &segment.text,
            )?;
            recent.push(segment.clone());
            // The microphone's copy may have been written down first.
            if speaker == Speaker::Others {
                let echoes: Vec<i64> = recent
                    .iter()
                    .filter(|s| s.speaker == Speaker::Me && is_echo(s, &recent))
                    .map(|s| s.id)
                    .collect();
                for id in echoes {
                    self.store.remove_segment(id)?;
                    recent.retain(|s| s.id != id);
                    NoteEvent::SegmentRemoved { note_id, id }.send(&self.app);
                }
            }
            if recent.len() > RECENT {
                recent.remove(0);
            }
            NoteEvent::SegmentAdded { segment }.send(&self.app);
        }
        failed.map_or(Ok(()), Err)
    }
}
