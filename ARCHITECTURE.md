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
  lib/               typed IPC client, formatting, translations, frame generator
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
  tools.rs           tool registry, validation, permissions, approval, choice of tools for local models
  actions.rs         the wider set of desktop actions
  desktop.rs         sound, brightness, clipboard, windows, power, screen capture (Win32)
  web.rs             reading an approved page, weather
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
