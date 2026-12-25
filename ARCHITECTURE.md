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
  ear.rs             what is speech: two small neural networks, phrases, invented words
  mic.rs             the one microphone and the one voice of the program
  here.rs            natural voices on this computer
  natural.rs         the natural voices of Microsoft Edge, spoken by an invisible Edge window
  helper.rs          dictating and marked text in other programs
  meeting.rs         notes of a meeting from microphone and computer sound
  preview.rs         what the preview shows of a file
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

`src/lib/layout.ts` holds what the user has moved: rows of cards, cards that lie freely as parts of the screen area, the sides of columns and the place of the sidebar. `drop()` is a pure function from one arrangement to the next, and `parse()` repairs whatever is stored, so no card can get lost. While nothing is stored, the screens take the path of the original design. `Board` in `src/components/Board.tsx` moves cards with pointer events, because the drag and drop of web pages belongs to files in this window. In narrow windows free cards return to their rows.

## Actions

Every action is one line in a registry with its schema, risk and search words. A local model hears of at most 16 that fit the question. An online model hears of at most 44, plus `find_actions` and `use_action`, with which it reaches the rest. Both go through the same checks and permissions.

## Switching models

`answer()` in `chat.rs` asks the chosen model. If it fails for a reason another model may not have, `switch::Walk` names the next one: up to three of the same service, one of each other service in turn, five in all, then up to three installed ones. A model is never replaced by one of a dearer class, guessed from its name. A refusal is an answer and ends the search. Models that failed rest for 90 seconds, ten minutes, or as long as the service says, so the next message goes straight to the one that works. Those that were only busy get another chance before a local model is asked. A connection that broke counts against a whole service only when Windows has no internet either. A silent model is given up after 9, 18 or 35 seconds by its class, or 40 seconds after the service has accepted the question. Actions already carried out are told to the next model and are not repeated.

## Working in other programs

`read_window` lists the controls of a window through UI Automation, `read_screen` recognises words in a picture. Steps use the real pointer and keyboard, so the user sees what happens. Three guards are in the core, below the model: a hook that pauses as soon as the user moves the mouse or types and stops everything after Esc twice, a list of programs that are never operated, and `needs_yes`, which asks again before a button that sends, pays, deletes or publishes, whatever was allowed before. The permission for a conversation lasts until NEXUS closes.

## One microphone, one voice

NEXUS has three windows, and each is a page of its own. `mic.rs` gives out the microphone (`mic_open`) and the turn to speak (`mouth_take`), both with numbers that only grow. Whoever asks later takes over. The page brings sound in pieces of a tenth of a second (`mic_feed`), and the answer says whether its microphone is still wanted, so a forgotten one closes itself. Nothing is heard while NEXUS speaks. `hide_window` takes the microphone of that window back, whatever its page believes.

`ear.rs` runs every 16 ms through two networks, *earshot* and the voice detector of *RNNoise* (`nnnoiseless`), and multiplies their answers. A phrase counts when both were sure for the length of a syllable. `invented()` leaves out what services write for silence.

A page listens to core events only under the name of its window (`on()` in `src/lib/ipc.ts`). A listener without a name also receives what `emit_to` sends to other windows. `scripts/test-window.mjs` checks with two real windows and a recorded voice that only one of them listens and speaks.

## Voice and text

`speech_order` names who may read a text: the chosen service, the natural voices, the other connected services, voices downloaded for this computer, and Windows at last. `run()` in `src/lib/voice.ts` goes down this list and stays with the voice that works. `detectLanguage()` decides the language from the part, the whole reply and the question, and a voice of Windows is used only for its own language.

The natural voices belong to Edge and are offered to web pages there through the ordinary Web Speech interface. `natural.rs` starts Edge without a window, with an empty page and a profile of its own, and talks with that page over two anonymous pipes. Edge reports every word, so the text can be written along exactly. It ends after four minutes without use, and by itself when the pipes close.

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

## The small window

One window serves for talking, dictating and marked text. It is shown without taking the keyboard, with a direct call to Windows, and must be hidden the same way. `capabilities/main.json` has to name every window, because a window that is missing there can neither be moved nor hear an event. A core test compares the list with the code, and `scripts/test-window.mjs` moves, resizes, shrinks and closes the window with the real mouse.

## Files in the preview

`preview.rs` answers for files the user has attached, either waiting in the message field or stored with a message. Pages are drawn by Windows when they come into view. Words in pages and pictures come from the text recognition of Windows and lie invisibly over the picture, which makes scans searchable and markable. If the file is gone, the text that was read from it is shown.
