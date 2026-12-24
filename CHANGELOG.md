# Changelog

This project follows [Semantic Versioning](https://semver.org).

## 1.2.0

### New
- **The voice leads.** With reading aloud on, NEXUS speaks first and writes the reply along with its voice, sentence by sentence while the model is still writing. *Show all* skips ahead, and a setting brings the old order back
- **218 actions** instead of 78: window layout, text tools, dates and time zones, currencies, public holidays, Wikipedia, duplicate files, ZIP, clipboard, microphone, notes, tasks, conversations and NEXUS itself. Online models are told only about those that fit and can look up the rest
- **116 shortcuts** instead of 38. Fifteen work in every application, even while NEXUS is closed
- **Cards can be hidden, shown and folded**, on the card itself, in one list (Alt+A), or under Settings, Cards. The right column of Assistant and Activity has its own button
- **More cards when there is room**: coming up, notes, computer health, saved messages, top programs, drives, kinds of events
- **Explanations at the pointer** for buttons, cards and numbers, with their shortcut. They also show texts that are cut off
- **Icon size**, beside zoom and text size
- One state for the connection. The header and the assistant always agree, and a click explains the internet and the AI model separately
- The source is now under the MIT licence

### Fixed
- Zoomed out, the content stayed small in the middle of large empty cards, and the settings used half of the width
- Larger text ran into other text or out of its card. The layout now counts text and icon size like a smaller window
- The title of the mission timeline pushed its choice of days out of the card
- After one overloaded answer of an online provider, the assistant said OFFLINE until the next success, while the header said Online
- Graphs fell into pieces when NEXUS had been closed. Those times are now shaded and bridged with a dashed line
- The average response time included the time NEXUS waited for your permission
- With the quick assistant and the main window on the same conversation, a reply could be spoken twice
- Pressing the circle of a spoken conversation while the microphone was still opening ended the conversation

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
