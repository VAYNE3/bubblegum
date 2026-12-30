![Bubblegum, dictation in Persian and English](docs/screens/hero.jpg)

# Bubblegum

Say it, don't type it. Hold a shortcut, talk, and your words appear where your cursor is. Record a meeting, and it writes the notes.

**One engine, two languages, under 75 MB.** A compact engine is built in. It understands Persian and English together and switches between them by itself. There is nothing else to download, no account, and it runs on your own computer, even offline.

**[Download for Mac or Windows](https://github.com/VAYNE3/bubblegum/releases/latest)**

| | File | Works on |
|---|---|---|
| Mac | `Bubblegum-1.2.0-mac-universal.zip` | macOS 11 or later, Apple Silicon and Intel |
| Windows | `Bubblegum-1.2.0-windows-x64-setup.exe` | Windows 10 or 11, 64-bit |

## What it does

- **Two languages, one small engine.** Persian and English live in the same built-in engine, under 75 MB in all. Mix them in one sentence; there is no switch to press.
- **Dictate anywhere.** If you can type there, you can talk there.
- **Notes for your meetings.** It writes down you and the call, then sums it up.
- **Say it in Persian, type it in English.** One more press of Space translates it, in the style you pick.
- **Edit by voice.** Select text and say what to change.
- **Private.** Your voice is turned into text on your computer. It is never uploaded.
- **Light.** Live Persian dictation uses about half of one processor core on an Apple Silicon Mac, and only while you talk.
- **Stays up to date.** From 1.1.0 on, new versions install themselves.
- **Free and open source.** No subscription, no limits.

Want even more accurate English? A larger model (697 MB) is one click away, and optional.

## See your words as you say them

![A small panel showing live Persian and English text](docs/screens/live.jpg)

Hold the shortcut and talk, or tap it to go hands-free. It is <kbd>Option</kbd> <kbd>Space</kbd> on a Mac and <kbd>Ctrl</kbd> <kbd>Space</kbd> on Windows, and you can change it.

## Say it in Persian, type it in English

![The translation settings, with one sentence in five styles](docs/screens/translate.jpg)

Dictate in Persian and press <kbd>Space</kbd> once more when you're done. It is typed in English that sounds like you wrote it: Gen Z, Casual, Friendly, Professional or Short.

- **Holding the shortcut?** Let go of Space only, then press it again. **Hands-free?** Just press Space.
- **It can stay on your computer.** The translator is a single 2.5 GB download and then works offline. It needs an Apple Silicon Mac or a 64-bit Windows PC, and about 3 GB of free memory while it works.
- **It says what you meant.** Persian expressions become English ones. On a Mac with Apple Intelligence turned on, a second pass rewrites the sentence the way an English speaker would.
- **Or use an online service** with your own key. Then the text is sent to that service, never your voice.

## Notes for your meetings

![The Notes page, with a meeting's summary](docs/screens/notes.jpg)

Press Record and talk. Bubblegum listens to your microphone and to the call on your computer, and writes down both, marked **Me** and **Others**. No bot joins the meeting, there is no time limit, and only the text is kept.

- Type your own notes while it records.
- Get a summary with decisions and next steps, from the AI service you choose. Apple Intelligence does it on your Mac, best in English; for Persian, an online service or Claude does better.
- Search every word that was said.

Hearing the call needs macOS 14.6 or later, or Windows. On older Macs it records your microphone only. Tell the others before you record them: in many places you need their permission.

### Ask Claude or ChatGPT about them

On the Notes page, press **Connect** next to Claude or ChatGPT, then restart that app. You can ask "what did we decide yesterday?" or "summarize my last call and save it to the note". Claude Code, Codex and any other app that supports MCP work too.

This works with the apps on your computer, not with the ChatGPT or Claude websites. It is off until you connect an app, and what the app reads goes to its AI service.

## Edit by voice

![The Smart Edit page](docs/screens/smart-edit.jpg)

Select text, hold the Voice Edit shortcut and say what to change: "make it shorter", "translate to English". Smart Edit can also tidy what you dictate before it is typed.

Both are optional and use the AI service you choose. Apple Intelligence keeps the text on your Mac; an online service receives the text, never your voice.

## Your words, your shortcuts

![The Dictionary page, with custom words and snippets](docs/screens/dictionary.jpg)

Add names and terms it should know. Make snippets, so that saying "my email" types the whole address.

## Go back to anything you said

![The History page](docs/screens/history.jpg)

## Light or dark

![The Home page in light and dark](docs/screens/dark.jpg)

The pictures show the real interface with sample data.

## Install

**Mac**

1. Unzip the download and move Bubblegum to Applications.
2. Open it. The app is not notarized by Apple, so macOS stops it the first time: go to System Settings > Privacy & Security and choose **Open Anyway**.
3. Allow the microphone and Accessibility when Bubblegum asks. It needs the second one to type for you.

**Windows**

1. Run the installer. It is not signed, so SmartScreen may appear: choose **More info**, then **Run anyway**.
2. Allow the microphone if Windows asks.

The Windows version is new. Every build is installed and made to transcribe a sentence automatically, but it has had little use on real PCs. If something is off, please [open an issue](https://github.com/VAYNE3/bubblegum/issues).

## Updates

Bubblegum looks for a new version every few hours, downloads it in the background and installs it when you aren't using it. To check yourself or turn this off, go to **Settings > App**.

Version 1.0.0 can't do this yet, so moving from it takes one last download. On a Mac you also have to allow Accessibility once more after that: remove the old Bubblegum from the list and add the new one.

## Build it yourself

You need [Rust](https://rustup.rs), [Bun](https://bun.sh) and CMake. On a Mac:

```bash
cd app
bun install
rustup target add aarch64-apple-darwin x86_64-apple-darwin
CMAKE_POLICY_VERSION_MINIMUM=3.5 bun run tauri build --target universal-apple-darwin --bundles app
```

The Windows steps are in [`windows.yml`](.github/workflows/windows.yml). [`NOTES.md`](NOTES.md) explains how the project is laid out.

## Licence

[GPL-3.0-or-later](LICENSE). Open-source parts and their licences are listed in [THIRD-PARTY.md](THIRD-PARTY.md).
