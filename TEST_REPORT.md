# Test report, NEXUS 1.1

Written for 1.1.0. Version 1.1.1 changes only how provider limits are reported, with its own tests.

This report says what was checked, how, and what was not. "Live" means the real application against the real service or device. "Mock" means a local stand-in server that speaks the provider's protocol.

Test computer: Windows 11 laptop, Intel Core i7-1065G7 (4 cores), integrated graphics. Clean machine: GitHub `windows-latest`.

## Summary

| Area | Result |
|---|---|
| Automated tests | 107 core tests, 26 unit tests, 245 interface checks: all pass |
| Build | Installer, executable and portable archive built and started |
| Installation, upgrade from 1.0.0, removal | 31 of 31 checks passed on a clean machine. Upgraded on the laptop |
| Self-update | Passed on a clean machine against the public release |
| Local AI (Ollama) | Verified live, including one of the new actions |
| Online voice | Whole path verified in the real application with recorded sound and a mock provider. Gemini and OpenAI: requests follow their documentation, both Gemini addresses answered live, but **no valid key was used** |
| OpenAI, Claude, Gemini chat | Protocol verified with mocks. The owner reports that Gemini works with a real key |

## New in this version

| Check | How | Result |
|---|---|---|
| Gemini, OpenAI and compatible speech: requests, fallback to another model, rejected key, local-only mode | Mock | Pass |
| Gemini speech and recognition addresses | Live, invalid key | Both exist and report the key as invalid |
| Spoken conversation | Live application, recorded sentence as microphone, mock provider | Recorded at 16 kHz, sent, answered, spoken for 4.7 s, listening again |
| Automatic choice keeps conversations with a local model on the computer | Core test | Pass |
| Alt+N and Ctrl+Alt+Space while NEXUS is closed | Live | The core of NEXUS runs after 0.8 s. The helper uses 1.8 MB |
| Volume, brightness, clipboard, screen capture, list of windows, Recycle Bin | Live, values restored afterwards | Pass |
| Weather | Live | Pass, an unknown place is reported |
| Reading web pages: private networks, redirects, size | Core tests | Pass. Local addresses are refused before any request |
| Moving, copying and renaming files | Core tests | Stays inside authorised folders, never overwrites, keeps the file type |
| Calculator requested by a local model | Live, `lfm2.5-thinking:1.2b` | Correct call and answer, 103 s on this laptop |
| Name and picture | Live and automated | Change everywhere at once, unsuitable files are refused |
| Contrast of every theme and accent | axe, WCAG 2.2 AA | Pass for dark, midnight and light, and for six accents in dark and light |
| Zoom | Live | 100 to 120% and back, exact |

**Not run**: shutting down, restarting, sleeping, locking and emptying the Recycle Bin. They were read through but not triggered on a computer in use.

## Automated tests

| Suite | Command | Result |
|---|---|---|
| Core | `cargo test --lib` | 107 passed, 1 left out because it touches the real desktop (run by hand, passed) |
| Static checks | `cargo clippy -- -D warnings`, `eslint`, `tsc` | clean |
| Interface units | `npm test` | 26 passed |
| Interface: interactions, accessibility rules on 47 views, layout at 20 window sizes from 420 x 420 to 3840 x 2160 | `npm run test:ui` | 245 passed |
| French coverage | `npm run strings` | 1277 strings, 0 untranslated |
| Positions against the design | `node tests/visual/geometry.mjs` | 46 of 48 within 2.2 px, 2 changed on purpose (local only) |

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
| Microphone | | Capture verified with a recorded sentence in place of a microphone. A real microphone was **not tested** |

### To complete the live provider checks

For each provider: add a key in *Settings, AI Providers*, press *Test connection*, send a question, stop a long answer, ask "How full is my disk?" and approve the action, then attach an image.

## Desktop functions

Checked live in the release build: hardware readings, processes and volumes, 207 installed applications listed, reminder with notification, workflow, commands, tasks, quick assistant window, update check against GitHub, language, contrast and settings kept after a restart, clean exit without leftover processes, and rejection of invalid commands (unknown setting, `file://` link, unencrypted online address, file outside the allowed folders).

Not available on the test computer: a temperature sensor. NEXUS shows it as unavailable.

## Installation

On the clean CI machine (`scripts/test-installer.ps1`), 31 of 31 checks passed against the exact released installer: version 1.0.0 installed first, upgrade, kept data and start entries, the shortcut helper, real key presses of Alt+N and Ctrl+Alt+Space while NEXUS was closed, restart after an update, removal without leftovers, reinstallation, and another application called NEXUS left untouched.

Self-update (`scripts/test-update.ps1`), also on a clean machine: a build numbered 1.0.9 found the public release, downloaded and verified it within 10 seconds without being asked, left the running program alone, installed the new version when NEXUS closed, started again, and removed the used installer.

On the laptop: 1.0.0 upgraded in place, data kept, both shortcuts active. Removal was tested only on the CI machine, because the laptop holds real user data.

## Performance

Measured on the laptop with the release build, all processes of NEXUS together.

| | |
|---|---|
| Dashboard, animated globe | 5% of the processor |
| Private memory, WebView included | 353 MB on the dashboard |
| Core process alone | 14 MB |
| Shortcut helper while NEXUS is closed | 1.8 MB, no processor time |
| First start with a new profile | 6.5 s until the page answers |

Measured over 30 seconds. Figures for long runs, the idle Assistant and the minimised window were taken with 1.0.0: 1.3% and 0.33% of the processor, and memory that levelled off after eight minutes.

## Visual comparison

From version 1.0.0. Whole-screen SSIM: Dashboard 0.72, Assistant 0.76, System 0.74, Activity 0.72. Mean colour error is at most 8 of 255 levels in any region. The method, captures and remaining differences are in [visual verification](docs/visual-verification/README.md).

## Security

- API keys are in Windows Credential Manager only. A search of the data folder for test keys found none
- Models have no shell, and actions outside NEXUS need approval
- The published files were checked for the account name and folders of the build computer. `npm run package` refuses to finish if one is found
- The files are **not code-signed**. Compare them with `SHA256SUMS.txt`

## Not tested

Windows 10, ARM64, several monitors with different scaling, a real screen reader, very long sessions, online speech with a valid key, and the items marked above.
