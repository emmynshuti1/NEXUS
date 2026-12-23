# Project status

Working notes for whoever continues this project. Results of testing are in [TEST_REPORT.md](TEST_REPORT.md).

## Phase

1.0.0 release.

## Decisions

| Decision | Reason |
|---|---|
| Tauri 2, Rust, React | See [ARCHITECTURE.md](ARCHITECTURE.md) |
| Fixtures replace the IPC layer from outside | No demo mode can ship by accident |
| Browser zoom instead of CSS scaling | Crisp text, and layout still sees real sizes |
| Official Anthropic SDK, own adapters for the rest | No official Rust SDKs exist for the others |
| OpenAI through the Responses API with `store: false` | Conversations are not kept at the provider |
| whisper.cpp as an optional download pinned by hash | Keeps the installer small and speech offline |
| Per-user MSI with its own identity | No administrator rights, no conflict with other applications called NEXUS |
| Paths are stripped from binaries | Compilers embed the name of the Windows account otherwise. `scripts/package.mjs` refuses to package if one remains |

## Problems found and fixed during development

- Context menus were hidden behind the main area, and dialogs focused the close button instead of the safe choice
- "Notepad" could open Notepad++, because punctuation was ignored when matching names
- The first system check blamed the load of starting NEXUS itself
- The first Ollama start after a reboot can take longer than 25 seconds
- The quick window opened a second browser profile
- Speed estimates for local models were three to four times too high on a laptop

## Not done

- Code signing: no certificate is available
- Live tests of OpenAI, Claude and Gemini: no keys were available. Their adapters are tested against a mock server
- Snap layout flyout when hovering over the maximise button: Windows offers it only for native title bars. Dragging to edges and Win+arrow keys work
- ARM64 build, plugins, deep links

## Next steps

1. Sign releases when a certificate exists, then update the README and SECURITY.md
2. Run the live provider checks listed in TEST_REPORT.md
