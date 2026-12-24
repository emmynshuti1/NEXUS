# Test report, NEXUS 1.2

Written for 1.2.0. Parts that did not change were checked with 1.1.0 and are marked so.

This report says what was checked, how, and what was not. "Live" means the real application against the real service or device. "Mock" means a local stand-in server that speaks the provider's protocol.

Test computer: Windows 11 laptop, Intel Core i7-1065G7 (4 cores), integrated graphics. Clean machine: GitHub `windows-latest`.

## Summary

| Area | Result |
|---|---|
| Automated tests | 121 core tests, 39 unit tests, 590 interface checks: all pass |
| Actions of the assistant | 196 of 218 run live in the real program on a clean machine, 146 of them on the laptop as well. Power actions were not run |
| Build | Installer, executable and portable archive built and started |
| Installation, upgrade, removal, keys pressed while NEXUS is closed | Checked on a clean machine with every release build |
| Local AI (Ollama) | Verified live with 1.1.0 |
| Online voice | Whole path verified in the real application with a stand-in provider and real sound. **No valid key was used** |
| OpenAI, Claude, Gemini chat | Protocol verified with mocks. The owner uses Gemini with a real key |

## New in this version

| Check | How | Result |
|---|---|---|
| The voice begins, the text follows | Live application, stand-in model that writes slowly and a voice that needs 1.2 s per part | First words after 1.9 s together with the sound, then written in 22 steps until the voice ended |
| A stopped, failed or finished reply never hides text | Automated | Pass |
| Actions: files, notes, tasks, reminders, conversations, texts, numbers, dates, NEXUS itself | Live, `scripts/test-actions.mjs`, data of its own | Clean machine: 196 actions, 210 checks. Laptop, without what would disturb its user: 146 actions, 158 checks. All pass |
| A refused action is not carried out, also when it is asked for in a roundabout way | Live | Pass |
| Lookups: currency, holidays, dictionary, Wikipedia, sun, air, feeds, website check | Live, the real services | Pass. A private address is refused |
| Archives that try to write outside their folder | Core test | Refused |
| Layout at 50 to 300% zoom, text from 80 to 200%, icons from 80 to 160%, two easier typefaces, French, and 12 combinations of hidden and folded cards | Automated, five screens each | 370 layouts: nothing overlaps, spills out or is cut off |
| The original size is unchanged | Positions against the design | 46 of 48 within 2.2 px, as in 1.1 |
| Every shortcut inside NEXUS | Automated, real key presses, 94 of them also in the real program | 101 of 101 run their command |
| Shortcuts everywhere in Windows | Clean machine, NEXUS closed | Alt+N, Ctrl+Alt+Space, Ctrl+Alt+S and Ctrl+Alt+K pressed for real |
| Header and assistant show the same state | Unit test over every combination | Pass |

**Not run**: shutting down, restarting, sleeping, hibernating, locking, turning the screen off and emptying the Recycle Bin. They were read through but not triggered.

## Automated tests

| Suite | Command | Result |
|---|---|---|
| Core | `cargo test --lib` | 121 passed, 2 left out: one touches the real desktop, one asks real services (run by hand, passed) |
| Static checks | `cargo clippy -- -D warnings`, `eslint`, `tsc` | clean |
| Interface units | `npm test` | 39 passed |
| Interface: 162 interactions, accessibility rules on 58 views, 370 layouts | `npm run test:ui` | 590 passed |
| French coverage | `npm run strings` | 1825 strings, 0 untranslated |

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

On the clean CI machine (`scripts/test-installer.ps1`), every check passes against the exact released installer: version 1.0.0 installed first, upgrade, kept data and start entries, the shortcut helper, real key presses of Alt+N and Ctrl+Alt+Space while NEXUS was closed, restart after an update, removal without leftovers, reinstallation, and another application called NEXUS left untouched.

Self-update (`scripts/test-update.ps1`), also on a clean machine: a build numbered 1.0.9 found the public release, downloaded and verified it within 10 seconds without being asked, left the running program alone, installed the new version when NEXUS closed, started again, and removed the used installer.

The published 1.1.1 also updated itself to the published 1.2.0 on a clean machine: downloaded and verified within 15 seconds, installed on closing, started again.

On the laptop: 1.0.0 upgraded in place, data kept, both shortcuts active. Removal was tested only on the CI machine, because the laptop holds real user data.

## Performance

Measured with 1.1.0 on the laptop with the release build, all processes of NEXUS together.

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
