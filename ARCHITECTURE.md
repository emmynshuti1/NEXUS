# Architecture

NEXUS is a Tauri 2 application: a Rust core that owns data, system access, credentials, AI traffic and tool execution, and a
React/TypeScript interface rendered by the WebView2 runtime that ships with Windows 11.

## Why this stack

| Option | Fit for the design | Windows integration | Idle cost / size | Verdict |
|---|---|---|---|---|
| **Tauri 2 + Rust + React + WebGL** | Exact control of glow, SVG frames and shaders | Direct Win32 through `windows` | Small binary, shared runtime | **Chosen** |
| Electron | Same rendering | Needs native addons for PDH, DXGI, Credential Manager | Ships its own Chromium, ~100 MB+ | Rejected: size and memory for no visual gain |
| WPF / WinUI 3 / Avalonia | Glow, clipped frames and a particle globe need custom shaders | Excellent | Good | Rejected: slower to reach the reference fidelity |
| Qt / QML | Strong | Good | Large runtime, licensing overhead | Rejected |

## Layout

```
src/                 interface (React)
  lib/               typed IPC client, formatting, translations, frame generator, layout (fit.ts), cards, commands, voice
  store/             application state
  components/        design system: frames, gauges, charts, globe, dialogs
  screens/           Dashboard, Assistant, System, Activity, Settings, Workspace, quick popup
src-tauri/src/       core (Rust)
  db.rs              SQLite, migrations, backup, integrity
  settings.rs        validated settings
  monitor.rs         sampling thread (sysinfo + PDH), alerts
  hardware.rs        static hardware inventory (SMBIOS, DXGI, storage)
  providers/         one module per AI provider behind a common trait
  chat.rs            conversation engine: context window, streaming, tool loop
  switch.rs          which model answers when the chosen one cannot
  tools.rs           tool registry, validation, permissions, approval, choice of tools for local models
  actions.rs         the wider set of desktop actions
  extra.rs           text, numbers, dates, window layout, files, lookups and NEXUS itself as actions
  more.rs            other programs, Office files, PDF, pictures, recordings, messages as actions
  control.rs         reading and operating other programs (UI Automation, mouse, keyboard, text recognition)
  overlay.rs         marks drawn on the screen
  shell.rs           sound of single programs, taskbar, Explorer, more window layout
  texts.rs           the pure functions behind text, number and date actions
  desktop.rs         sound, brightness, clipboard, windows, power, screen capture (Win32)
  documents.rs       which file is read how
  formats.rs         readers for Office, e-books, emails, archives and older formats
  pdf_text.rs        text of PDF files
  pictures.rs        decoding, changing and reading pictures and scanned pages (Windows)
  media.rs           sound of audio and video files (Windows)
  office.rs          writers for Word, Excel, PowerPoint and PDF
  web.rs             reading an approved page, weather, and small public lookups
  daily.rs           briefing and computer health
  calc.rs            exact arithmetic
  local.rs           runtime discovery, model recommendations, installs
  knowledge.rs       local document index (SQLite FTS5)
  voice.rs           offline speech recognition
  speech.rs          online recognition and speech through the connected providers
  hotkeys.rs         global shortcuts and the small listener that works while NEXUS is closed
  updates.rs         release check, verified download, unattended installation
  automation.rs      reminders and workflows
  credentials.rs     Windows Credential Manager
tests/visual/        reference fixtures and comparison tooling (never shipped)
```

## Themes

Colours are written as the hex values of the original design. The build (`scripts/theme-plugin.mjs`) turns each into an OKLCH formula of a few variables, and `tint()` does the same for SVG. Changing the variables gives every theme and accent with equal contrast. The original look returns the original values exactly.

## Layout

Breakpoints are classes on the root element, set by `src/lib/fit.ts`, not media queries. They divide the window by how much larger than designed the text and icons are, so larger text gets the layout of a smaller window. `tall` and `wide` mark room to spare, for example after zooming out. Rows and columns of the screens are computed from the visible cards in `src/lib/cards.ts`, and contents grow with their card through container units. At 1678 x 937 with normal text all of this returns the original design.

## Actions

Every action is one line in a registry with its schema, risk and search words. A local model hears of at most 16 that fit the question. An online model hears of at most 44, plus `find_actions` and `use_action`, with which it reaches the rest. Both go through the same checks and permissions.

## Switching models

`answer()` in `chat.rs` asks the chosen model. If it fails for a reason another model may not have, `switch::Walk` names the next one: up to three of the same service, one of each other service in turn, five in all, then up to three installed ones. A model is never replaced by one of a dearer class, guessed from its name. A refusal is an answer and ends the search. Models that failed rest for 90 seconds or ten minutes, so the next message goes straight to the one that works. Actions already carried out are told to the next model and are not repeated.

## Working in other programs

`read_window` lists the controls of a window through UI Automation, `read_screen` recognises words in a picture. Steps use the real pointer and keyboard, so the user sees what happens. Three guards are in the core, below the model: a hook that pauses as soon as the user moves the mouse or types and stops everything after Esc twice, a list of programs that are never operated, and `needs_yes`, which asks again before a button that sends, pays, deletes or publishes, whatever was allowed before. The permission for a conversation lasts until NEXUS closes.

## Voice and text

`segment()` in `src/lib/voice.ts` cuts a growing reply where a sentence, line or code block ends. The first part is one sentence, so the voice starts early, and the next part is requested while one plays. The bubble shows the text only up to the position of the voice.

## Global shortcuts

Windows sends a global shortcut only to a running program. `NEXUS.exe --shortcuts` is the same file without Tauri or WebView2: one hidden window and a message loop. It passes the key press to a running NEXUS, or starts it. The installer ends it with `--stop` before replacing the file.

## Principles

- **The interface has no authority.** It cannot read files, run programs or see API keys. Every action is a named command validated in Rust.
- **Model output is untrusted.** A model can only request tools from a fixed registry. Arguments are validated and consequential actions need a click from the user.
- **Local by default.** Cloud providers are inert until the user adds one, and `Local-only mode` blocks them in the core, not the interface.
- **No invented readings.** Every measurement is optional in the type system. A missing sensor is shown as unavailable.
- **Fixtures stay outside the product.** Visual tests replace the IPC layer from outside; there is no demo mode in shipped code.

## Identity

| | |
|---|---|
| Visible name | NEXUS |
| Identifier | `com.emmynshuti.nexus.commandcenter` |
| Install directory | `%LOCALAPPDATA%\Programs\NEXUS Command Center` |
| Data directory | `%LOCALAPPDATA%\com.emmynshuti.nexus.commandcenter` |
| Credential prefix | `NEXUS-CommandCenter/` |

These are deliberately distinct so another application called NEXUS can be installed beside this one.
