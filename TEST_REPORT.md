# Test report, NEXUS 1.6

Written for 1.6.0. Parts that did not change were checked with earlier versions and are marked so.

This report says what was checked, how, and what was not. "Live" means the real application against the real service or device. "Mock" means a local stand-in server that speaks the provider's protocol.

Test computer: Windows 11 laptop, Intel Core i7-1065G7 (4 cores), integrated graphics. Clean machine: GitHub `windows-latest`.

## Summary

| Area | Result |
|---|---|
| Automated tests | 218 core tests, 83 unit tests, 1543 interface checks: all pass |
| First minutes of a new user | Verified live on a clean machine, from the first start to the first answer |
| Private models | The recommended one answers 94% of everyday questions correctly, before fewer than half |
| Calendars, plugins, languages | Verified live, see below for what needs an account |
| Small window for talking | Verified live with the real mouse: moved, resized, shrunk, closed, opened again |
| Natural online voices | Verified live, with the real voices of Edge and a real Gemini model behind them |
| Dictating and marked text in another program | Verified live with the real shortcuts. A recorded voice stood in for the microphone |
| Preview | Verified live with real files |
| Actions of the assistant | 271 of 308 run live in the real program on a clean machine, 169 of them on the laptop as well. Power actions were not run |
| Another model steps in | Verified live, with a stand-in online service that fails in five ways and with a real local model |
| Working in other programs | Verified live on the clean machine against a window made for the test |
| Build | Installer, executable and portable archive built and started |
| Installation, upgrade, removal, keys pressed while NEXUS is closed | Checked on a clean machine with every release build |
| Local AI (Ollama) | Verified live |
| Voice of a provider | Verified with a stand-in provider and real sound. With the owner's free Gemini key, the program itself showed that its limit of 10 texts a day was used up, and changed to the natural voices |
| Gemini chat | Verified live through the program with the owner's key |
| OpenAI, Claude | Protocol verified with mocks |

## New in 1.6.0

Somebody reported that a new user gets no answer and does not know how to get a model or a key ([#2](https://github.com/emmynshuti1/NEXUS/issues/2)). So the first minutes of a new user became a test of their own, in the real program and on a clean machine, and it is part of every release build.

| Check | How | Result |
|---|---|---|
| A new user presses one button and gets an answer | Live on a clean machine: download of engine and model from their real addresses, closed in the middle, opened again | The download went on by itself. The model was installed, tried and answered |
| What is missing is found, a wrong key is refused and not kept | Live, the real service of Google | Pass. A **valid** key was tried only with a stand-in service |
| Quality of the answers of private models | 28 everyday questions in six languages, three times each, on a machine of GitHub with the real models | With the instructions of 1.5, Qwen 3.5 2B was right in fewer than half and used actions for the rest. Now 94%. The smallest model (0.8B): 86% |
| Telling a wish from a question | Core test with 68 sentences in eight languages | All |
| Time to the first word, private model of 0.8B on the laptop | Live, the same questions before and after | 19.3, 2.6, 15.7 and 43.4 s before. 4.2 s for the first, which includes starting the engine, then 0.5, 0.3 and 0.2 s |
| Power used by the dashboard | Live, processor time of all its processes over several seconds | 0.8 cores before, 0.2 to 0.3 now. 0.07 with a still globe |
| Calendars: files as Google, Outlook and Apple write them, time zones, repetition, exceptions, a changed and a lost address, reminders, free time | Core tests, and live with a server of the test. Holidays of three countries live | Pass. The secret address is not in the database |
| Plugins | All services that need no account and 9 MCP servers live, own plugins and local servers in the real program | Pass. Plugins that need an account were tested only up to the request |
| Languages | Every pack is checked for lost placeholders and foreign letters. Windows looked at in Arabic, Hebrew, Hindi, Thai, Japanese, German and Russian. Every window at four sizes in German, Russian, Tamil and Arabic | Nothing is cut off |

**Not run in 1.6**: Google, Microsoft and Apple accounts themselves, a valid key through the new window with the real service, plugins that need an account, and a check of the translations by people who speak the languages.

## New in 1.5.0

The owner reported words nobody had said, a microphone that stayed open, and two equal voices at once. The tests of 1.4 had used a stand-in tone for the voice of a person and had looked at one window only. Each fault was first reproduced in the published 1.4.0 with the new test, and then checked again in 1.5.0.

| Check | How | 1.4.0 | 1.5.0 |
|---|---|---|---|
| One microphone and one voice with two windows open | Live, the real program, a recorded human voice in place of the microphone | Both windows began to listen | One window listens, each sentence is spoken once |
| Keyboard, fan and tones for nine seconds | Live | Sent to be recognised, five recordings | Nothing sent |
| The microphone closes when nobody speaks | Live | Stayed open | Closed after 15 seconds |
| The window is closed while its microphone still opens | Live | Went on recording | No microphone, no words |
| 480 recordings of 40 everyday noises (ESC-50), loud and soft | By hand, the detector of the program | 480 taken for speech | 26, nearly all laughing, coughing or crying |
| 160 recordings of sentences by people and voices in four languages, normal, quiet and with noise behind them | The same | | None missed |
| 96 recordings of single words | The same | | 85 heard |
| Stopping a voice in the moment it begins, a text that arrives late, one Edge that ends while another starts | Live with the real voices, muted | | Never a second voice |
| Real Gemini | Live, through the program with the owner's key | | The recorded sentence written word for word. A whole spoken conversation in Kinyarwanda, written along with the voice |
| The Kinyarwanda voice on this computer | Its recording was given to Gemini to write down | | Understood nearly word for word. A person has not judged how it sounds |
| Downloading, speaking and removing a voice for this computer | Live | | Pass |
| Page numbers, finding, small pages, contents, going on where one stopped, questions beside the file | Automated, a file of 40 pages, slides and a document | The number could not be deleted | Pass |
| Changing the size of cards, rows, columns, free cards and the free sidebar | Automated with a pointer | | Pass. Nothing is cut off |
| Restless visitor: presses anything at random, 12 visits of 70 to 150 seconds in two languages and four sizes | `node tests/visual/monkey.mjs` | | No fault, no window left open |

**Not run in 1.5**: a real microphone in a real room, the judgement of how the voices sound, and downloaded voices other than Kinyarwanda, French and Swahili.

## New in 1.4.0

1.3 was published with a small window that could neither be moved nor closed and gave no answer. The tests of 1.3 had only checked that it opens, with input sent into the page instead of the real mouse. The checks below were made so that this cannot happen again. They are part of every release build.

| Check | How | Result |
|---|---|---|
| Moving the small window by its title and by its empty space, changing its size at the corner, shrinking it to a button, moving the button, closing, opening again at the same place | Live, real mouse, on the clean machine and on the laptop, with another program in front | Pass |
| Rights of every window | Core test compares the list of windows with the code | Pass. The missing entry was the reason for the silent window |
| A typed and a spoken question in the small window | Live. A tone stood in for the words, a stand-in service recognised it | Answered, written along with the voice, then listening again |
| “speak french for me” | Live, the real Gemini model and real natural voices, muted | Answered in French, read by a French voice. The English voice chosen for Windows was not used |
| Several languages, no internet, a language no voice speaks | Automated | The French voice of Windows reads French. A language without a voice stays silent and NEXUS says why |
| A used-up limit | Core test with the real text of the error, and live | The next voice speaks at once. The limit is remembered, also after a restart |
| A silent online model | Live, a service that never answers | Another model answered after 5.4 s. The silent request was ended |
| Five online models before a local one | Core test, and live with failing services | Pass. The real `qwen3.5:4b` then answered after 53 s, loading included |
| Dictating into another program, correcting marked text and replacing it | Live, real shortcuts, a window made for the test | Pass. The program kept the keyboard. A password field stayed empty |
| Moving cards, sidebar and columns | Automated with a pointer, 24 steps, and 3000 random moves in a unit test | No card gets lost. Undo and Esc work |
| 20 moved arrangements at several sizes | Automated | Nothing is cut off or overlaps, except cards that lie freely on purpose |
| Preview of PDF, table, picture, sound and Word | Live, real files | Pages drawn, words on them recognised, sums right, sound playable |
| Sound of the computer for meeting notes | Live, a very quiet tone | Heard |
| Summary of a meeting, tasks from it | Automated with fixed data | Pass |

**Not run in 1.4**: a real meeting with several people, a real microphone, the judgement of how the voices sound, and Office files with unusual contents in the preview.

## Added in 1.3

| Check | How | Result |
|---|---|---|
| An overloaded online model is replaced | Live, the program and a stand-in service on the network address of the computer: overloaded, over the limit, broken off in the middle, gone, wrong key | The other service answered. The half answer was gone, no dearer model was asked, the next message went straight to the helper |
| Online models all fail | Live, laptop, real Ollama | `qwen3.5:4b` answered after 47 s, loading it included |
| A local model fails | Live | Replaced by a local one. The online services received nothing |
| Switching turned off | Live | Only the chosen model is asked, its error is shown |
| Reading and operating a program | Live, clean machine, a small window written for the test that records what really happened in it | Fields in several scripts, forms, checkbox, list, menu, buttons, typing, marked text, words found in a picture, frames and arrows on the screen: all as intended |
| A password field, the Windows key | Live | Refused |
| One permission for a conversation | Live | Further steps were not asked about. *Delete all* was |
| The user presses a key while NEXUS types | Live, key presses from another process | NEXUS stopped at once |
| Esc twice | Live, the same way | The reply ended |
| Word, Excel and PowerPoint files | Opened in Microsoft Office, and read by three independent libraries | No repair message, formula calculated |
| PDF: writing, joining, taking pages, turning | Live, read again | Pass. Words are no longer torn apart |
| Reading older Word and PowerPoint files, rich text, e-books, emails, notebooks, archives, other encodings | Core tests with files built for them | Pass |
| Texts far longer than their place | Automated, 47 screens and windows at 8 sizes | Nothing leaves its card, nothing is cut without dots |
| In a spoken conversation the old answer goes at once, and the new words come first | Automated | Pass |
| The sidebar button on every screen, opening by pointing | Automated | Pass |
| Ctrl+Shift+M while NEXUS is closed and another program is open | Clean machine, real key presses, four cold starts per run | The small window opens, the other program keeps the keyboard. 1.3.0 failed this in one of two runs, which 1.3.1 corrects |

**Not run**: shutting down, restarting, sleeping, hibernating, locking, turning the screen off and emptying the Recycle Bin. They were read through but not triggered. Taking over was tested with key presses sent by another process, not with a hand on a real mouse. Recordings were tested with sound files, not with every video format.

## Automated tests

| Suite | Command | Result |
|---|---|---|
| Core | `cargo test --lib` | 218 passed, 8 left out, because they touch the real desktop, real services, the voices of Edge or the loudspeaker (run by hand, passed) |
| Static checks | `cargo clippy -- -D warnings`, `eslint`, `tsc` | clean |
| Interface units | `npm test` | 83 passed |
| Interface: interactions, accessibility rules, layouts at all sizes, and checks with very long texts | `npm run test:ui` | 1543 passed |
| French coverage | `npm run strings` | 3156 strings, 0 untranslated |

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
| Gemini with a valid key | Live, through the program | Pass: chat, correcting a text. Single models of the service were silent for up to 30 s at times |
| OpenAI, Claude with a valid key | | **Not tested** |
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

1.5.0 and 1.3.1 updated themselves to the published 1.6.0 on a clean machine: found, downloaded, verified within 11 seconds, installed after closing, and started. 1.2.0 and 1.3.0 updated themselves to 1.3.1 in the same way, within 13 and 9 seconds. The laptop of the owner also updated itself from 1.2.0 to 1.3.1.

On the laptop: 1.0.0 upgraded in place, data kept, both shortcuts active. Removal was tested only on the CI machine, because the laptop holds real user data.

## Performance

Measured with 1.1.0 on the laptop with the release build, all processes of NEXUS together.

| | |
|---|---|
| Dashboard, animated globe | about 3% of the processor (1.6.0) |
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

Windows 10, ARM64, several monitors with different scaling, a real screen reader, very long sessions, and the items marked above.
