# Project status

Working notes for whoever continues this project. Results of testing are in [TEST_REPORT.md](TEST_REPORT.md).

## Phase

1.4.0 release.

## Requirements checklist

| Requirement | Status |
|---|---|
| Dashboard, Assistant, System, Activity and Settings | Implemented and verified |
| Match with the four designs | Implemented and verified as a close match, not pixel-perfect |
| Local AI with Ollama: discovery, chat, tools, recommendations | Implemented and verified |
| LM Studio, llama.cpp, vLLM | Implemented, awaiting live verification |
| Gemini chat | Implemented. The owner confirmed it with a real key |
| Gemini voice with a free key | Works until the 10 texts a day are used up, confirmed with the owner's key. Then the natural voices speak |
| Natural online voices | Implemented and verified live |
| Dictating, help with marked text | Implemented and verified on a clean machine with real keys and a stand-in for the microphone |
| Meeting notes | Implemented. Cutting, speakers and summary verified, a real meeting awaits the owner |
| One microphone and one voice in the whole program, detection of speech | Implemented and verified live with a recorded voice, a real microphone awaits the owner |
| Natural voices on this computer, with Kinyarwanda | Implemented and verified live. How they sound awaits the owner |
| Movable cards and sidebars, sizes at every edge | Implemented and verified |
| Preview of files | Implemented and verified with real files |
| OpenAI, Claude | Implemented, awaiting live verification with valid keys |
| Conversations, attachments, Markdown, branching, comparison | Implemented and verified |
| Desktop actions with permissions | Implemented and verified |
| Hardware monitoring | Implemented and verified. Temperature awaits a computer with a readable sensor |
| Offline speech to text | Implemented. Engine verified, microphone awaiting live verification |
| Online speech to text and speech output | Implemented and verified with a mock provider and recorded sound, awaiting live verification with a valid key |
| Spoken conversation | Implemented and verified the same way |
| Global shortcuts while NEXUS is closed | Implemented and verified |
| Updates that install themselves | Implemented and verified |
| Themes, profile picture, guide, tour, opening screen | Implemented and verified |
| 308 desktop actions | Implemented and run in the real program. Power actions and emptying the Recycle Bin were not triggered |
| Cards that can be hidden, folded and shown when there is room | Implemented and verified |
| Layout at every zoom, text and icon size | Implemented and verified |
| Voice first, text along with it | Implemented and verified with a stand-in voice, awaiting the owner's key |
| Another model steps in | Implemented and verified with a stand-in service and a real local model |
| Working in other programs | Implemented and verified on a clean machine. Awaits use with many real programs |
| Small window for speaking over any program | Implemented and verified, a real microphone awaits the owner |
| Licence | MIT, chosen by the owner |
| Tasks, reminders, calendar, notes, prompts, workflows | Implemented and verified |
| Document search and memory | Implemented and verified |
| Quick assistant, tray, notifications, command palette, shortcuts | Implemented and verified |
| English and French | Implemented and verified |
| Accessibility | Automated checks pass. A real screen reader awaits verification |
| Installer, executable, portable edition | Implemented and verified on Windows 11 |
| Code signing | Blocked: no certificate |
| Windows 10 | Implemented, awaiting live verification |
| ARM64, plugins, deep links | Not implemented |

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

| Shortcut helper is the same program without a web view | Windows delivers global shortcuts only to a running process. This one needs about 2 MB |
| Accents and light theme are formulas of the original colours | One source of colours, equal contrast in every theme |
| Listening stays offline with local models, reading aloud does not | The owner wants a good voice whenever there is internet. It is stated in the news, in the settings and in the privacy page, and one choice turns it off |
| Natural voices through an invisible Edge window and its ordinary speech interface | The browser part inside NEXUS does not offer them. No key, no limit, and no imitation of another program |
| The small window is hidden with the same Windows call that shows it | The window library does not notice windows shown without focus and would do nothing |
| The unofficial route to the voices of Edge (edge-tts) is not used | It imitates the browser and can be blocked at any time. NEXUS reaches the same voices through Edge itself |
| Two small detectors of speech in the program instead of one large model | Each of them alone let far more noise through. Together 26 false alarms in 480, without an extra download |
| Voices from Piper and MMS through one downloaded engine | One program for both families. Faster-Whisper was not added, because whisper.cpp runs the same models without Python |
| OpenAI speech uses the speech endpoint while its models exist, then audio chat | OpenAI ends those models on 6 January 2027 |
| Local models hear of at most 16 actions, online ones of 44 and a search | 308 descriptions would fill the context, cost money with every message, and exceed the limit of some services |
| A local model is never replaced by an online one | People choose it to keep a conversation on their computer |
| Buttons and fields are found by name through UI Automation, pictures only as a second way | Works with every model, also without image input, and is exact. A live video of the screen, as some assistants use, would need a special model and send much more |
| NEXUS marks its own key presses | Everything else, also from a remote desktop, counts as the user and stops it |
| Breakpoints follow text and icon size, not only the window | Media queries cannot know that text is 1.5 times larger |
| An overloaded online provider is "busy" for three minutes, never "offline" | One failed request says nothing about its state later |

## Problems found and fixed during development

- Context menus were hidden behind the main area, and dialogs focused the close button instead of the safe choice
- "Notepad" could open Notepad++, because punctuation was ignored when matching names
- The first system check blamed the load of starting NEXUS itself
- The first Ollama start after a reboot can take longer than 25 seconds
- The quick window opened a second browser profile
- Speed estimates for local models were three to four times too high on a laptop

## Not done

- Code signing: no certificate is available
- Live tests of OpenAI and Claude, and of Gemini speech: no keys were available. Their adapters are tested against a mock server
- Snap layout flyout when hovering over the maximise button: Windows offers it only for native title bars. Dragging to edges and Win+arrow keys work
- ARM64 build, plugins, deep links

## Next steps

1. Sign releases when a certificate exists, then update the README and SECURITY.md
2. Run the live provider checks listed in TEST_REPORT.md
