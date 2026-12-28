# Bubblegum

Dictation for the Mac: hold a shortcut, talk in Persian or English, and the words appear where your cursor is. Speech is recognized on the Mac itself.

Bubblegum is a redesigned fork of [Handy](https://github.com/cjpais/Handy) by CJ Pais (MIT, see `LICENSE-Handy-MIT`). Persian speech is recognized by [tinyasr](https://github.com/dkaraush/tinyasr) (GPL-3.0-or-later), so the whole app is GPL-3.0-or-later; see `LICENSE`. English uses NVIDIA's Parakeet, downloaded separately under its own licence.

Build: `bun install`, then `bun run tauri build --bundles app`.
