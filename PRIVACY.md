# Privacy

NEXUS has no account, no telemetry and no server of its own.

## What stays on your computer

Conversations, tasks, reminders, notes, workflows, settings, activity and performance history are stored in one SQLite database in `%LOCALAPPDATA%\com.emmynshuti.nexus.commandcenter`. The portable edition uses the `data` folder beside the program. API keys are in Windows Credential Manager.

## When NEXUS uses the internet

| When | Where | What is sent |
|---|---|---|
| At start, if update checks are on, or when you check | `api.github.com` | A plain request for the list of releases |
| When you install a model or Ollama | `registry.ollama.ai`, `github.com` | The name of the model |
| When you install offline speech recognition | `github.com`, `huggingface.co` | Nothing about you |
| When a conversation uses an online provider **you added** | That provider | The conversation, attached files, results of actions, your remembered facts, instructions and name |
| When you choose online speech recognition | OpenAI | The recording |

Local models receive the same information, but on your computer. Models that Ollama marks as cloud models are labelled ONLINE in NEXUS because they run elsewhere.

**Local-only mode** (Settings, Privacy and Security) blocks all online AI and online speech recognition in the core of the application.

## Your controls

Export everything as JSON, back up and restore, delete any category permanently, set automatic deletion, or stop saving conversations at all. Uninstalling removes the program and keeps your data folder. Delete the folder to remove everything.

## Voice

With on-device recognition, a recording exists as a temporary file only while it is transcribed and is then deleted.
