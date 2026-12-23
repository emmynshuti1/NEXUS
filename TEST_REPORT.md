# Test report, NEXUS 1.0.0

This report says what was checked, how, and what was not. "Live" means the real application against the real service or device. "Mock" means a local stand-in server that speaks the provider's protocol.

Test computer: Windows 11 laptop, Intel Core i7-1065G7 (4 cores), integrated graphics. Clean machine: GitHub `windows-latest`.

## Summary

| Area | Result |
|---|---|
| Automated tests | 74 core tests, 15 unit tests, 130 interface checks: all pass, locally and in CI |
| Build | Installer, executable and portable archive built and started |
| Installation | Passed on the laptop and, for the full life cycle, on a clean CI machine |
| Local AI (Ollama) | Verified live |
| OpenAI, Claude, Gemini | Protocol verified with mocks. Live replies **not tested**: no keys were available |
| Speech to text | Engine verified live with a recorded sentence. Real microphone capture **not tested** |
| Visual match | Close, not pixel-perfect |

## Automated tests

| Suite | Command | Result |
|---|---|---|
| Core: database, settings, permissions, tools, automation, documents, downloads, hardware | `cargo test --lib` | 74 passed, including the provider protocol tests (mock) |
| Static checks | `cargo clippy -- -D warnings`, `eslint`, `tsc` | clean |
| Interface units: Markdown safety, formatting, shortcuts, language | `npm test` | 15 passed |
| Interface: interactions, accessibility rules (axe, WCAG 2.2 AA) on 15 views, layout at 14 window sizes | `npm run test:ui` | 130 passed |
| French coverage | `npm run strings` | 824 strings, 0 untranslated |
| Positions against the design | `node tests/visual/geometry.mjs` | 48 elements, largest difference 2.2 px (local only) |

The interface suites use fixed demonstration data. They prove the interface, not the services behind it.

## Artificial intelligence

| Check | How | Result |
|---|---|---|
| Finding installed models | Live, Ollama | 10 models found, a cloud-hosted one marked as online |
| Streaming, reasoning display, stop | Live, Ollama | Pass, stop took 0.65 s |
| Desktop action requested by a model | Live, Ollama | Pass. A denied request was not carried out |
| Missing model, stopped server | Live, Ollama | Clear error, retry offered |
| OpenAI, Claude, Gemini, compatible servers: streaming, tools, usage, errors | Mock | Pass |
| OpenAI, Claude, Gemini with an invalid key | Live | Real services reached, reported as a key problem, key shown nowhere and not written to files |
| Local-only mode | Live | Online providers blocked in the core |
| OpenAI, Claude, Gemini with a valid key | | **Not tested** |
| LM Studio, llama.cpp, vLLM | Mock of their protocol | Not tested with the real programs |
| Speech recognition | Live, recorded sentence | Installed in 47 s, transcribed word for word in about 25 s on a busy computer |
| Speech output | Live | Windows voices listed (3 English, 3 French). Sound quality was not judged |
| Microphone | | **Not tested** |

### To complete the live provider checks

For each provider: add a key in *Settings, AI Providers*, press *Test connection*, send a question, stop a long answer, ask "How full is my disk?" and approve the action, then attach an image.

## Desktop functions

Checked live in the release build: hardware readings, processes and volumes, 207 installed applications listed, reminder with notification, workflow, commands, tasks, quick assistant window, update check against GitHub, language, contrast and settings kept after a restart, clean exit without leftover processes, and rejection of invalid commands (unknown setting, `file://` link, unencrypted online address, file outside the allowed folders).

Not available on the test computer: a temperature sensor. NEXUS shows it as unavailable.

## Installation

On the laptop: installed without administrator rights, upgraded in place with this release, started from the Start menu, four screens and ten settings pages opened without errors, saved data kept. Another application that is also called NEXUS stayed unchanged.

On the clean CI machine (`scripts/test-installer.ps1`): 19 of 19 checks passed against the exact released installer. They cover silent installation, start, upgrade in place, kept data, a removed desktop shortcut that stays removed, removal, reinstallation, and another application called NEXUS left untouched. This test found one defect, fixed before release: an upgrade switched off *Start with Windows*, and removal left its entry behind.

Removal was tested only on the CI machine, because the laptop holds real user data.

## Performance

Measured on the laptop with the release build, all processes of NEXUS together.

| | |
|---|---|
| Dashboard, animated globe | 4 to 5% of the processor once settled |
| Assistant, idle | 1.3% |
| Minimised | 0.33% |
| Private memory, WebView included | 411 MB at the start, 421 to 430 MB from the eighth minute on |
| Core process alone | 16 MB |
| First start | 4 to 6 s |
| Later starts | about 2 s |
| `granite4.2:3b` in Ollama | about 1.5 tokens per second. This laptop is slow for local models |

Assistant, minimised and start figures come from the build before the last interface corrections. The memory run lasted 17 minutes on the dashboard. Behaviour over days was not tested.

## Visual comparison

Whole-screen SSIM: Dashboard 0.72, Assistant 0.76, System 0.74, Activity 0.72. Mean colour error is at most 8 of 255 levels in any region. The method, captures and remaining differences are in [visual verification](docs/visual-verification/README.md).

## Security

- API keys are in Windows Credential Manager only. A search of the data folder for test keys found none
- Models have no shell, and actions outside NEXUS need approval
- The published files were checked for the account name and folders of the build computer. `npm run package` refuses to finish if one is found
- The files are **not code-signed**. Compare them with `SHA256SUMS.txt`

## Not tested

Windows 10, ARM64, several monitors with different scaling, a real screen reader, very long sessions, and the items marked above.
