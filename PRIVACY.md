# Privacy

NEXUS has no account, no telemetry and no server of its own.

## What stays on your computer

Conversations, tasks, reminders, notes, workflows, settings, activity and performance history are stored in one SQLite database in `%LOCALAPPDATA%\com.emmynshuti.nexus.commandcenter`. The portable edition uses the `data` folder beside the program. The edition from the Microsoft Store uses the folder Windows keeps for it, `%LOCALAPPDATA%\Packages`, under the name of the package. API keys are in Windows Credential Manager.

## When NEXUS uses the internet

| When | Where | What is sent |
|---|---|---|
| At start and every six hours, if update checks are on, or when you check. Not in the edition from the Microsoft Store | `api.github.com` | A plain request for the list of releases |
| When an update is downloaded | `github.com` | Nothing about you |
| When you install a model, the light engine or Ollama | `huggingface.co`, `registry.ollama.ai`, `github.com` | The name of the model |
| When you install offline speech recognition or a voice for this computer | `github.com`, `huggingface.co` | Nothing about you |
| When a conversation uses an online provider **you added** | That provider | The conversation, attached files, results of actions, your remembered facts, instructions and name |
| When the chosen online model cannot answer and another one steps in | Another service **you added**, or none if a local model helps | The same as above |
| When speech recognition uses an online provider | That provider | The recording. For an audio or video file you attach, its sound |
| When a natural online voice reads something aloud, which is the normal setting for reading aloud | Microsoft, through the Edge browser on your computer | The text that is read, also in conversations with a local model |
| When the voice of a provider you chose reads something aloud | That provider | The text |
| When you dictate or work on marked text in another program | The engine for speech and the model you use | Your words, or the marked text |
| When you take meeting notes | The engine for speech and the model you use | The sound in short parts, and the words for the summary |
| When the weather, sunrise or air quality is shown, if you named a town | `open-meteo.com` | The name and position of the town |
| When you or the assistant convert money | `open.er-api.com` | The code of the currency |
| When public holidays are looked up | `date.nager.at` | The country |
| When a word is looked up | `dictionaryapi.dev` | The word |
| When Wikipedia is read | `wikipedia.org` | The topic |
| When the internet connection is tested | `cloudflare.com`, `google.com`, `msftconnecttest.com` | A plain request |
| When a calendar from an address is read, once an hour | The server of that calendar | The address you entered |
| When public holidays are in your calendar, once a day | `calendar.google.com` | The country and your language |
| When you search the directory of plugins | `registry.modelcontextprotocol.io` | The words you search for |
| When a plugin **you added** is used | The service named in its details | The words of the request, and your key for it |
| When you allow the actions *Read a web page*, *Check a website* or *Read a news feed* | That website | An ordinary page request |

Switching to another service can be turned off in Settings, AI Providers. A conversation with a local model never moves to an online one.

Local models receive the same information, but on your computer. Models that Ollama marks as cloud models are labelled ONLINE in NEXUS because they run elsewhere.

**Local-only mode** (Settings, Privacy and Security) blocks all online AI, online speech and every lookup in this table from the weather down, in the core of the application.

## Calendars and plugins

Events are stored in the database on your computer. The address of a subscribed calendar works like a password, so it lies in Windows Credential Manager. The assistant asks before the content of your calendar goes to an online model.

The details of a plugin name every server it talks to. A plugin that is a program on your computer can send data wherever it wants, like any other program. Add only those you trust.

When you let your AI model improve a language, the texts of the interface are sent to it, and nothing of yours.

## Reporting a reply of an AI model

*Report this reply* in the menu of a reply opens a public form on GitHub. Only the name of the model is filled in. The reply itself is not sent.

## Your controls

Export everything as JSON, back up and restore, delete any category permanently, set automatic deletion, or stop saving conversations at all. Uninstalling removes the program and keeps your data folder. Delete the folder to remove everything. With the edition from the Microsoft Store, Windows deletes the data folder when you uninstall, so make a backup first if you want to keep something. API keys stay in Windows Credential Manager until you delete them under *Clear Data* or there.

## Voice

**Reading aloud** uses the natural online voices of Microsoft whenever there is an internet connection, also when the model runs on your computer. To keep these texts on your computer, choose *Natural voices on this computer* or *Windows (offline)* under *Settings, Voice*, or turn on local-only mode. NEXUS uses an invisible window of Microsoft Edge with a folder of its own for this, so your browser, its history and your account are not involved.

**The microphone** is open only while a window of NEXUS shows it, and closes together with that window. What counts as speech is decided on your computer. Sound without a voice is thrown away and sent to nobody.

**Listening** stays on this computer while your model is a local one, unless you choose an online engine yourself. NEXUS asks Google and OpenAI not to store speech requests. With a free Gemini key, Google's terms still allow it to use the content to improve its products.

With on-device recognition, a recording exists as a temporary file only while it is transcribed and is then deleted.

## Files and meetings

The preview draws files on this computer. A file or a part of it reaches a model only when you send a message with it or ask about it. NEXUS remembers where an attached file lies, so that the preview can show it later.

Meeting notes are taken only after you start them, and every screen of NEXUS shows it meanwhile. The sound is kept in memory until its words are written down, and is never saved. Tell the other people that you take notes with a machine. In many countries the law asks for it.

## Other programs

NEXUS reads a window, the marked text or the screen only when a model asks for it and you allow it, for one step or for the conversation. The result goes to the active model like any other answer, so with an online model it leaves your computer. NEXUS says so when it asks. Recognising words on the screen and in pictures happens on this computer, through Windows.

While NEXUS works in another program or its small window is open, it notices that you move the mouse or press a key, so that you can take over, and whether Esc was pressed twice. It keeps only the time of that, never which keys. It does not read or type passwords, and does not operate command windows, the registry, password managers or itself.

## Your name and picture

The name is stored with the settings and is told to the active model so that it can address you. The picture is reduced to a small square, stored in the same database, and never sent anywhere.

## Shortcuts while NEXUS is closed

If this setting is on, a small second copy of the program (`NEXUS.exe --shortcuts`) starts with Windows. It waits for the sixteen shortcuts of the group *Everywhere in Windows*, has no window, reads no other keys, and never uses the network. Four of them it carries out itself: saving a screenshot in your Pictures folder, muting the sound, playing or pausing music, and keeping a window on top. Settings, Keyboard Shortcuts turns it off and removes its start entry.
