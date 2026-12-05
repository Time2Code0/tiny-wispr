<p align="center">
  <img src="./src-tauri/app-icon.svg" width="96" height="96" alt="Tiny Wispr logo" />
</p>

<h1 align="center">Tiny Wispr</h1>

<p align="center">Local, private dictation. Hold a key, speak, release.</p>

<p align="center">
  <a href="https://github.com/Time2Code0/tiny-wispr/releases/latest"><strong>Download</strong></a> ·
  <a href="./docs/README.md">Docs</a> ·
  <a href="./docs/user/privacy.md">Privacy</a> ·
  <a href="./CHANGELOG.md">Changelog</a> ·
  <a href="https://github.com/Time2Code0/tiny-wispr/issues">Issues</a>
</p>

<p align="center">
  <img src="./.github/readme/hero.webp" width="100%" alt="The Tiny Wispr home screen with dictation stats and history, and below it the pill listening" />
</p>

Tiny Wispr turns speech into text on your own computer. Hold a key, say something, let go, and the words are pasted into whatever app you're using.

Speech is transcribed with [Whisper](https://github.com/ggml-org/whisper.cpp), and an optional local language model tidies up what you said. It runs on macOS, Windows and Linux.

## What you get

- **Private by design.** No account, no cloud, no telemetry. Your audio and text stay on your computer.
- **Works in any app.** Hold to talk, or double-tap to keep listening hands-free.
- **Clean text.** Fillers and stutters are removed and spoken punctuation becomes symbols. With a language model, grammar and self-corrections are fixed too.
- **A style for each app.** Write casually in chat and formally in email. Choose the language each [app group](./docs/user/text-and-style.md#app-groups-and-styles) is written in.
- **Command Mode.** Select text and say "make this shorter" or "translate this into Spanish".
- **Made for developers too.** Say file names, flags, symbols and skill names, and get them [spelled as code](./docs/user/text-and-style.md#dictating-to-developer-tools).
- **Your words.** A dictionary for names and jargon, snippets for text you type often, and your own instructions for the model.
- **File transcription.** Turn a voice memo, a meeting or a video's audio into text.

## Install

Download the file for your computer from the [latest release](https://github.com/Time2Code0/tiny-wispr/releases/latest):

| System                                | File                  |
| ------------------------------------- | --------------------- |
| macOS 13 or later, Apple Silicon      | `.dmg`                |
| Windows 10 or 11, x64                 | `.exe`                |
| Linux x64, X11 session (not Wayland)  | `.AppImage` or `.deb` |

macOS is tested the most. Windows and Linux builds get less testing.

The app isn't notarized by Apple or code-signed for Windows, so your system warns you the first time:

- **macOS:** open **System Settings → Privacy & Security** and click **Open Anyway**.
- **Windows:** click **More info**, then **Run anyway**. [Smart App Control](./docs/user/getting-started.md#install) blocks the app while it's on.

> [!NOTE]
> Command Mode, app groups, developer dictation and your own instructions are newer than release 0.1.0. They arrive with the next release, or you can [build from source](#build-from-source).

### First run

The setup asks for the permissions it needs, tests your microphone and downloads a voice model (about 75 MB to 3 GB). It recommends one for your computer. The language model is optional.

[Getting started](./docs/user/getting-started.md) has every step.

## Dictate

| Action                | macOS     | Windows and Linux |
| --------------------- | --------- | ----------------- |
| Push to talk          | `fn`      | `Ctrl+Win`        |
| Hands-free            | `fn Space`| `Ctrl+Win+Space`  |
| Command Mode          | `fn ⌃`    | `Ctrl+Win+Alt`    |
| Paste last transcript | `⌃⌘V`     | `Alt+Shift+Z`     |
| Cancel                | `Esc`     | `Esc`             |

On a Mac keyboard without `fn`, push to talk is `⌃⌥`. You can change every shortcut in Settings. See [Dictating](./docs/user/dictating.md).

## What goes over the network?

Two things, and nothing else:

- **Model downloads** that you start.
- **Update checks**, when you click **Check for updates**, or once a day if you turn that on.

Settings → Privacy → **Network activity** lists every request the app has made. [Privacy](./docs/user/privacy.md) says what is stored and where.

## Documentation

- [Getting started](./docs/user/getting-started.md)
- [Dictating](./docs/user/dictating.md)
- [Text, styles, dictionary and snippets](./docs/user/text-and-style.md)
- [Models](./docs/user/models.md)
- [Transcribing audio files](./docs/user/transcribe-files.md)
- [Troubleshooting](./docs/user/troubleshooting.md)

[All docs](./docs/README.md) has the full list.

## Build from source

You need [Rust](https://rustup.rs), [pnpm](https://pnpm.io) with Node.js 24, and CMake (`brew install cmake` on macOS).

```sh
pnpm install
pnpm tauri dev    # run the app
pnpm dev          # UI only, in a browser with a mock backend
pnpm verify       # lint, type-check, test and build
```

The [development runbook](./docs/operations/development.md) covers permissions and debug builds, and the [architecture overview](./docs/internals/architecture.md) explains how it works.

## License

The source code is licensed under the [MIT License](./LICENSE.md). Bundled fonts and third-party libraries keep their own licenses.
