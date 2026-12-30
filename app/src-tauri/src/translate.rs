//! Dictate in Persian, press Space once more, and it's typed in English, in
//! the style the user picked. The translator is a language model that runs on
//! this computer (`translate/local.rs`), or the online service set up in
//! Smart Edit.

pub mod local;
mod persian;
mod polish;
mod prompt;

use crate::settings::{
    self, AppSettings, PostProcessApiFormat, PostProcessProvider, APPLE_INTELLIGENCE_PROVIDER_ID,
};
use crate::shortcut;
use log::{debug, warn};
use serde::{Deserialize, Serialize};
use specta::Type;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, State};

/// The bare Space that asks for a translation while a dictation runs.
pub const BINDING: &str = "translate";
/// The only shortcut a translation can follow.
const DICTATE: &str = "transcribe";

/// A long dictation on a slow computer, the model's start included.
const TIMEOUT: Duration = Duration::from_secs(180);
/// How long the text waits for a second Space while the shortcut's modifier
/// is still held.
const CHORD_WAIT: Duration = Duration::from_millis(500);
/// A Space this soon after the shortcut was let go is the same press,
/// repeating because its modifier went up first.
const SAME_PRESS: Duration = Duration::from_millis(150);

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, Type, Default)]
#[serde(rename_all = "snake_case")]
pub enum TranslateStyle {
    GenZ,
    #[default]
    Casual,
    Friendly,
    Professional,
    Direct,
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, Type, Default)]
#[serde(rename_all = "snake_case")]
pub enum TranslateEngine {
    /// The model on this computer.
    #[default]
    Local,
    /// The service set up in Smart Edit.
    Online,
}

/// The online service, when one is set up that can translate. Apple's model
/// can't: it doesn't know Persian.
fn online(settings: &AppSettings) -> Option<(&PostProcessProvider, String, String)> {
    let provider = settings.active_post_process_provider()?;
    let of = |map: &std::collections::HashMap<String, String>| {
        map.get(&provider.id).map(|v| v.trim().to_string()).unwrap_or_default()
    };
    let (model, key) = (of(&settings.post_process_models), of(&settings.post_process_api_keys));
    let usable = provider.id != APPLE_INTELLIGENCE_PROVIDER_ID
        && !model.is_empty()
        && (!key.is_empty() || provider.id == "custom");
    usable.then_some((provider, key, model))
}

/// Whether a press of Space can translate right now.
fn ready(app: &AppHandle, settings: &AppSettings) -> bool {
    settings.translate_enabled
        && match settings.translate_engine {
            TranslateEngine::Local => local::installed(app),
            TranslateEngine::Online => online(settings).is_some(),
        }
}

/// Where the current dictation stands with the extra press of Space.
#[derive(Debug, Default)]
struct Press {
    /// This dictation can still be translated.
    open: bool,
    asked: bool,
    /// The shortcut ended the dictation and its modifier is still down.
    chord: bool,
    /// When the shortcut was last let go.
    released: Option<Instant>,
}

impl Press {
    /// Space alone. `false`: it doesn't count.
    fn space(&mut self, now: Instant) -> bool {
        let same = self
            .released
            .is_some_and(|at| now.saturating_duration_since(at) < SAME_PRESS);
        if !self.open || same {
            return false;
        }
        self.asked = true;
        true
    }

    /// The whole shortcut again, its modifier never let go.
    fn again(&mut self) -> bool {
        if !(self.open && self.chord) {
            return false;
        }
        self.asked = true;
        true
    }
}

static PRESS: Mutex<Press> = Mutex::new(Press {
    open: false,
    asked: false,
    chord: false,
    released: None,
});

fn press() -> MutexGuard<'static, Press> {
    PRESS.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A dictation began.
pub fn recording_started(app: &AppHandle, binding: &str) {
    let open = binding == DICTATE && ready(app, &settings::get_settings(app));
    *press() = Press {
        open,
        ..Press::default()
    };
    let _ = app.emit_to("recording_overlay", "translate-ready", open);
    if open {
        shortcut::set_translate_shortcut(app, true);
    }
}

/// The dictation was stopped; its text is on the way.
pub fn recording_stopped() {
    let mut press = press();
    press.chord = press.open && modifier_down();
}

/// The dictation is over, one way or another.
pub fn recording_ended(app: &AppHandle) {
    *press() = Press::default();
    shortcut::set_translate_shortcut(app, false);
}

/// The dictation shortcut went up or down. `true`: it was the press that asks
/// for a translation, and starts nothing.
pub fn shortcut_event(binding: &str, is_pressed: bool) -> bool {
    if binding != DICTATE {
        return false;
    }
    let mut press = press();
    if !is_pressed {
        press.released = Some(Instant::now());
        return false;
    }
    press.again()
}

/// Space alone was pressed. `true`: the dictation ends here and gets
/// translated.
pub fn space_pressed(app: &AppHandle) -> bool {
    let asked = press().space(Instant::now());
    if asked && settings::get_settings(app).translate_engine == TranslateEngine::Local {
        // It loads while the last words are still being written down.
        local::warm_up(app);
    }
    asked
}

/// Whether the text that is about to be typed should be translated. Waits a
/// moment only while the user still holds the shortcut's modifier.
pub async fn settle(app: &AppHandle) -> bool {
    let until = Instant::now() + CHORD_WAIT;
    let asked = loop {
        {
            let mut press = press();
            press.chord &= modifier_down();
            if !press.open || press.asked || !press.chord || Instant::now() >= until {
                break std::mem::take(&mut *press).asked;
            }
        }
        tokio::time::sleep(Duration::from_millis(15)).await;
    };
    shortcut::set_translate_shortcut(app, false);
    asked
}

/// Whether Option, Control, Command or Shift is physically held.
#[cfg(target_os = "macos")]
fn modifier_down() -> bool {
    #[link(name = "CoreGraphics", kind = "framework")]
    extern "C" {
        fn CGEventSourceFlagsState(state: i32) -> u64;
    }
    const HARDWARE: i32 = 1;
    // Shift, Control, Option and Command, not Caps Lock or Fn.
    const HELD: u64 = 0x1E_0000;
    // SAFETY: it takes a plain number and only reads the keyboard's state.
    unsafe { CGEventSourceFlagsState(HARDWARE) & HELD != 0 }
}

#[cfg(target_os = "windows")]
fn modifier_down() -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        GetAsyncKeyState, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT,
    };
    [VK_CONTROL, VK_MENU, VK_SHIFT, VK_LWIN, VK_RWIN]
        .iter()
        // SAFETY: it takes a plain number and only reads the key's state.
        .any(|key| unsafe { GetAsyncKeyState(key.0 as i32) } < 0)
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
fn modifier_down() -> bool {
    false
}

/// `text` in English, in the user's style. `None`: it couldn't be done.
pub async fn translate(app: &AppHandle, text: &str) -> Option<String> {
    let settings = settings::get_settings(app);
    let style = settings.translate_style;
    let work = async {
        match settings.translate_engine {
            TranslateEngine::Online => {
                let (provider, key, model) = online(&settings).ok_or("No service is set up")?;
                ask(provider, key, &model, style, text).await
            }
            TranslateEngine::Local => {
                let server = local::server(app).await?;
                ask_here(&server.url, &server.key, style, text).await
            }
        }
    };
    let started = Instant::now();
    match tokio::time::timeout(TIMEOUT, work).await {
        Ok(Ok(text)) => {
            debug!("Translated in {:?}", started.elapsed());
            (!text.is_empty()).then_some(text)
        }
        Ok(Err(e)) => {
            warn!("Translating failed: {e}");
            None
        }
        Err(_) => {
            warn!("Translating took longer than {TIMEOUT:?}");
            None
        }
    }
}

fn on_this_computer(url: &str) -> PostProcessProvider {
    PostProcessProvider {
        // The kind that is told not to think out loud.
        id: "custom".into(),
        label: String::new(),
        base_url: url.into(),
        allow_base_url_edit: false,
        models_endpoint: None,
        supports_structured_output: false,
        api_format: PostProcessApiFormat::OpenAi,
    }
}

async fn ask_here(url: &str, key: &str, style: TranslateStyle, text: &str) -> Result<String, String> {
    let provider = on_this_computer(url);
    let mut out: Vec<String> = Vec::new();
    for piece in persian::pieces(text) {
        let answer = crate::llm_client::send_chat_completion_with_schema(
            &provider,
            key.into(),
            "local",
            prompt::for_this_computer(style, piece),
            None,
            None,
            true,
        )
        .await?
        .unwrap_or_default();
        let draft = prompt::tidy(&answer);
        let said = polish::polish(style, &draft).await.unwrap_or(draft);
        let done = prompt::finish(style, piece, &said);
        if done.is_empty() {
            return Err("The translator said nothing".into());
        }
        out.push(done);
    }
    let gap = if style == TranslateStyle::GenZ { ", " } else { " " };
    Ok(out.join(gap))
}

async fn ask(
    provider: &PostProcessProvider,
    key: String,
    model: &str,
    style: TranslateStyle,
    text: &str,
) -> Result<String, String> {
    let instructions = prompt::instructions(style);
    let material = prompt::material(text);
    let answer = if provider.api_format == PostProcessApiFormat::OpenAi {
        let quiet = matches!(provider.id.as_str(), "custom" | "openrouter");
        crate::llm_client::send_chat_completion_with_schema(
            provider,
            key,
            model,
            material,
            Some(instructions),
            None,
            quiet,
        )
        .await?
    } else {
        let all = format!("{instructions}\n\n{material}");
        crate::llm_client::send_chat_completion(provider, key, model, all, false).await?
    };
    let answer = answer.unwrap_or_default();
    Ok(prompt::tidy(crate::actions::strip_think_block(&answer)))
}

/// What the settings page needs to know.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Type)]
pub struct TranslateState {
    pub local: local::LocalStatus,
    /// The name of the online service that would be used, if one is set up.
    pub online: Option<String>,
}

#[tauri::command]
#[specta::specta]
pub fn get_translate_state(app: AppHandle, local: State<'_, local::Translator>) -> TranslateState {
    let settings = settings::get_settings(&app);
    TranslateState {
        local: local.status(),
        online: online(&settings).map(|(provider, ..)| provider.label.clone()),
    }
}

#[tauri::command]
#[specta::specta]
pub fn change_translate_setting(
    app: AppHandle,
    enabled: bool,
    style: TranslateStyle,
    engine: TranslateEngine,
) -> Result<(), String> {
    let mut settings = settings::get_settings(&app);
    settings.translate_enabled = enabled;
    settings.translate_style = style;
    settings.translate_engine = engine;
    settings::write_settings(&app, settings);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open() -> Press {
        Press {
            open: true,
            ..Press::default()
        }
    }

    #[test]
    fn space_asks_once_the_dictation_can_be_translated() {
        let now = Instant::now();
        assert!(!Press::default().space(now));
        let mut press = open();
        assert!(press.space(now));
        assert!(press.asked);
    }

    #[test]
    fn a_space_still_held_from_the_shortcut_does_not_ask() {
        let now = Instant::now();
        let mut press = open();
        press.released = Some(now);
        assert!(!press.space(now + Duration::from_millis(60)));
        assert!(!press.asked);
        assert!(press.space(now + Duration::from_millis(200)));
    }

    #[test]
    fn the_shortcut_again_asks_only_while_its_modifier_is_held() {
        let mut press = open();
        assert!(!press.again());
        press.chord = true;
        assert!(press.again());
        let mut closed = Press {
            chord: true,
            ..Press::default()
        };
        assert!(!closed.again());
    }

    #[test]
    fn an_online_service_needs_a_key_and_a_model() {
        let mut settings = settings::get_default_settings();
        settings.post_process_provider_id = APPLE_INTELLIGENCE_PROVIDER_ID.into();
        assert!(online(&settings).is_none());
        settings.post_process_provider_id = "openai".into();
        settings
            .post_process_models
            .insert("openai".into(), "some-model".into());
        assert!(online(&settings).is_none());
        settings
            .post_process_api_keys
            .insert("openai".into(), "test".into());
        assert!(online(&settings).is_some());
    }

    /// To read what a model makes of real sentences, after changing it or the
    /// prompt: start llama-server, put one sentence a line in a file, then
    /// `TRANSLATE_URL=http://127.0.0.1:8080/v1 TRANSLATE_LINES=file cargo test
    /// --lib read_translations -- --ignored --nocapture`.
    #[tokio::test]
    #[ignore = "needs a running translator"]
    async fn read_translations() {
        use TranslateStyle::*;
        let url = std::env::var("TRANSLATE_URL").unwrap();
        let lines = std::fs::read_to_string(std::env::var("TRANSLATE_LINES").unwrap()).unwrap();
        for line in lines.lines() {
            println!("\n{line}");
            for style in [GenZ, Casual, Friendly, Professional, Direct] {
                let started = Instant::now();
                let text = ask_here(&url, "test", style, line).await;
                println!("  {style:?} {:.1?}: {}", started.elapsed(), text.unwrap());
            }
        }
    }
}
