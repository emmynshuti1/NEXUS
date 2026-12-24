# Privacy

NEXUS has no account, no telemetry and no server of its own.

## What stays on your computer

Conversations, tasks, reminders, notes, workflows, settings, activity and performance history are stored in one SQLite database in `%LOCALAPPDATA%\com.emmynshuti.nexus.commandcenter`. The portable edition uses the `data` folder beside the program. API keys are in Windows Credential Manager.

## When NEXUS uses the internet

| When | Where | What is sent |
|---|---|---|
| At start and every six hours, if update checks are on, or when you check | `api.github.com` | A plain request for the list of releases |
| When an update is downloaded | `github.com` | Nothing about you |
| When you install a model or Ollama | `registry.ollama.ai`, `github.com` | The name of the model |
| When you install offline speech recognition | `github.com`, `huggingface.co` | Nothing about you |
| When a conversation uses an online provider **you added** | That provider | The conversation, attached files, results of actions, your remembered facts, instructions and name |
| When speech recognition uses an online provider | That provider | The recording |
| When an online voice reads something aloud | That provider | The text |
| When the weather is shown, if you named a town | `open-meteo.com` | The name and position of the town |
| When you allow the action *Read a web page* | That website | An ordinary page request |

Local models receive the same information, but on your computer. Models that Ollama marks as cloud models are labelled ONLINE in NEXUS because they run elsewhere.

**Local-only mode** (Settings, Privacy and Security) blocks all online AI, online speech, the weather and reading web pages in the core of the application.

## Your controls

Export everything as JSON, back up and restore, delete any category permanently, set automatic deletion, or stop saving conversations at all. Uninstalling removes the program and keeps your data folder. Delete the folder to remove everything.

## Voice

*Automatic* chooses an online voice only while your active model is online as well. With a local model, recordings and texts stay on this computer unless you choose an online engine yourself. NEXUS asks Google and OpenAI not to store speech requests. With a free Gemini key, Google's terms still allow it to use the content to improve its products.

With on-device recognition, a recording exists as a temporary file only while it is transcribed and is then deleted.

## Your name and picture

The name is stored with the settings and is told to the active model so that it can address you. The picture is reduced to a small square, stored in the same database, and never sent anywhere.

## Shortcuts while NEXUS is closed

If this setting is on, a small second copy of the program (`NEXUS.exe --shortcuts`) starts with Windows. It waits for the two global shortcuts, has no window, reads no other keys, and never uses the network. Settings, Keyboard Shortcuts turns it off and removes its start entry.
