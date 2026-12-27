# Changelog

This project follows [Semantic Versioning](https://semver.org).

## 1.6.1

### Fixed
- **Improving marked text sometimes said that nothing was marked.** NEXUS emptied the clipboard right before it asked the other program to copy, and the copy could get lost. It now waits for the copy and asks once more if nothing arrives. In a test with a simple text window, 1.6.0 missed the text in 5 of 12 tries. The new way found it in all 37
- The clipboard was emptied when nothing was marked. It now stays as it was

### New
- *Report this reply* in the menu of a reply opens a form for replies of an AI model that are offensive or dangerous. The reply itself is not sent

## 1.6.0

### New
- **NEXUS gets itself ready** ([#2](https://github.com/emmynshuti1/NEXUS/issues/2)). At every start it looks for what is missing. A model that is already on the computer or connected is used without a question. Otherwise a window offers two ways and does the work: a free key of Google Gemini in three steps, which is recognised, tried and stored by itself, or a private model with one press. It also checks the internet, the microphone, speech recognition and free space, each with a button that repairs it. A question asked before that stays in the field and can be sent as soon as a model is ready
- **A light engine for private models.** 28 MB instead of the 2 GB of Ollama, with three sizes of Qwen 3.5, of which the fitting one is recommended. An interrupted download goes on by itself, also after a restart
- **Calendars.** Month, week and list. Import of `.ics` files and the archive of Google Calendar, also by dropping them on the window, calendars from an address that stay up to date, public holidays of 216 countries, your own events with repetition, reminders and links to meetings, search, and export. The assistant can read the calendar, find free time and add events. The daily briefing and the card *Coming up* show events
- **Plugins.** 59 ready to use, a search in the open directory of MCP servers, plugin files, the settings of other AI programs, and a form for your own. See [Plugins](docs/PLUGINS.md)
- **216 languages** for the interface, with a search. English and French are complete and written with care, 50 more are translated completely by a machine, 33 in everything the screens show, and 13 partly. The list says how much. The rest is in English until your AI model translates it. The first start speaks the language of Windows. Every text can be corrected, and corrections can be saved as a file for others. Arabic, Hebrew, Persian, Urdu and others are written from the right
- Messages of errors appear in the language of the interface

### Changed
- **Private models answer sooner and far better.** A small model that was shown the actions of NEXUS used them for everything: asked who wrote Hamlet, it wrote a note. NEXUS now decides by itself, in eight languages, whether something has to be done. If not, the model simply answers. If so, it sees only the actions that fit. In a test with 28 everyday questions, asked three times each, the recommended model was right in 94% of the cases, before in fewer than half. There is also a tenth to read, so on a laptop the first word comes after half a second instead of three to forty
- A model from the Ollama library can be installed without Ollama. NEXUS installs Ollama first
- A task appears in the calendar only when it has a date

### Fixed
- Esc in a window that lies in another one closed both
- **The dashboard used most of a processor core all the time.** A small line beside *System online* was drawn 60 times a second, and the globe drew its orbits anew in every picture. The rings of the gauges glided all the time as well. Now everything moves calmly, on battery and while a private model thinks even less often. Measured on a laptop: 0.8 cores before, 0.2 to 0.3 after, with the same picture
- Small private models answered English questions in French and repeated the date of the question
- In languages written from the right, times, sizes and brackets stood in the wrong order, arrows pointed the wrong way, and the list of models opened outside the window
- A window opened with the keyboard showed the hint *Close* over its own buttons
- “Write a poem” made a private model think that another program should be operated

## 1.5.0

### Fixed
- **Two microphones and two voices.** What NEXUS said to its small window also reached the large one. Ctrl+Shift+M therefore started a conversation in both: two recordings, two answers in the same voice, and a second microphone that went on listening and writing after the small window had been closed. Every window now hears only what is meant for it, and the core allows one microphone and one voice in the whole program
- **Words nobody said.** Everything loud enough counted as speech, and services invent words for noise. Two small neural networks now decide what is a voice. Of 480 recordings of everyday noises, 1.4.0 took all for speech and 1.5.0 takes 26, nearly all of them laughing or coughing. No sentence was missed. Words that no person can have said in that time are left out as well
- A microphone could stay open when its window was closed or its button pressed a second time while it was still opening. Hiding a window now closes its microphone in every case, and one that brings no sound is released after five seconds
- A voice that was stopped in the moment it began went on speaking beside the next one
- Pressing the round button while speaking could lose the words
- A quick first message in a new private conversation could be kept like an ordinary one
- The page number in the preview could not be deleted and written anew, a jump could show the number of the page before, slides always showed page 1, and *Find* reached only pages that had been drawn already
- Text typed in the settings was lost when a key left the page
- More than ten files were cut down to ten without a word

### New
- **Every card in your size.** Pull the edge between two cards, between two rows or beside a column. Free cards and the free sidebar can be taken at every edge. A double click brings the usual size back, and the menu of a card has *Larger* and *Smaller*
- **A better look into files.** Small pictures of all pages, the contents of documents, a list of all places found with their pages, the whole page or full width, turning, and a window that fills the screen. A file opens where you left it. Questions are asked and answered beside the document, with marks that lead to the page, and marked words go to your notes
- **Natural voices without internet**, one by one, in 14 languages, about 20 MB each. Among them is a voice for **Kinyarwanda**, which no online voice of NEXUS speaks. It is used for that language as soon as it is installed
- **Short answers when you talk.** Spoken questions get answers the length of a conversation, without lists and symbols
- **Names and words NEXUS should know**: names of people and places that speech recognition then writes correctly
- **Folders of conversations know what they are about.** What you write down for a folder goes along with every question in it. Folders can be folded, renamed and removed
- *Try the microphone* in *Settings, Voice* shows what NEXUS hears. The window for talking says “Listening” only while the microphone is really open, and *I hear you* when it hears a voice. The large window says when a microphone is open elsewhere
- The window for talking can open without listening at once, if you prefer that

### Changed
- When the voice of a service fails, the one that steps in stays for ten minutes, so that voices do not take turns
- A conversation ends after 15 seconds without a voice

## 1.4.0

### New
- **A natural voice in every language.** More than 300 online voices in over 70 languages, free, without a key and without a daily limit. They come from Microsoft Edge, which is part of Windows. One voice can be chosen for each language
- **The small window for talking is really small**, can be dragged from anywhere on it, made larger, and shrunk to a round button that goes on listening and speaking. It remembers its place
- **Dictate into any program** with Ctrl+Alt+M: every pause writes a tidy sentence where the cursor is, without filler words and with punctuation
- **Help with marked text in any program** with Ctrl+Alt+W: correct, clearer, shorter, friendlier, more formal, translate, reply, explain, or your own wish. One click puts the result back
- **Meeting notes.** NEXUS listens to the microphone and the sound of the computer, writes down who said what, and sums up decisions and tasks. The recording is never saved
- **Cards and sidebars go where you want.** Take a card by its title: dropped anywhere it lies there freely and its size can be changed, on another card both change places, at an edge it moves in. The sidebar goes to the right, to the left or lies freely, and can be made wider. Undo, Esc and one button bring everything back. All of it also works from the menu of a card, without a mouse
- **A preview for every file you attach**: pages of a PDF, sortable tables with sums, Word documents, slides, pictures, code, archives, sound and video. Words in scanned pages and photos can be marked and found. Mark words or draw a frame around a chart and ask about it. Dates, amounts, addresses and links are listed beside it, and NEXUS can read the file aloud
- **Answers lead to the page.** When a model takes something from an attached document, the page number in the answer opens it
- 308 actions and 122 shortcuts, eighteen of them everywhere in Windows

### Changed
- Replies are read by an online voice whenever there is internet, also in conversations with a local model. The voices of Windows are the backup. *Settings, Voice* and local-only mode keep every text on this computer
- Up to five online models are asked before one on this computer answers. Models that were busy a moment ago get another chance first, and one lost connection no longer ends the search
- A silent online model is given up after 9 to 35 seconds, depending on its size, instead of a minute

### Fixed
- The small window for talking could not be moved, showed no answer showed no answer and spoke nothing, and closing it did nothing. In the first seconds, clicks on it could be undone when another program was open
- An English voice of Windows read texts in other languages. A voice now never reads a language it does not know
- After ten spoken sentences a free Gemini key was used up for the day, and NEXUS did not say so. The next voice now takes over at once, and used-up limits are remembered
- “Speak French” changed the language of the menus and turned the voice on instead of getting an answer in French
- Limits that last for hours were shown and treated as seconds

## 1.3.1

### Fixed
- When Ctrl+Shift+M started NEXUS, the program you were working in sometimes lost the keyboard for a moment
- Choosing the same model again now asks it at once, even if it was busy a moment ago

## 1.3.0

### New
- **Talk from anywhere.** Ctrl+Shift+M opens a small window for speaking or typing over any program, even while NEXUS is closed. It does not take the keyboard away from the program you work in. In front of NEXUS it opens the large view as before
- **Help inside other programs.** NEXUS can read windows, the marked text and the screen, press buttons, fill in fields and forms, choose from lists and menus, scroll, type, and show you where something is by drawing on the screen. One permission can cover a whole conversation. Sending, buying and deleting is still asked about every time. Moving the mouse takes over, Esc twice stops
- **Another model steps in** when the chosen one is overloaded, over its limit or gone: up to five online ones, then the ones on this computer. A local model is only replaced by a local one
- **306 actions** instead of 218: Word, Excel, PowerPoint and PDF files, joining and splitting PDFs, pictures, the volume of single programs, what is playing, calendar events, messages and more
- **Reads nearly every file**: Excel, PowerPoint, OpenDocument, older Office files, rich text, e-books, emails, notebooks, ZIP, more kinds of pictures, scanned pages, and the speech in audio and video files
- **A button for the sidebar on every screen**, beside the state. A narrow sidebar opens while the pointer is on it
- The voice window and the assistant now say what NEXUS is doing in another program

### Fixed
- Long texts of actions ran out of their message. Every screen and window is now tested with texts far longer than their place, which also found recent conversations, attachments, notices and titles
- In a spoken conversation the last answer stayed on the screen until the new words were recognised. It now goes at once, and your words come first
- Words in PDF files were torn apart ("Pl an 2 .5 0"), and columns of tables ran together
- Short recordings could be taken for another language. NEXUS now tells the service which languages you probably speak
- A failed online recognition or voice no longer ends the conversation. Another service, or this computer, takes over
- The button to the latest message covered the menu of your own message
- Models opened a translation service instead of answering in the language they were asked for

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
