# Configuration

Everything is set in the application. There are no configuration files to edit, and keys never belong in a file.

## Providers

| Provider | Endpoint | Key |
|---|---|---|
| Light engine of NEXUS | chosen at every start | made at every start |
| Ollama | `http://127.0.0.1:11434` | none |
| LM Studio | `http://127.0.0.1:1234` | optional |
| OpenAI | `https://api.openai.com/v1` | required |
| Anthropic Claude | `https://api.anthropic.com` | required |
| Google Gemini | `https://generativelanguage.googleapis.com/v1beta` | required |
| llama.cpp server | `http://127.0.0.1:8080/v1` (OpenAI-compatible) | optional |
| vLLM | `http://127.0.0.1:8000/v1` (OpenAI-compatible) | optional |

Plain `http` is accepted only for this computer and private network addresses.

## Environment variables

| Variable | Effect |
|---|---|
| `NEXUS_DATA_DIR` | Uses another data folder. Meant for development and testing |
| `NEXUS_TEST_PORT` | Together with `NEXUS_DATA_DIR`: opens the interface to automated tests on this port of the computer itself |
| `OLLAMA_MODELS` | Respected when checking free disk space |

## Command line

| Option | Effect |
|---|---|
| `--minimized` | Starts in the system tray |
| `--open` | Opens NEXUS or brings it to the front |
| `--quick` | Opens only the quick assistant |
| `--do=name` | Runs one of the shortcuts that work everywhere after starting, for example `--do=quickNote` |
| `--shortcuts` | Waits for the global shortcuts without starting NEXUS. Used by the start entry |
| `--stop` | Ends NEXUS and the shortcut helper. Used by the installer |

## When a model cannot answer

*Settings, AI Providers, Switch to another model automatically* is on by default. The order is described in [Architecture](../ARCHITECTURE.md). To always return to one model, choose it at the top of the assistant: that also ends every waiting time.

## Voice

For reading aloud, *Automatic* uses the natural online voices of Microsoft Edge, then your connected providers, then natural voices you have downloaded for this computer, then the voices of Windows. *Natural voice* chooses one voice for each language. Voices called *Multilingual* speak many languages with one sound. Kinyarwanda has no voice of its own there. Download one under *Natural voices on this computer*. Until then a Swahili voice reads it, whose letters sound almost the same.

The voices for this computer come from the projects Piper and MMS and are spoken by the engine sherpa-onnx. The engine takes 25 MB, a voice about 21 MB, and the one for Kinyarwanda 114 MB. The licence of MMS (CC BY-NC 4.0) allows private use, not commercial use.

*Names and words NEXUS should know* goes along with each recording to the engine that recognises it. *Listen as soon as the talk window opens* can be turned off, and the round button then opens the microphone.

A free Gemini key allows about 10 spoken texts a day per model. If you choose Gemini as the voice, the natural voices take over after that.

For listening, *Automatic* uses the online provider only while the active model is online too. For Kinyarwanda, Igbo, Luganda and Zulu, choose an online engine, because Whisper does not know them.

For a compatible server, NEXUS looks for models with `whisper` or `transcribe` in their name for listening, and `tts`, `orpheus`, `kokoro` or `speech` for speaking.

## Cards

*Settings, Cards* lists the cards of every screen. Normal cards are on or off. Extra cards have a third choice, *When there is room*: they appear by themselves in a large or zoomed-out window. Cards of a side column can be folded to their title.

## Shortcuts everywhere in Windows

On keyboards where AltGr and a letter type a character, such as € on many European layouts, NEXUS leaves that combination alone and tells you, so that you can choose another key.

Ctrl+Shift+M is also used inside some programs, such as Teams for muting. While NEXUS has it, those programs do not receive it. Settings, Keyboard Shortcuts changes it.

## Calendars

*Add calendar* takes a file, an address or the holidays of a country.

- **Google:** on calendar.google.com open Settings, choose the calendar on the left, and copy the *Secret address in iCal format*. For a file choose *Import and export*, *Export*.
- **Outlook:** on outlook.com open Settings, *Calendar*, *Shared calendars*, publish the calendar with all details and copy the ICS link.
- **Apple:** in the Calendar app open the settings of the calendar, switch on *Public calendar* and copy the link.

Addresses are read again every hour, holidays once a day. Events of such calendars are changed where they come from. A copy in your own calendar can be changed in NEXUS.

## Languages

Texts you correct, and those your AI model writes, lie in the folder `languages` of the data folder. *Save as file* writes a file with all texts of a language. To share it, attach it to an [issue](https://github.com/emmynshuti1/NEXUS/issues/new/choose).

## Updates

*Install automatically* downloads a new version in the background, compares it with the checksum GitHub publishes, and installs it when NEXUS closes. *Restart and install* does it at once. The portable edition only tells you about new versions.

## Workflows

Steps run in order: check the system, open an application or web page, show a notification, save a note, add a task, wait, ask the AI model. Write `{{previous}}` in a text to insert the result of the step before it.
