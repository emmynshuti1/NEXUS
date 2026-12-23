# Configuration

Everything is set in the application. There are no configuration files to edit, and keys never belong in a file.

## Providers

| Provider | Endpoint | Key |
|---|---|---|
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
| `OLLAMA_MODELS` | Respected when checking free disk space |

## Command line

`NEXUS.exe --minimized` starts in the system tray.

## Workflows

Steps run in order: check the system, open an application or web page, show a notification, save a note, add a task, wait, ask the AI model. Write `{{previous}}` in a text to insert the result of the step before it.
