# Bubblegum: working notes

Dictation app for Mac and Windows. Handy v0.10.3 (Tauri 2, Rust and React) with tinyasr for Persian and Parakeet for English.
The interface is English only. Persian is only something the app hears and types.

## Where things are

| Path | What |
|---|---|
| `handy/` | The app. Its own rules are in `handy/AGENTS.md` |
| `handy/src-tauri/src/engine_supervisor/duo.rs` | The two engines side by side |
| `handy/src-tauri/crates/tinyasr/` | Persian engine used by the app. `tinyasr/` is an identical copy used by `bench/`: change both |
| `handy/src-tauri/resources/bubblegum/` | Bundled models (`fa.tzf`, `en-fa.tzf`) |
| `i18n/build.py`, `i18n/new.txt` | Generate the app's strings. Edit these, not the locale files, then run `python3 i18n/build.py` here |
| `preview/` | The interface in a browser with a fake backend. `node shots.mjs` there remakes the README pictures in `docs/screens/` |
| `bench/`, `data/*.py`, `train/` | Accuracy, CPU and training scripts |

Not in git, only on the Mac: `data/` (7 GB of audio), `ck/` (training checkpoints), `dl/` (Parakeet), `.venv/`, caches.

## Build and check

```bash
source env.sh && cd handy
bunx tauri build --bundles app -- --offline   # app lands in $TMPDIR/target-handy/release/bundle/macos
bunx tauri build --target universal-apple-darwin --bundles app -- --offline   # Apple Silicon and Intel, for releases
bunx tsc --noEmit; bunx eslint src; bun run check:translations; bun run check:color-fallbacks
cd src-tauri && cargo test --offline
```

`env.sh` keeps build caches in the temp folder; a restart may clear them, and then the first build needs the network
(leave out `--offline`).

Windows is built on GitHub: `gh workflow run windows.yml`, then download the `windows` artifact. The run installs the app
and has it transcribe an English sentence.

## Accessibility on macOS 27.3 and later

- The permission is now System Settings > Privacy & Security > System & App Protection Override: a list with + and −,
  for all apps or chosen ones. The old request shows no window and adds nothing to the list.
- `handy/src-tauri/src/commands/accessibility.rs` asks about all apps and always opens that page.
  Do not go back to `tauri-plugin-macos-permissions` for this check: it says yes when a single app is allowed.
- The app is signed ad hoc, so every build is a new app to macOS: remove the old Bubblegum from the list and add it again.
  A Developer ID certificate would end that.

## Decisions

- The fine-tuned Persian model was no better (live conversational word error 14.2% against 13.8%), so the original ships.
- Live Persian runs on one thread and re-reads less often to save battery: about 45 to 50% of a core, was 68 to 76%.
  Conversational error with that setting: 14.2%.
- The whole app is GPL-3.0-or-later because of tinyasr.

## Not tested yet

Real microphone dictation, pasting into other apps, and Voice Edit: they need the Accessibility permission.
Per-app writing styles, as in Wispr Flow, are not built.
