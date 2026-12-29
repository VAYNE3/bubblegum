//! Notes: recorded meetings and typed thoughts, kept on this computer, and
//! open to the AI apps the user connects.

mod capture;
mod connect;
mod cutter;
mod echo;
mod markdown;
pub mod mcp;
mod recorder;
mod store;
mod summary;

use crate::settings::get_settings;
use anyhow::Result;
use connect::{NoteClient, NoteConnections};
use recorder::{NoteRecorder, NoteRecording};
use serde::{Deserialize, Serialize};
use specta::Type;
use std::sync::Arc;
use store::{Note, NoteCard, NoteFilter, NotePatch, NoteStore, Segment};
use tauri::{AppHandle, Manager, State};
use tauri_specta::Event;

/// What changed in the notes, for the window.
#[derive(Clone, Debug, Serialize, Deserialize, Type, tauri_specta::Event)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum NoteEvent {
    /// `None` when nothing is recording any more.
    Recording { state: Option<NoteRecording> },
    SegmentAdded { segment: Segment },
    SegmentRemoved { note_id: i64, id: i64 },
    Changed { id: i64 },
}

impl NoteEvent {
    fn send(self, app: &AppHandle) {
        if let Err(e) = self.emit(app) {
            log::error!("Failed to emit a note event: {e}");
        }
    }
}

/// A note with all of its transcript.
#[derive(Clone, Debug, Serialize, Deserialize, Type)]
pub struct OpenNote {
    pub note: Note,
    pub segments: Vec<Segment>,
}

pub fn init(app: &AppHandle) -> Result<()> {
    let store = NoteStore::open(&crate::portable::app_data_dir(app)?)?;
    app.manage(NoteRecorder::new(app, store.clone()));
    app.manage(store);
    // A build being worked on must not take over the installed app's place.
    if !cfg!(debug_assertions) {
        std::thread::spawn(connect::refresh);
    }
    Ok(())
}

pub fn is_recording(app: &AppHandle) -> bool {
    app.try_state::<Arc<NoteRecorder>>()
        .is_some_and(|recorder| recorder.state().is_some())
}

/// The shortcut and the tray item: records a new note, or ends the one
/// being recorded.
pub fn toggle_recording(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        let recorder = app.state::<Arc<NoteRecorder>>();
        if recorder.state().is_some() {
            recorder.stop();
            return;
        }
        let started = app
            .state::<NoteStore>()
            .create("", "")
            .and_then(|note| recorder.start(note.id));
        match started {
            Ok(state) => {
                NoteEvent::Recording { state: Some(state) }.send(&app);
                crate::show_main_window(&app);
            }
            Err(e) => recorder.raise(&e),
        }
    });
}

fn text(e: anyhow::Error) -> String {
    e.to_string()
}

#[tauri::command]
#[specta::specta]
pub async fn list_notes(
    store: State<'_, NoteStore>,
    query: String,
    limit: u32,
) -> Result<Vec<NoteCard>, String> {
    store
        .list(&NoteFilter {
            query,
            limit: limit as usize,
            ..Default::default()
        })
        .map_err(text)
}

#[tauri::command]
#[specta::specta]
pub async fn open_note(store: State<'_, NoteStore>, id: i64) -> Result<OpenNote, String> {
    let note = store.note(id).map_err(text)?;
    let segments = store.segments(id).map_err(text)?;
    Ok(OpenNote { note, segments })
}

#[tauri::command]
#[specta::specta]
pub async fn create_note(store: State<'_, NoteStore>) -> Result<Note, String> {
    store.create("", "").map_err(text)
}

#[tauri::command]
#[specta::specta]
pub async fn update_note(
    store: State<'_, NoteStore>,
    id: i64,
    patch: NotePatch,
) -> Result<Note, String> {
    store.update(id, patch).map_err(text)
}

#[tauri::command]
#[specta::specta]
pub async fn delete_note(
    store: State<'_, NoteStore>,
    recorder: State<'_, Arc<NoteRecorder>>,
    id: i64,
) -> Result<(), String> {
    if recorder.state().is_some_and(|state| state.note_id == id) {
        recorder.stop();
    }
    store.delete(id).map_err(text)
}

/// Deletes the note if nothing was ever put in it. Returns whether it was.
#[tauri::command]
#[specta::specta]
pub async fn discard_blank_note(
    store: State<'_, NoteStore>,
    recorder: State<'_, Arc<NoteRecorder>>,
    id: i64,
) -> Result<bool, String> {
    if recorder.state().is_some_and(|state| state.note_id == id)
        || !store.is_blank(id).map_err(text)?
    {
        return Ok(false);
    }
    store.delete(id).map_err(text)?;
    Ok(true)
}

#[tauri::command]
#[specta::specta]
pub async fn note_markdown(store: State<'_, NoteStore>, id: i64) -> Result<String, String> {
    let note = store.note(id).map_err(text)?;
    Ok(markdown::note(&note, &store.segments(id).map_err(text)?))
}

#[tauri::command]
#[specta::specta]
pub async fn start_note_recording(
    recorder: State<'_, Arc<NoteRecorder>>,
    id: i64,
) -> Result<NoteRecording, String> {
    recorder.start(id).map_err(text)
}

#[tauri::command]
#[specta::specta]
pub fn stop_note_recording(recorder: State<'_, Arc<NoteRecorder>>) {
    recorder.stop();
}

#[tauri::command]
#[specta::specta]
pub fn get_note_recording(recorder: State<'_, Arc<NoteRecorder>>) -> Option<NoteRecording> {
    recorder.state()
}

/// Writes the note's summary, and its title if it has none.
#[tauri::command]
#[specta::specta]
pub async fn summarize_note(
    app: AppHandle,
    store: State<'_, NoteStore>,
    id: i64,
) -> Result<Note, String> {
    let note = store.note(id).map_err(text)?;
    let segments = store.segments(id).map_err(text)?;
    let (title, summary) = summary::summarize(&get_settings(&app), &note, &segments).await?;
    store
        .edit(id, |note| {
            note.summary = summary;
            if note.title.trim().is_empty() {
                note.title = title.unwrap_or_default();
            }
        })
        .map_err(text)
}

#[tauri::command]
#[specta::specta]
pub async fn get_note_connections() -> Result<NoteConnections, String> {
    connect::status().map_err(text)
}

#[tauri::command]
#[specta::specta]
pub async fn set_note_connection(
    client: NoteClient,
    connected: bool,
) -> Result<NoteConnections, String> {
    connect::set(client, connected).map_err(text)?;
    connect::status().map_err(text)
}
