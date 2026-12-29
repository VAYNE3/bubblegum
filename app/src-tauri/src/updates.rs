//! Keeps Bubblegum up to date: looks for a new version now and then, gets it
//! in the background, and swaps it in at a moment nobody is using the app.
//! The updater plugin only takes a download signed with our key.

use crate::managers::audio::AudioRecordingManager;
use crate::managers::transcription::TranscriptionManager;
use crate::{notes, portable, settings, tray};
use log::{info, warn};
use serde::{Deserialize, Serialize};
use specta::Type;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager, State};
use tauri_plugin_updater::{Update, UpdaterExt};
use tauri_specta::Event;

const FIRST_CHECK: Duration = Duration::from_secs(20);
const CHECK_EVERY: Duration = Duration::from_secs(6 * 60 * 60);
const TICK: Duration = Duration::from_secs(60);
/// This long without a dictation, the app isn't in use.
const IDLE: Duration = Duration::from_secs(10 * 60);
/// Left behind for the next start when the app restarts by itself.
const HIDDEN_MARK: &str = "updated-in-background";

pub const RELEASES: &str = "https://github.com/VAYNE3/bubblegum/releases/latest";

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, Type, tauri_specta::Event)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum UpdateStatus {
    #[default]
    Idle,
    Checking,
    UpToDate,
    Downloading {
        version: String,
        percent: u8,
    },
    /// Downloaded; a restart puts it in place.
    Ready {
        version: String,
    },
    /// There is one, but it has to be downloaded by hand.
    Manual {
        version: String,
        url: String,
    },
    Failed {
        error: String,
    },
}

#[derive(Default)]
pub struct Updates {
    status: Mutex<UpdateStatus>,
    /// The checked download, waiting for its moment.
    ready: Mutex<Option<(Update, Vec<u8>)>>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn set(app: &AppHandle, status: UpdateStatus) {
    let updates = app.state::<Updates>();
    if std::mem::replace(&mut *lock(&updates.status), status.clone()) != status {
        if let Err(e) = status.emit(app) {
            warn!("Failed to emit the update status: {e}");
        }
    }
}

/// Starts the background checks.
pub fn init(app: &AppHandle) {
    app.manage(Updates::default());
    if cfg!(debug_assertions) || settings::update_checks_forced_disabled() {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(FIRST_CHECK).await;
        let mut checked: Option<Instant> = None;
        loop {
            if settings::update_checks_effectively_enabled(&settings::get_settings(&app)) {
                if checked.is_none_or(|at| at.elapsed() >= CHECK_EVERY) {
                    checked = Some(Instant::now());
                    check(&app, false).await;
                }
                if nobody_is_using(&app) && can_install_quietly() {
                    install(&app, true);
                }
            }
            tokio::time::sleep(TICK).await;
        }
    });
}

/// Looks for a new version and downloads it. A failure is only shown when
/// the user asked: without a network there is nothing they need to know.
async fn check(app: &AppHandle, asked: bool) {
    {
        let updates = app.state::<Updates>();
        let mut status = lock(&updates.status);
        match *status {
            UpdateStatus::Checking | UpdateStatus::Downloading { .. } => return,
            // A newer one yet waits for the next start.
            UpdateStatus::Ready { .. } => return,
            _ => *status = UpdateStatus::Checking,
        }
        let _ = UpdateStatus::Checking.emit(app);
    }
    let status = match find(app).await {
        Ok(status) => status,
        Err(e) => {
            warn!("Checking for updates failed: {e}");
            if asked {
                UpdateStatus::Failed { error: e }
            } else {
                UpdateStatus::Idle
            }
        }
    };
    set(app, status);
}

async fn find(app: &AppHandle) -> Result<UpdateStatus, String> {
    let found = app
        .updater()
        .map_err(|e| e.to_string())?
        .check()
        .await
        .map_err(|e| e.to_string())?;
    let Some(update) = found else {
        return Ok(UpdateStatus::UpToDate);
    };
    let version = update.version.clone();
    info!("Version {version} is out");
    if portable::is_portable() || is_translocated() {
        return Ok(UpdateStatus::Manual {
            version,
            url: RELEASES.into(),
        });
    }
    let downloading = |percent| UpdateStatus::Downloading {
        version: version.clone(),
        percent,
    };
    set(app, downloading(0));
    let mut got = 0u64;
    let bytes = update
        .download(
            |chunk, total| {
                got += chunk as u64;
                if let Some(total) = total.filter(|total| *total > 0) {
                    set(app, downloading((got * 100 / total).min(100) as u8));
                }
            },
            || {},
        )
        .await
        .map_err(|e| e.to_string())?;
    info!("Version {version} is downloaded");
    *lock(&app.state::<Updates>().ready) = Some((update, bytes));
    Ok(UpdateStatus::Ready { version })
}

/// macOS runs an app that was never moved from its download out of a
/// read-only copy, which can't be replaced.
fn is_translocated() -> bool {
    std::env::current_exe().is_ok_and(|exe| exe.to_string_lossy().contains("/AppTranslocation/"))
}

/// Whether the new version can go in without asking for a password.
fn can_install_quietly() -> bool {
    if !cfg!(target_os = "macos") {
        return true;
    }
    // Bubblegum.app/Contents/MacOS/handy
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    exe.ancestors()
        .skip(3)
        .take(2)
        .all(|dir| tempfile::tempfile_in(dir).is_ok())
}

fn nobody_is_using(app: &AppHandle) -> bool {
    let window_shows = app
        .get_webview_window("main")
        .and_then(|window| window.is_visible().ok())
        .unwrap_or(true);
    let tm = app.state::<Arc<TranscriptionManager>>();
    !window_shows
        && !notes::is_recording(app)
        && !tray::dictation_in_progress(app)
        && !app.state::<Arc<AudioRecordingManager>>().is_recording()
        && !tm.job_active()
        && tm.idle_for() >= IDLE
}

/// Puts the downloaded version in place and starts it.
fn install(app: &AppHandle, hidden: bool) {
    let ready = lock(&app.state::<Updates>().ready).take();
    let Some((update, bytes)) = ready else {
        return;
    };
    let mark = hidden
        .then(portable::data_dir_without_app)
        .flatten()
        .map(|dir| dir.join(HIDDEN_MARK));
    if let Some(mark) = &mark {
        let _ = std::fs::write(mark, "");
    }
    info!("Installing version {}", update.version);
    // On Windows this ends the app, and the installer starts the new one.
    match update.install(bytes) {
        Ok(()) => app.restart(),
        Err(e) => {
            warn!("Installing the update failed: {e}");
            if let Some(mark) = mark {
                let _ = std::fs::remove_file(mark);
            }
            set(
                app,
                UpdateStatus::Failed {
                    error: e.to_string(),
                },
            );
        }
    }
}

/// On quitting, the new version goes in for the next start. Windows' own
/// installer would start the app again, so there it waits.
pub fn install_on_exit(app: &AppHandle) {
    let Some(updates) = app.try_state::<Updates>() else {
        return;
    };
    let on = settings::update_checks_effectively_enabled(&settings::get_settings(app));
    if !cfg!(target_os = "macos") || !on || !can_install_quietly() {
        return;
    }
    let ready = lock(&updates.ready).take();
    if let Some((update, bytes)) = ready {
        if let Err(e) = update.install(bytes) {
            warn!("Installing the update failed: {e}");
        }
    }
}

/// Whether the app restarted by itself, and so shouldn't open its window.
pub fn take_hidden_mark() -> bool {
    portable::data_dir_without_app()
        .map(|dir: PathBuf| dir.join(HIDDEN_MARK))
        .is_some_and(|mark| std::fs::remove_file(mark).is_ok())
}

/// "Check for updates", from the tray.
pub fn check_now(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move { check(&app, true).await });
}

#[tauri::command]
#[specta::specta]
pub fn get_update_status(updates: State<'_, Updates>) -> UpdateStatus {
    lock(&updates.status).clone()
}

#[tauri::command]
#[specta::specta]
pub async fn check_for_updates(app: AppHandle) -> Result<(), String> {
    if settings::update_checks_forced_disabled() {
        return Err("This build doesn't update itself".into());
    }
    check(&app, true).await;
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub async fn install_update(app: AppHandle) -> Result<(), String> {
    if notes::is_recording(&app) {
        return Err("A note is still recording".into());
    }
    tauri::async_runtime::spawn_blocking(move || install(&app, false))
        .await
        .map_err(|e| e.to_string())
}
