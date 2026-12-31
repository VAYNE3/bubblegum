// Stand-in for the app's backend, for looking at pages in a browser.
(() => {
  const q = new URLSearchParams(location.search);
  const day = (n) => { const d = new Date(Date.now() - n * 864e5); return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`; };
  const empty = q.has("empty");
  const words = [1284, 940, 1630, 420, 2210, 1875, 760, 0, 0, 1320, 1490, 980, 2040, 310, 0, 640, 1180, 890, 1500, 1720, 0, 0, 260, 700, 540, 1010, 330, 0];
  const usage = empty ? [] : words.map((w, i) => ({ day: day(i), words: w, seconds: w / 2.27, dictations: Math.ceil(w / 40) })).filter((d) => d.words).reverse();
  const texts = [
    "سلام، جلسه‌ی فردا رو می‌ندازیم ساعت سه بعدازظهر. لطفاً فایل طراحی رو هم تا قبلش بفرست.",
    "Let's ship the new onboarding on Thursday, and keep Friday free for whatever breaks.",
    "این فیچر جدید خیلی خوبه، ولی باید پرفورمنسش رو روی گوشی‌های قدیمی‌تر هم تست کنیم.",
    "Thanks for the notes. I moved the chart up and cut the second paragraph.",
    "یه یادداشت برای خودم: فردا صبح قبل از جلسه نسخه‌ی جدید رو برای تیم بفرستم.",
    "Can we move the call to four? I'm on the train until half past three.",
  ];
  const entry = (i) => ({ id: 90 - i, file_name: `a${i}.wav`, timestamp: Math.floor(Date.now() / 1000) - i * 5400 - 300, saved: i === 1, title: "", transcription_text: texts[i % texts.length], post_processed_text: null, post_process_prompt: null, post_process_requested: false, source_name: null });
  const key = (id, b) => ({ id, name: id, description: "", default_binding: b, current_binding: b });
  const model = (o) => ({ description: "", filename: "x", source: "Local", size_mb: 79, is_downloaded: false, is_downloading: false, partial_size: 0, accuracy_score: 0.9, speed_score: 0.9, supports_translation: false, is_recommended: false, supported_languages: ["en"], supports_language_selection: false, is_custom: false, supports_streaming: true, supports_language_detection: false, ...o });
  const prov = (id, label) => ({ id, label, base_url: "", allow_base_url_edit: false, models_endpoint: null, supports_structured_output: true, api_format: "open_ai" });
  const settings = {
    bindings: { transcribe: key("transcribe", "option+space"), transcribe_with_post_process: key("transcribe_with_post_process", "option+shift+space"), edit_selection: key("edit_selection", "ctrl+shift+space"), cancel: key("cancel", "escape"), record_note: key("record_note", "option+shift+n") },
    shortcut_activation: "hold_or_toggle", hold_threshold_ms: 300, audio_feedback: true, audio_feedback_volume: 0.6, sound_theme: "marimba", selected_model: "bubblegum-duo", onboarding_completed: !q.has("onboarding"),
    selected_language: "auto", spoken_languages: ["fa", "en"], custom_words: ["Bubblegum", "Parakeet", "ویسپر"], theme: q.get("theme") || "light",
    snippets: [{ trigger: "my email", text: "hello@example.com" }, { trigger: "خط بعدی", text: "\n" }, { trigger: "پاراگراف جدید", text: "\n\n" }, { trigger: "next line", text: "\n" }, { trigger: "new paragraph", text: "\n\n" }],
    post_process_enabled: true, post_process_provider_id: "apple_intelligence", post_process_providers: [prov("openai", "OpenAI"), prov("apple_intelligence", "Apple Intelligence")], post_process_api_keys: {}, post_process_models: {}, post_process_prompts: [{ id: "default_improve_transcriptions", name: "Improve Transcriptions", prompt: "Clean this transcript.\n${output}" }], post_process_selected_prompt_id: "default_improve_transcriptions",
    overlay_style: "live", overlay_position: "bottom", history_limit: 100, recording_retention_period: "preserve_limit", model_unload_timeout: "never", paste_method: "ctrl_v", clipboard_handling: "dont_modify", auto_submit_key: "enter", vad_enabled: true, vad_backend: "silero", long_form_chunking: true, show_tray_icon: true, app_language: "en", keyboard_implementation: "handy_keys", language_detection: "auto", update_checks_enabled: true, debug_mode: q.has("debug"), word_correction_threshold: 0.18, typing_tool: "auto", translate_enabled: true, translate_style: q.get("style") || "casual", translate_engine: "local", show_whats_new_on_update: q.has("news"), whats_new_last_seen_version: q.get("seen") ?? "1.1.1",
  };
  const T = {
    ...window.__notes(empty), get_translate_state: () => ({ local: q.has("ready") ? { state: "ready", megabytes: 2508 } : { state: "missing", megabytes: 2508 }, online: null }), get_update_status: () => (q.has("update") ? { state: "ready", version: "1.3.0" } : { state: "up_to_date" }),
    get_app_settings: () => settings, get_default_settings: () => settings, get_usage: () => usage,
    get_history_entries: (a) => ({ entries: empty || a.cursor ? [] : Array.from({ length: Math.min(a.limit || 9, 9) }, (_, i) => entry(i)), has_more: false }),
    get_available_models: () => [model({ id: "bubblegum-duo", name: "Bubblegum", description: "Persian and English, live, and light on battery.", is_downloaded: true, supports_language_selection: true, supported_languages: ["fa", "en"], is_recommended: true, supports_language_detection: true }), model({ id: "handy-computer/parakeet-unified-en-0.6b-gguf/x.gguf", name: "Parakeet Unified EN 0.6B", size_mb: 697, is_downloaded: q.has("english"), source: { HuggingFace: { repo_id: "handy-computer/parakeet-unified-en-0.6b-gguf", revision: "main" } } })],
    get_current_model: () => "bubblegum-duo", get_transcription_model_status: () => "bubblegum-duo", get_model_load_status: () => ({ is_loaded: true, current_model: "bubblegum-duo" }),
    get_language_status: () => ({ kind: "auto" }), get_retired_models: () => [], get_active_notices: () => [], get_available_microphones: () => [{ index: "default", name: "Default", is_default: true }], get_available_output_devices: () => [{ index: "default", name: "Default", is_default: true }],
    get_secure_input_status: () => ({ active: false, blocked: false, owner: null }), is_update_checks_locked: () => false, check_custom_sounds: () => ({ start: false, stop: false }), get_available_accelerators: () => ({ transcribe: ["auto"], gpu_devices: [] }), get_available_typing_tools: () => ["auto"], get_app_dir_path: () => "~/Library/Application Support/Bubblegum", get_log_dir_path: () => "~/Library/Logs/Bubblegum", check_apple_intelligence_available: () => true, get_microphone_channels: () => 1, is_language_detector_downloaded: () => true, get_keyboard_implementation: () => "handy_keys",
    "plugin:app|version": () => "1.2.1", "plugin:app|name": () => "Bubblegum", "plugin:os|locale": () => "en-US", is_accessibility_allowed: () => !q.has("perm"), request_accessibility: () => true, "plugin:macos-permissions|check_microphone_permission": () => !q.has("perm"),
  };
  const cbs = new Map(), subs = {}; let n = 1;
  window.__TAURI_INTERNALS__ = {
    metadata: { currentWindow: { label: "main" }, currentWebview: { windowLabel: "main", label: "main" } }, plugins: {},
    transformCallback: (cb) => { cbs.set(++n, cb); return n; }, unregisterCallback: (i) => cbs.delete(i), convertFileSrc: (p) => p,
    invoke: async (cmd, args = {}) => {
      if (cmd === "plugin:event|listen") { (subs[args.event] ||= []).push(args.handler); return args.handler; }
      if (cmd === "change_selected_language_setting") settings.selected_language = args.language;
      if (cmd in T) return structuredClone(T[cmd](args));
      if (!cmd.startsWith("plugin:")) console.debug("no mock:", cmd);
      return null;
    },
  };
  window.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener() {} };
  window.__TAURI_OS_PLUGIN_INTERNALS__ = { platform: "macos", os_type: "macos", family: "unix", arch: "aarch64", version: "15", eol: "\n", exe_extension: "" };
  window.__emit = (event, payload) => (subs[event] || []).forEach((h) => cbs.get(h)?.({ event, id: 1, payload }));
  window.__events = subs;
})();
