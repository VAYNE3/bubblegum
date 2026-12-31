# Bubblegum: working notes

Dictation and notes app for Mac and Windows: Tauri 2, Rust and React. One built-in engine for Persian and English, under 75 MB. Parakeet is an optional, larger English model.
The interface is English only. Persian is only something the app hears and types.

## Where things are

| Path | What |
|---|---|
| `app/` | The app. Its own rules are in `app/DEVELOPMENT.md` |
| `app/src-tauri/src/engine_supervisor/duo.rs` | The two engines side by side |
| `app/src-tauri/crates/tinyasr/` | Persian engine used by the app. `tinyasr/` is an identical copy used by `bench/`: change both |
| `app/src-tauri/resources/bubblegum/` | Bundled models (`fa.tzf`, `en-fa.tzf`) |
| `app/src-tauri/src/notes/` | Notes: recording, storage, summaries, and the MCP server (`Bubblegum --mcp`) that Claude and ChatGPT use |
| `app/src-tauri/src/translate.rs`, `translate/` | Persian to English with one more Space: the key, the prompts, and the translator that runs here (llama.cpp and one model, downloaded on request) |
| `app/src/components/whats-new/` | What an update brought. A version with something to learn gets a guide in `WhatsNewModal.tsx` |
| `app/src-tauri/src/updates.rs` | Automatic updates |
| `release.sh` | Signs and packs a release |
| `i18n/build.py`, `i18n/new.txt` | Generate the app's strings. Edit these, not the locale files, then run `python3 i18n/build.py` here |
| `preview/` | The interface in a browser with a fake backend. `node shots.mjs` there remakes the README pictures in `docs/screens/` |
| `bench/`, `data/*.py`, `train/` | Accuracy, CPU and training scripts |

Not in git, only on the Mac: `data/` (7 GB of audio), `ck/` (training checkpoints), `dl/` (Parakeet), `.venv/`, caches.

## Build and check

```bash
source env.sh && cd app
bunx tauri build --bundles app -- --offline   # app lands in $TMPDIR/target-app/release/bundle/macos
bunx tauri build --target universal-apple-darwin --bundles app -- --offline   # Apple Silicon and Intel, for releases
bunx tsc --noEmit; bunx eslint src; bun run check:translations; bun run check:color-fallbacks
cd src-tauri && cargo test --offline
```

`env.sh` keeps build caches in the temp folder; a restart may clear them, and then the first build needs the network
(leave out `--offline`).

Windows is built on GitHub: `gh workflow run windows.yml`, then download the `windows` artifact. The run installs the app
and has it transcribe an English sentence.

## Release

1. Raise the version in `app/src-tauri/tauri.conf.json`, `Cargo.toml` and `Cargo.lock`, and write `app/src/content/release-notes/<version>.md`.
2. Build the universal Mac app, then `./release.sh mac`.
3. Run the Windows workflow and put its setup in `.out/` as `Bubblegum-<version>-windows-x64-setup.exe`, then `./release.sh publish`.
4. Upload to a GitHub release tagged `v<version>`: the Mac `.zip`, the `.app.tar.gz`, the Windows setup and `latest.json`. Installed apps read `latest.json` from the newest release, so publish only when all four are there.

**The keys are in `~/.bubblegum-signing`, only on the Mac, and never in git.** Without `update.key` installed apps refuse every
later update, and without the certificate Macs ask for all permissions again. Keep a backup.

## Accessibility on macOS 27.3 and later

- The permission is now System Settings > Privacy & Security > System & App Protection Override: a list with + and −,
  for all apps or chosen ones. The old request shows no window and adds nothing to the list.
- `app/src-tauri/src/commands/accessibility.rs` asks about all apps and always opens that page.
  Do not go back to `tauri-plugin-macos-permissions` for this check: it says yes when a single app is allowed.
- Releases are signed with our own certificate, so macOS sees the same app after an update and keeps its permissions.
  1.0.0 and plain local builds are signed ad hoc: each is a new app to macOS, to be removed from the list and added again.
- Only a Developer ID certificate would end the "Open Anyway" step of a first install.

## Decisions

- The fine-tuned Persian model was no better (live conversational word error 14.2% against 13.8%), so the original ships.
- Live Persian runs on one thread and re-reads less often to save battery: about 45 to 50% of a core, was 68 to 76%.
  Conversational error with that setting: 14.2%.
- The whole app is GPL-3.0-or-later because of tinyasr.

- Translation runs TranslateGemma 4B in llama.cpp. Gemma 4 E2B was tried first and got amounts and days wrong. The model
  only follows its own short prompt format, so weekdays and idioms are handled in `translate/persian.rs`. To read what it
  makes of real sentences, see `read_translations` in `translate.rs`.
- It keeps the shape of the Persian sentence, and examples or a second prompt only confuse it. So `translate/polish.rs`
  has Apple's model reword the English (about half a second), and `same_facts` throws the new text away when a number,
  day, name, question or "not" went missing. Without Apple Intelligence the first translation is typed.

## Not tested yet

- The translator on Windows.
- Translating through an online service: it needs somebody's key.
- Pasting into other apps and Voice Edit: they need the Accessibility permission.
- Notes on a real call, on an Intel Mac, and sound recording on a real Windows PC.
- Automatic updates on Windows. On a Mac they were tried end to end: on quitting and while idle.
- Per-app writing styles are not built.
