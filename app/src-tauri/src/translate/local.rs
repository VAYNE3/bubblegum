//! The translator on this computer: a llama.cpp server and one model, both
//! downloaded when the user asks for them. The server listens on this
//! computer only, behind a key made for each start, and stops when it hasn't
//! been needed for a while.

use crate::managers::model::download_file;
use log::{info, warn};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use specta::Type;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager, State};
use tauri_specta::Event;
use tokio_util::sync::CancellationToken;

const IDLE: Duration = Duration::from_secs(10 * 60);
const START_TIMEOUT: Duration = Duration::from_secs(90);

struct File {
    url: &'static str,
    size: u64,
    sha256: &'static str,
}

/// The build of llama.cpp for this computer, if there is one.
const ENGINE: Option<File> = engine();
const ENGINE_DIR: &str = "engine-b13838";

const fn engine() -> Option<File> {
    if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        Some(File {
            url: "https://github.com/ggml-org/llama.cpp/releases/download/b13838/llama-b13838-bin-macos-arm64.tar.gz",
            size: 17_971_709,
            sha256: "4adcf5f0a3fa5e6b3cafc8c8d3e6e6c65dda925c9a4120837fe4103a97e7355f",
        })
    } else if cfg!(all(target_os = "windows", target_arch = "x86_64")) {
        Some(File {
            url: "https://github.com/ggml-org/llama.cpp/releases/download/b13838/llama-b13838-bin-win-vulkan-x64.zip",
            size: 31_243_709,
            sha256: "623e869324831ac0aa5e98dd9b1102820c871dddc45a146b83ef7ae5077e0b5c",
        })
    } else {
        None
    }
}

const MODEL_FILE: &str = "translategemma-4b-it.Q4_K_M.gguf";
const MODEL: File = File {
    url: "https://huggingface.co/mradermacher/translategemma-4b-it-GGUF/resolve/d37868f759d2f817a43d28dd80cf9f982ffa62fd/translategemma-4b-it.Q4_K_M.gguf",
    size: 2_489_909_760,
    sha256: "81200d03e843d2ec1ece6eeafe7d13cb6e5211e1fcd336ade55790b683a08330",
};

/// The model's own template only takes a language pair, with no room for a
/// style. This is the plain form underneath it.
const TEMPLATE: &str = "{{ bos_token }}{% for m in messages %}<start_of_turn>{{ m['role'] }}\n\
{{ m['content'] | trim }}<end_of_turn>\n{% endfor %}<start_of_turn>model\n";

const SERVER: &str = if cfg!(windows) { "llama-server.exe" } else { "llama-server" };

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Type, tauri_specta::Event)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum LocalStatus {
    /// There is no build for this computer.
    Unsupported,
    Missing {
        megabytes: u32,
    },
    Downloading {
        percent: u8,
    },
    Ready {
        megabytes: u32,
    },
    Failed {
        error: String,
    },
}

/// A running server. The last one to let go of it stops it.
pub struct Server {
    pub url: String,
    pub key: String,
    guard: Mutex<Child>,
}

impl Drop for Server {
    fn drop(&mut self) {
        // The guard stops the server when this end of its stdin closes.
        let mut guard = self.guard.lock().unwrap_or_else(PoisonError::into_inner);
        drop(guard.stdin.take());
        let _ = guard.wait();
    }
}

pub struct Translator {
    dir: PathBuf,
    status: Mutex<LocalStatus>,
    cancel: Mutex<CancellationToken>,
    server: tokio::sync::Mutex<Option<(Arc<Server>, Instant)>>,
}

fn megabytes() -> u32 {
    let engine = ENGINE.map_or(0, |engine| engine.size);
    ((MODEL.size + engine) / 1_000_000) as u32
}

impl Translator {
    fn at(dir: PathBuf) -> Self {
        let translator = Self {
            dir,
            status: Mutex::new(LocalStatus::Unsupported),
            cancel: Mutex::default(),
            server: tokio::sync::Mutex::new(None),
        };
        *translator.lock_status() = translator.on_disk();
        translator
    }

    fn lock_status(&self) -> std::sync::MutexGuard<'_, LocalStatus> {
        self.status.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn status(&self) -> LocalStatus {
        self.lock_status().clone()
    }

    fn model(&self) -> PathBuf {
        self.dir.join(MODEL_FILE)
    }

    fn program(&self) -> Option<PathBuf> {
        find(&self.dir.join(ENGINE_DIR), SERVER)
    }

    fn on_disk(&self) -> LocalStatus {
        if ENGINE.is_none() {
            LocalStatus::Unsupported
        } else if self.model().is_file() && self.program().is_some() {
            LocalStatus::Ready {
                megabytes: megabytes(),
            }
        } else {
            LocalStatus::Missing {
                megabytes: megabytes(),
            }
        }
    }

    fn set(&self, app: &AppHandle, status: LocalStatus) {
        if std::mem::replace(&mut *self.lock_status(), status.clone()) != status {
            if let Err(e) = status.emit(app) {
                warn!("Failed to emit the translator's status: {e}");
            }
        }
    }

    async fn install(&self, app: &AppHandle, cancel: &CancellationToken) -> Result<bool, String> {
        let engine = ENGINE.ok_or("There is no translator for this computer")?;
        std::fs::create_dir_all(&self.dir).map_err(|e| e.to_string())?;
        let total = engine.size + MODEL.size;
        let progress = |before: u64, got: u64| {
            let percent = ((before + got) * 100 / total).min(99) as u8;
            self.set(app, LocalStatus::Downloading { percent });
        };
        if self.program().is_none() {
            let archive = self.dir.join("engine.partial");
            if !fetch(&engine, &archive, cancel, &|got| progress(0, got)).await? {
                return Ok(false);
            }
            let (from, to) = (archive.clone(), self.dir.join(ENGINE_DIR));
            tokio::task::spawn_blocking(move || unpack(&from, &to))
                .await
                .map_err(|e| e.to_string())??;
            let _ = std::fs::remove_file(archive);
        }
        if !self.model().is_file() {
            let partial = self.dir.join(format!("{MODEL_FILE}.partial"));
            if !fetch(&MODEL, &partial, cancel, &|got| progress(engine.size, got)).await? {
                return Ok(false);
            }
            std::fs::rename(partial, self.model()).map_err(|e| e.to_string())?;
        }
        Ok(true)
    }

    async fn running(&self) -> Result<Arc<Server>, String> {
        let mut slot = self.server.lock().await;
        if let Some((server, used)) = slot.as_mut() {
            if server.alive() {
                *used = Instant::now();
                return Ok(Arc::clone(server));
            }
        }
        *slot = None;
        let program = self.program().ok_or("The translator isn't downloaded")?;
        let started = Instant::now();
        let server = Arc::new(start(&program, &self.model()).await?);
        info!("The translator started in {:?}", started.elapsed());
        *slot = Some((Arc::clone(&server), Instant::now()));
        Ok(server)
    }
}

/// `true`: all there and checked. `false`: cancelled; it goes on from here
/// next time. A broken connection is picked up again for as long as that
/// brings more of the file.
async fn fetch(
    file: &File,
    to: &Path,
    cancel: &CancellationToken,
    progress: &(dyn Fn(u64) + Send + Sync),
) -> Result<bool, String> {
    const TRIES: u32 = 8;
    let there = || std::fs::metadata(to).map_or(0, |file| file.len());
    let most = AtomicU64::new(0);
    let progress = |got: u64| {
        most.fetch_max(got, Ordering::Relaxed);
        progress(got);
    };
    let mut idle = 0;
    loop {
        let before = there();
        let error =
            match download_file(file.url, to, file.size, file.sha256, cancel, &progress).await {
                Ok(done) => return Ok(done),
                Err(e) => e.to_string(),
            };
        idle = if there() > before { 0 } else { idle + 1 };
        // It all came and was wrong: more of the same won't help.
        if idle >= TRIES || most.load(Ordering::Relaxed) >= file.size {
            return Err(error);
        }
        warn!("The download broke off, going on: {error}");
        tokio::select! {
            () = cancel.cancelled() => return Ok(false),
            () = tokio::time::sleep(Duration::from_secs(1 + 3 * u64::from(idle))) => {}
        }
    }
}

/// The first file called `name` in `dir` or the folders in it.
fn find(dir: &Path, name: &str) -> Option<PathBuf> {
    let direct = dir.join(name);
    if direct.is_file() {
        return Some(direct);
    }
    std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|entry| entry.path().join(name))
        .find(|path| path.is_file())
}

/// Unpacks next to `to` first, so a half-done one is never used.
fn unpack(archive: &Path, to: &Path) -> Result<(), String> {
    let half = to.with_extension("half");
    let _ = std::fs::remove_dir_all(&half);
    std::fs::create_dir_all(&half).map_err(|e| e.to_string())?;
    let file = std::fs::File::open(archive).map_err(|e| e.to_string())?;
    #[cfg(windows)]
    zip::ZipArchive::new(file)
        .and_then(|mut zip| zip.extract(&half))
        .map_err(|e| e.to_string())?;
    #[cfg(not(windows))]
    tar::Archive::new(flate2::read::GzDecoder::new(file))
        .unpack(&half)
        .map_err(|e| e.to_string())?;
    let _ = std::fs::remove_dir_all(to);
    std::fs::rename(&half, to).map_err(|e| e.to_string())
}

impl Server {
    fn alive(&self) -> bool {
        let mut guard = self.guard.lock().unwrap_or_else(PoisonError::into_inner);
        matches!(guard.try_wait(), Ok(None))
    }
}

/// Nobody else on this computer can guess it.
fn new_key() -> String {
    use std::hash::{BuildHasher, RandomState};
    // Each `RandomState` is seeded by the system's random numbers.
    let mut hash = Sha256::new();
    for _ in 0..4 {
        hash.update(RandomState::new().hash_one(std::process::id()).to_le_bytes());
    }
    format!("{:x}", hash.finalize())
}

async fn start(program: &Path, model: &Path) -> Result<Server, String> {
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .and_then(|socket| socket.local_addr())
        .map_err(|e| e.to_string())?
        .port();
    let key = new_key();
    let mut command = Command::new(std::env::current_exe().map_err(|e| e.to_string())?);
    command
        .arg(GUARD_FLAG)
        .arg(program)
        .arg("--model")
        .arg(model)
        .args(["--host", "127.0.0.1", "--port", &port.to_string()])
        .args(["--ctx-size", "4096", "--parallel", "1", "--temp", "0"])
        .args(["--chat-template", TEMPLATE])
        .args(["--reasoning", "off", "--no-webui", "--cache-ram", "0"])
        .env("LLAMA_API_KEY", &key)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let server = Server {
        url: format!("http://127.0.0.1:{port}/v1"),
        key,
        guard: Mutex::new(command.spawn().map_err(|e| e.to_string())?),
    };
    let health = format!("http://127.0.0.1:{port}/health");
    let client = reqwest::Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(2))
        .build()
        .map_err(|e| e.to_string())?;
    let until = Instant::now() + START_TIMEOUT;
    while Instant::now() < until {
        if client.get(&health).send().await.is_ok_and(|r| r.status().is_success()) {
            return Ok(server);
        }
        if !server.alive() {
            return Err("The translator stopped while starting".into());
        }
        tokio::time::sleep(Duration::from_millis(40)).await;
    }
    Err("The translator took too long to start".into())
}

const GUARD_FLAG: &str = "--translator-guard";

pub fn is_guard_invocation() -> bool {
    std::env::args_os().nth(1).is_some_and(|arg| arg == GUARD_FLAG)
}

/// Runs the server for as long as the app holds this process's stdin open, so
/// it can't outlive the app even if that crashes. Returns the exit code.
pub fn run_guard() -> i32 {
    let mut args = std::env::args_os().skip(2);
    let Some(program) = args.next() else { return 2 };
    let mut command = Command::new(program);
    command.args(args).stdin(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let Ok(mut server) = command.spawn() else {
        return 1;
    };
    let (closed, app_is_gone) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = std::io::copy(&mut std::io::stdin().lock(), &mut std::io::sink());
        let _ = closed.send(());
    });
    loop {
        if app_is_gone.recv_timeout(Duration::from_millis(200)).is_ok() {
            let _ = server.kill();
            let _ = server.wait();
            return 0;
        }
        if !matches!(server.try_wait(), Ok(None)) {
            return 1;
        }
    }
}

pub fn init(app: &AppHandle) {
    let dir = crate::portable::app_data_dir(app)
        .map(|dir| dir.join("translator"))
        .unwrap_or_default();
    app.manage(Translator::at(dir));
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_secs(60)).await;
            let translator = app.state::<Translator>();
            let mut slot = translator.server.lock().await;
            if slot.as_ref().is_some_and(|(_, used)| used.elapsed() >= IDLE) {
                info!("The translator is idle; stopping it");
                *slot = None;
            }
        }
    });
}

pub fn installed(app: &AppHandle) -> bool {
    matches!(app.state::<Translator>().status(), LocalStatus::Ready { .. })
}

/// The running server, started if need be.
pub async fn server(app: &AppHandle) -> Result<Arc<Server>, String> {
    app.state::<Translator>().running().await
}

/// Starts it ahead of the first translation, when one is likely.
pub fn warm_up(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        if let Err(e) = server(&app).await {
            warn!("The translator didn't start: {e}");
        }
    });
}

#[tauri::command]
#[specta::specta]
pub async fn download_translator(
    app: AppHandle,
    translator: State<'_, Translator>,
) -> Result<(), String> {
    {
        let mut status = translator.lock_status();
        if matches!(
            *status,
            LocalStatus::Downloading { .. } | LocalStatus::Ready { .. } | LocalStatus::Unsupported
        ) {
            return Ok(());
        }
        *status = LocalStatus::Downloading { percent: 0 };
    }
    let _ = LocalStatus::Downloading { percent: 0 }.emit(&app);
    let cancel = CancellationToken::new();
    *translator.cancel.lock().unwrap_or_else(PoisonError::into_inner) = cancel.clone();
    let status = match translator.install(&app, &cancel).await {
        Ok(_) => translator.on_disk(),
        Err(error) => {
            warn!("Downloading the translator failed: {error}");
            LocalStatus::Failed { error }
        }
    };
    translator.set(&app, status);
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub fn cancel_translator_download(translator: State<'_, Translator>) {
    translator
        .cancel
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .cancel();
}

/// Stops it and gives its space back.
#[tauri::command]
#[specta::specta]
pub async fn remove_translator(
    app: AppHandle,
    translator: State<'_, Translator>,
) -> Result<(), String> {
    *translator.server.lock().await = None;
    if translator.dir.is_dir() {
        std::fs::remove_dir_all(&translator.dir).map_err(|e| e.to_string())?;
    }
    translator.set(&app, translator.on_disk());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    #[ignore = "downloads the engine, 18 to 32 MB"]
    async fn the_engine_downloads_and_unpacks() {
        let dir = tempfile::tempdir().unwrap();
        let (archive, to) = (dir.path().join("engine.partial"), dir.path().join(ENGINE_DIR));
        let cancel = CancellationToken::new();
        assert!(fetch(&ENGINE.unwrap(), &archive, &cancel, &|_| ()).await.unwrap());
        unpack(&archive, &to).unwrap();
        let program = find(&to, SERVER).unwrap();
        let out = Command::new(program).arg("--version").output().unwrap();
        assert!(out.status.success(), "{out:?}");
    }
}
