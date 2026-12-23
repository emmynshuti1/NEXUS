<div align="center">

<img src="docs/images/banner.png" alt="NEXUS, Digital Command Center" width="100%">

**Your own AI command center for Windows.** Local models, online models, live system telemetry, voice and desktop actions in one application, with your data on your computer.

### [⬇ Download for Windows](https://github.com/emmynshuti1/NEXUS/releases/latest)

[![Latest release](https://img.shields.io/github/v/release/emmynshuti1/NEXUS?color=0a84ff&label=release)](https://github.com/emmynshuti1/NEXUS/releases/latest)
[![CI](https://github.com/emmynshuti1/NEXUS/actions/workflows/ci.yml/badge.svg)](https://github.com/emmynshuti1/NEXUS/actions/workflows/ci.yml)
![Windows 10 and 11](https://img.shields.io/badge/Windows-10%20%7C%2011-0a84ff)

</div>

![Dashboard](docs/images/dashboard.png)

| Assistant | System |
|---|---|
| ![Assistant](docs/images/assistant.png) | ![System](docs/images/system.png) |
| **Activity** | **Local models** |
| ![Activity](docs/images/activity.png) | ![Local models](docs/images/local-models.png) |

<sub>Screenshots of the application with demonstration data.</sub>

## What it does

**Talks to the model you choose.** Replies stream in with Markdown, tables and highlighted code. Edit and resend, regenerate, branch a conversation, compare two models, attach PDF, Word, text, code and images.

**Runs AI on your own computer.** NEXUS finds models you already have in Ollama, LM Studio, llama.cpp or vLLM. If you have none, it looks at your memory and graphics card, recommends models that fit, installs the one you pick, and asks it a test question before you start.

**Acts, with permission.** Models can request 17 actions: read system status, open an application, find and read files in folders you allowed, create notes, tasks and reminders, write a document, run your workflows. They get no shell. Anything outside NEXUS asks you first.

**Watches your system.** Processor, memory, storage, battery, graphics load, network and temperature where the computer offers it, with history, alerts and process and disk views. A sensor that does not exist is shown as unavailable, never guessed.

**Listens and speaks offline.** Whisper turns speech into text on your computer. Windows voices read replies aloud.

**Keeps you organised.** Mission timeline, calendar, reminders with Windows notifications, notes, saved prompts, workflows, and search inside your documents.

**Stays out of the way.** Quick assistant with <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>Space</kbd> from any application, system tray, command palette. English and French.

## Install

1. Download `NEXUS-Setup-x64-….msi` from the [latest release](https://github.com/emmynshuti1/NEXUS/releases/latest) and run it. No administrator rights are needed.
2. Start NEXUS and choose a local model or an online provider.

The release is not code-signed, so Windows SmartScreen may warn you. Compare the file with `SHA256SUMS.txt`, then choose *More info*, *Run anyway*.

Prefer not to install? `NEXUS-Portable-x64-….zip` keeps everything in its own folder.

**Requirements:** 64-bit Windows 10 (21H2 or later) or Windows 11. The WebView2 Runtime is part of Windows 11, and the installer adds it where it is missing. NEXUS itself needs little. Local models need memory: 8 GB for small ones, 16 GB for comfortable use of 3 to 4 billion parameter models.

## AI providers

| Provider | Runs | Key | Models |
|---|---|---|---|
| Ollama | this computer | none | installed in the application |
| LM Studio | this computer | optional | read from LM Studio |
| llama.cpp, vLLM, other OpenAI-compatible servers | this computer, your network or online | optional | read from the server |
| OpenAI | online | yours | read from your account |
| Anthropic Claude | online | yours | read from your account |
| Google Gemini | online | yours | read from your account |

Model lists always come from the provider, so new models appear without an update. Add providers in *Settings, AI Providers*. Keys go into Windows Credential Manager. More in [Configuration](docs/CONFIGURATION.md).

### Local models

*Settings, Local Models* shows what your computer can run, with download size, memory, licence, abilities and an estimated speed. Downloads show progress and time left, can be cancelled, and continue where they stopped. Once a model is installed, NEXUS works without an internet connection.

## Privacy

No account, no telemetry. Conversations, notes and history stay in a database on your computer. An online provider receives data only in conversations that use it. *Local-only mode* blocks every online AI service in the core of the application. Details in [Privacy](PRIVACY.md) and [Security](SECURITY.md).

## Keyboard

| Keys | Action |
|---|---|
| <kbd>Ctrl</kbd>+<kbd>K</kbd> | Search everything, run commands |
| <kbd>Ctrl</kbd>+<kbd>N</kbd> | New conversation |
| <kbd>Ctrl</kbd>+<kbd>L</kbd> | Clear the chat |
| <kbd>Ctrl</kbd>+<kbd>1</kbd> to <kbd>4</kbd> | Dashboard, Assistant, System, Activity |
| <kbd>Ctrl</kbd>+<kbd>,</kbd> | Settings |
| <kbd>Ctrl</kbd>+<kbd>M</kbd> | Speak |
| <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>Space</kbd> | Quick assistant, from any application |

All of them can be changed. Typing `/help` lists commands that work without a model.

## Accessibility

Full keyboard operation, screen reader names and live regions, visible focus, text and interface scaling, high contrast, adjustable glow and reduced motion. Automated checks against WCAG 2.2 AA rules run on every change.

## Build from source

Node.js 22 or later, Rust with the MSVC toolchain, and Visual Studio Build Tools (Desktop development with C++).

```powershell
git clone https://github.com/emmynshuti1/NEXUS.git
cd NEXUS
npm ci
npx tauri dev
```

`npm run package` builds the installer, the executable and the portable archive. NEXUS is a Rust core with a React interface in Tauri. [Architecture](ARCHITECTURE.md) explains the design, [Contributing](CONTRIBUTING.md) the checks, and the [test report](TEST_REPORT.md) what has and has not been verified.

## Help

[Troubleshooting](docs/TROUBLESHOOTING.md) · [Report a problem](https://github.com/emmynshuti1/NEXUS/issues/new/choose) · [Changelog](CHANGELOG.md)

## Roadmap

- Code-signed releases
- Hands-free back-and-forth conversation
- Calendar import (ICS)
- Optional plugins for additional actions
- More interface languages

## Licence

No open-source licence has been granted for this repository yet, so the usual copyright rules apply: you may use the published releases, but reuse of the source needs the owner's permission. Third-party components keep their own licences, listed in [Third-party notices](THIRD_PARTY_NOTICES.md).

## Acknowledgements

[Tauri](https://tauri.app), [React](https://react.dev), [SQLite](https://sqlite.org), [Ollama](https://ollama.com), [whisper.cpp](https://github.com/ggml-org/whisper.cpp), [DINish](https://github.com/playbeing/dinish), [Iosevka](https://typeof.net/Iosevka/), [JetBrains Mono](https://www.jetbrains.com/lp/mono/), [Natural Earth](https://www.naturalearthdata.com), and every project in the notices.
