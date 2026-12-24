# Changelog

This project follows [Semantic Versioning](https://semver.org).

## 1.1.1

### Fixed
- A temporary limit of a free Gemini key was reported as "quota used up". NEXUS now says how many seconds to wait, waits by itself when it is short, and says when a model is not part of the free tier

## 1.1.0

### New
- **Voice from your provider.** Gemini, OpenAI and compatible services can listen and speak. Voices can be chosen, languages are recognised automatically, and 74 languages can be set as a hint
- **Talk with NEXUS**, a spoken conversation, and the voice switch on the Assistant screen
- **Alt+N opens NEXUS from anywhere**, and the quick assistant opens too, even while NEXUS is closed
- **Updates install themselves**, or on request, or only notify
- **78 actions** instead of 17, in groups with one permission each. Local models are told only about those that fit the question
- **Your picture and name** in conversations, the header and the activity stream, updated at once
- Opening screen, a guide for new users, and a tour of the interface
- Themes (dark, midnight, light, like Windows), accents and own colours, message width, assistant name and answer style
- Accessibility page: typefaces, line spacing, colour vision, larger buttons, plain surfaces, stronger focus, visual alerts, announcements
- Zoom with Ctrl and the mouse wheel or keys, from 50 to 300%, and layouts for windows down to 420 x 420
- 38 shortcuts, all adjustable, with an overview (Ctrl+/)
- Daily briefing with weather, focus sessions, insights, computer health with advice
- Commands and saved prompts after a slash, suggestions under replies, saved messages, search inside a conversation, private conversations, questions about the screen or copied text, own quick commands, quiet sounds

### Fixed
- The name was saved only after leaving the field, and conversations always said YOU
- Recent conversations lost their titles in windows narrower than 1420 pixels
- The first letter typed into the search field in the header was lost
- Changing the interface scale could leave the wrong size until the window was resized
- Pressing the microphone button twice quickly could open the microphone twice
- Background noise could keep a recording from ending
- OpenAI speech recognition would have failed after its old models are switched off
- Several icons did not show what they stand for, such as memory, storage and the message menus
- The update check wrote the same event into the activity stream every time

## 1.0.0

A new application, written from the ground up. The earlier Python implementation is preserved in the branch `backup/python-version`.

- Dashboard, Assistant, System, Activity and Settings screens
- Local AI with Ollama, LM Studio and compatible servers: discovery, recommendations for your hardware, installation with progress and a test question
- Online AI with OpenAI, Anthropic Claude, Google Gemini and OpenAI-compatible services
- Streaming replies with Markdown, code, tables, branching, editing and regeneration
- 17 desktop actions behind a permission system
- Live hardware monitoring with history and alerts
- Tasks, reminders, calendar, notes, saved prompts, workflows, document search and memory
- Offline speech recognition and speech output
- Command palette, quick assistant window, system tray, notifications
- English and French
- Per-user installer, single executable and portable edition
