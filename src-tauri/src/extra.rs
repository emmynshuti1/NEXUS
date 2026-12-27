//! More actions: text, numbers, dates, window layout, files, information from the internet, and NEXUS itself.
//! The rules are those of `tools`: typed arguments, no shell, and the user's permission for what reaches outside.
use crate::{
    actions::{self, blocking, clip_long, defs, folder, int, note, place, plain_name},
    activity::clip,
    automation::{self, Item},
    chat, conversations as conv, desktop, documents,
    error::{Error, Result},
    knowledge, monitor,
    settings::Settings,
    state::AppState,
    texts,
    tools::{self, Def, Risk},
    web,
};
use serde_json::{json, Value};
use std::{collections::HashMap, path::{Path, PathBuf}};
use tauri::{AppHandle, Emitter, Manager};
use tokio_util::sync::CancellationToken;

defs! {
    EXTRA:
    // text
    "count_words" text Read "Count words" "Counts words, characters, sentences and paragraphs, with the reading time." ["text"] r#"{"text":{"type":"string"}}"# "count words characters length compter mots";
    "change_case" text Read "Change upper and lower case" "Rewrites a text in capitals, small letters, as a title, a sentence, or as a name for code." ["text", "style"] r#"{"text":{"type":"string"},"style":{"type":"string","enum":["upper","lower","title","sentence","snake","kebab","camel"]}}"# "uppercase lowercase capital letters title case majuscules minuscules";
    "sort_lines" text Read "Sort lines" "Sorts the lines of a text by alphabet, or by value if they are numbers." ["text"] r#"{"text":{"type":"string"},"descending":{"type":"boolean"}}"# "sort lines list alphabet order trier";
    "remove_duplicate_lines" text Read "Remove repeated lines" "Keeps every line of a text only once." ["text"] r#"{"text":{"type":"string"}}"# "duplicate repeated lines unique list doublons";
    "replace_text" text Read "Find and replace in a text" "Replaces every occurrence of some words in a text and counts them." ["text", "find", "replace"] r#"{"text":{"type":"string"},"find":{"type":"string"},"replace":{"type":"string"}}"# "replace find text substitute remplacer";
    "extract_emails" text Read "Find email addresses" "Lists the email addresses in a text." ["text"] r#"{"text":{"type":"string"}}"# "extract email addresses contacts list extraire";
    "extract_links" text Read "Find links" "Lists the web addresses in a text." ["text"] r#"{"text":{"type":"string"}}"# "extract links urls addresses extraire liens";
    "extract_numbers" text Read "Find numbers" "Lists the numbers in a text with their sum." ["text"] r#"{"text":{"type":"string"}}"# "extract numbers sum amounts list nombres";
    "clean_text" text Read "Tidy up a text" "Removes extra spaces, empty lines and invisible characters." ["text"] r#"{"text":{"type":"string"}}"# "clean tidy spaces blank lines format nettoyer";
    "compare_texts" text Read "Compare two texts" "Shows which lines were added and removed between two texts." ["first", "second"] r#"{"first":{"type":"string"},"second":{"type":"string"}}"# "compare difference texts versions changed comparer";
    "encode_text" text Read "Encode a text" "Writes a text as Base64, URL, hexadecimal, binary, HTML or Morse code." ["text", "format"] r#"{"text":{"type":"string"},"format":{"type":"string","enum":["base64","url","hex","binary","html","morse"]}}"# "encode base64 url hex binary html morse coder";
    "decode_text" text Read "Decode a text" "Reads Base64, URL, hexadecimal, binary, HTML or Morse code." ["text", "format"] r#"{"text":{"type":"string"},"format":{"type":"string","enum":["base64","url","hex","binary","html","morse"]}}"# "decode base64 url hex binary html morse décoder";
    "hash_text" text Read "Calculate a checksum of a text" "SHA-256 checksum of a text." ["text"] r#"{"text":{"type":"string"}}"# "hash sha256 checksum somme";
    "format_json" text Read "Format JSON" "Checks JSON and writes it with clear indentation." ["text"] r#"{"text":{"type":"string"}}"# "json format pretty valid check";
    "create_qr_code" text Act "Create a QR code" "Saves a QR code for a link or text in the folder Pictures, NEXUS and opens it." ["text"] r#"{"text":{"type":"string"}}"# "qr code barcode link scan";
    // numbers
    "calculate_percentage" numbers Read "Calculate a percentage" "of: a percent of b. share: a as a percentage of b. change: growth from a to b." ["kind", "a", "b"] r#"{"kind":{"type":"string","enum":["of","share","change"]},"a":{"type":"number"},"b":{"type":"number"}}"# "percent percentage discount increase growth pourcentage remise";
    "split_bill" numbers Read "Split a bill" "Divides an amount between people, with a tip if wanted." ["total", "people"] r#"{"total":{"type":"number"},"people":{"type":"integer"},"tip_percent":{"type":"number"}}"# "split bill tip share restaurant people addition partager";
    "loan_payment" numbers Read "Calculate a loan" "Monthly payment and total interest of a loan with a fixed rate." ["amount", "yearly_rate", "months"] r#"{"amount":{"type":"number"},"yearly_rate":{"type":"number","description":"Percent per year"},"months":{"type":"integer"}}"# "loan mortgage credit payment interest monthly prêt crédit";
    "savings_growth" numbers Read "Calculate savings" "What savings grow to with monthly payments and a constant rate." ["start", "monthly", "yearly_rate", "years"] r#"{"start":{"type":"number"},"monthly":{"type":"number"},"yearly_rate":{"type":"number"},"years":{"type":"integer"}}"# "savings interest compound grow save épargne intérêts";
    "summarize_numbers" numbers Read "Summarise numbers" "Sum, mean, median, smallest, largest and spread of the numbers in a text." ["numbers"] r#"{"numbers":{"type":"string"}}"# "average mean median statistics sum numbers moyenne statistiques";
    "convert_number_base" numbers Read "Convert a number system" "Converts whole numbers between binary, decimal, hexadecimal and other bases." ["value", "from", "to"] r#"{"value":{"type":"string"},"from":{"type":"integer"},"to":{"type":"integer"}}"# "binary hexadecimal decimal octal base convert binaire";
    "random_number" numbers Read "Pick a random number" "A fair random whole number between two limits, for example to roll a die." ["from", "to"] r#"{"from":{"type":"integer"},"to":{"type":"integer"},"count":{"type":"integer","description":"1 to 100"}}"# "random number dice roll coin lottery hasard dé";
    "pick_random" numbers Read "Pick from a list" "Draws one or more entries of a list at random. Entries are separated by commas or lines." ["options"] r#"{"options":{"type":"string"},"count":{"type":"integer"}}"# "choose random pick decide draw winner shuffle choisir tirer";
    "convert_colour" numbers Read "Convert a colour" "Gives a colour as hex, RGB and HSL." ["colour"] r#"{"colour":{"type":"string","description":"Six hex digits after a hash, or r, g, b"}}"# "colour color hex rgb hsl convert couleur";
    // dates
    "world_time" dates Read "Read the time elsewhere" "Current time and date in a city or country, and the difference to here." ["place"] r#"{"place":{"type":"string"}}"# "time city country zone clock now heure ville";
    "convert_time" dates Read "Convert a time between places" "What a time in one place is in another. An empty place means here." ["time"] r#"{"time":{"type":"string","description":"HH:MM or YYYY-MM-DDTHH:MM"},"from":{"type":"string"},"to":{"type":"string"}}"# "time zone convert meeting call abroad fuseau horaire";
    "add_to_date" dates Read "Calculate a date" "The date and weekday some days, weeks or months before or after another date." [] r#"{"from":{"type":"string","description":"YYYY-MM-DD, empty for today"},"days":{"type":"integer"},"weeks":{"type":"integer"},"months":{"type":"integer"}}"# "date days weeks months after before from deadline échéance";
    "week_number" dates Read "Read the week number" "Calendar week and day of the year of a date." [] r#"{"date":{"type":"string","description":"YYYY-MM-DD, empty for today"}}"# "week number calendar year semaine";
    "calculate_age" dates Read "Calculate an age" "Age in years and days, and the days until the next birthday." ["birth_date"] r#"{"birth_date":{"type":"string","description":"YYYY-MM-DD"}}"# "age birthday born old years âge anniversaire";
    "show_month" dates Read "Show a month" "The days of a month as a small calendar." [] r#"{"month":{"type":"string","description":"YYYY-MM, empty for this month"}}"# "month calendar days weekday mois calendrier";
    "moon_phase" dates Read "Read the phase of the moon" "Phase of the moon on a date, calculated without the internet." [] r#"{"date":{"type":"string","description":"YYYY-MM-DD, empty for today"}}"# "moon phase full lune";
    // computer
    "get_battery_details" computer Read "Read battery details" "Charge, state and estimated time left of the battery." [] "{}" "battery charge left time plugged batterie autonomie";
    "get_screen_info" computer Read "Read screen details" "Size and scaling of every connected screen." [] "{}" "screen monitor resolution display size scale écran résolution";
    "get_power_plan" computer Read "Read the power plan" "The power plan Windows is using." [] "{}" "power plan energy performance alimentation";
    "set_power_plan" computer Act "Change the power plan" "Switches Windows between balanced, high performance and power saver, where the computer offers them." ["plan"] r#"{"plan":{"type":"string","enum":["balanced","high_performance","power_saver"]}}"# "power plan performance saver battery energy économie";
    "turn_off_screen" computer Create "Turn the screen off" "Turns the screen off after two seconds. Any key or movement turns it on again." [] "{}" "screen off dark monitor éteindre écran";
    "keep_awake" computer Create "Keep the computer awake" "Stops the computer from sleeping while NEXUS runs, or allows it again." ["on"] r#"{"on":{"type":"boolean"}}"# "awake sleep prevent stay caffeine presentation éveillé veille";
    "list_startup_programs" computer Private "List programs that start with Windows" "Names of the programs registered to start with Windows." [] "{}" "startup autostart boot programs slow démarrage";
    "get_top_programs" computer Read "Find what uses the computer" "The programs that use the most processor time or memory." ["by"] r#"{"by":{"type":"string","enum":["cpu","memory"]}}"# "using most cpu memory slow heavy programs hog ralentit";
    "get_usage_history" computer Read "Read past use of the computer" "Average and highest use of processor and memory in the last hours, as recorded by NEXUS." ["hours"] r#"{"hours":{"type":"integer","description":"1 to 168"}}"# "history usage average peak cpu memory yesterday historique";
    "end_program" computer Danger "End a program" "Ends a program that no longer reacts. Unsaved work in it is lost." ["name"] r#"{"name":{"type":"string"}}"# "kill end force stop frozen hang program bloqué forcer";
    "hibernate_computer" computer Act "Hibernate the computer" "Saves everything to the disk and turns the computer off after three seconds, where Windows allows it." [] "{}" "hibernate sleep off save prolongée";
    "shut_down_later" computer Danger "Shut down later" "Shuts the computer down after some minutes. It can be cancelled until then." ["minutes"] r#"{"minutes":{"type":"integer","description":"1 to 1440"}}"# "shutdown later timer minutes off programmer éteindre";
    "get_recycle_bin" computer Read "Read the Recycle Bin" "Number and size of the items in the Recycle Bin." [] "{}" "recycle bin trash size items corbeille";
    "open_windows_tool" computer Act "Open a Windows tool" "Opens one of the tools that come with Windows." ["tool"] r#"{"tool":{"type":"string","enum":["task_manager","device_manager","disk_cleanup","disk_management","event_viewer","resource_monitor","control_panel","character_map","magnifier","on_screen_keyboard","system_information","services"]}}"# "task manager device disk cleanup control panel tool gestionnaire outil";
    "test_internet" computer Create "Test the internet connection" "Measures how quickly well-known sites answer." [] "{}" "internet connection test slow ping network latency connexion";
    // sound and screen
    "change_volume" sound Create "Make it louder or quieter" "Raises or lowers the volume by some percent." ["by"] r#"{"by":{"type":"integer","description":"For example 10 or -10"}}"# "louder quieter volume up down plus fort moins";
    "get_microphone" sound Read "Read the microphone" "Level of the microphone and whether it is muted." [] "{}" "microphone mic level muted micro";
    "mute_microphone" sound Create "Mute the microphone" "Turns the microphone off or on for all programs." ["muted"] r#"{"muted":{"type":"boolean"}}"# "microphone mic mute unmute call micro couper";
    "set_microphone_level" sound Create "Change the microphone level" "Sets how sensitive the microphone is." ["percent"] r#"{"percent":{"type":"integer","description":"0 to 100"}}"# "microphone mic level gain sensitive louder niveau";
    "change_brightness" screen Create "Make the screen brighter or darker" "Raises or lowers the brightness of the built-in screen by some percent." ["by"] r#"{"by":{"type":"integer","description":"For example 20 or -20"}}"# "brighter darker brightness screen dim plus clair sombre";
    "set_windows_theme" screen Act "Change the Windows theme" "Switches Windows and its programs to light or dark." ["theme"] r#"{"theme":{"type":"string","enum":["light","dark"]}}"# "windows theme dark light mode thème sombre clair";
    "set_wallpaper" screen Act "Change the desktop picture" "Uses a picture from an authorised folder as desktop background." ["path"] r#"{"path":{"type":"string"}}"# "wallpaper background desktop picture fond écran image";
    // window layout
    "minimize_window" windows Act "Minimise a window" "Minimises an open window." ["name"] r#"{"name":{"type":"string","description":"Program name or part of the window title"}}"# "minimise minimize hide window réduire";
    "maximize_window" windows Act "Maximise a window" "Lets an open window fill the screen." ["name"] r#"{"name":{"type":"string"}}"# "maximise maximize full screen window agrandir";
    "restore_window" windows Act "Restore a window" "Gives a minimised or maximised window its normal size." ["name"] r#"{"name":{"type":"string"}}"# "restore window normal size restaurer";
    "snap_window" windows Act "Place a window" "Moves a window to a half, a corner or the middle of the screen." ["name", "side"] r#"{"name":{"type":"string"},"side":{"type":"string","enum":["left","right","top","bottom","top_left","top_right","bottom_left","bottom_right","center"]}}"# "snap move window left right half corner side placer gauche droite";
    "arrange_side_by_side" windows Act "Put two windows side by side" "Places one window on the left half and another on the right half of the screen." ["left", "right"] r#"{"left":{"type":"string"},"right":{"type":"string"}}"# "side by side split screen two windows compare côte";
    "resize_window" windows Act "Resize a window" "Gives a window a size in pixels and centres it." ["name", "width", "height"] r#"{"name":{"type":"string"},"width":{"type":"integer"},"height":{"type":"integer"}}"# "resize window size width height pixels taille";
    "move_window_to_next_screen" windows Act "Move a window to the other screen" "Moves a window to the next connected screen." ["name"] r#"{"name":{"type":"string"}}"# "move window monitor screen second other autre écran";
    "keep_window_on_top" windows Act "Keep a window on top" "Keeps a window above all others, or ends that." ["name", "on"] r#"{"name":{"type":"string"},"on":{"type":"boolean"}}"# "always on top pin window above premier plan";
    "minimize_all_windows" windows Act "Minimise all windows" "Minimises every window." [] "{}" "minimise all windows clear desktop tout réduire";
    "open_task_view" windows Act "Open the task view" "Shows all windows and virtual desktops." [] "{}" "task view overview windows desktops vue";
    "new_virtual_desktop" windows Act "Create a virtual desktop" "Creates a new virtual desktop and switches to it." [] "{}" "virtual desktop new create bureau virtuel";
    "switch_virtual_desktop" windows Act "Switch the virtual desktop" "Goes to the next or previous virtual desktop." ["direction"] r#"{"direction":{"type":"string","enum":["next","previous"]}}"# "virtual desktop next previous switch bureau virtuel";
    "open_quick_settings" windows Act "Open the quick settings" "Opens the quick settings of Windows for Wi-Fi, sound and brightness." [] "{}" "quick settings wifi action center réglages rapides";
    "open_notification_center" windows Act "Open the notifications of Windows" "Shows the notification centre and the calendar of Windows." [] "{}" "notification center windows missed centre";
    "open_clipboard_history" windows Act "Open the clipboard history" "Shows the texts and pictures copied earlier, if Windows keeps them." [] "{}" "clipboard history earlier copied historique presse-papiers";
    "start_screen_snip" windows Act "Cut out a part of the screen" "Starts the Windows tool that copies a chosen part of the screen." [] "{}" "snip screenshot part area crop capture zone";
    // internet
    "search_images" web Act "Search for pictures" "Opens an image search in the browser." ["query"] r#"{"query":{"type":"string"}}"# "images pictures photos search find photos";
    "search_videos" web Act "Search for videos" "Opens a video search on YouTube in the browser." ["query"] r#"{"query":{"type":"string"}}"# "video youtube watch search clip vidéo";
    "search_news" web Act "Search for news" "Opens a news search in the browser." ["query"] r#"{"query":{"type":"string"}}"# "news headlines today search actualités";
    "search_music" web Act "Search for music" "Opens a search on Spotify or YouTube Music in the browser." ["query"] r#"{"query":{"type":"string"},"service":{"type":"string","enum":["spotify","youtube_music"]}}"# "music song play spotify album artist musique chanson";
    "translate_online" web Act "Open a translation" "Opens Google Translate in the browser with a text." ["text", "to"] r#"{"text":{"type":"string"},"to":{"type":"string","description":"Language code such as en, fr, es, sw, ar"}}"# "translate translation language google traduire";
    "get_directions" web Act "Open directions" "Opens a route in Google Maps in the browser." ["to"] r#"{"from":{"type":"string"},"to":{"type":"string"},"by":{"type":"string","enum":["driving","walking","bicycling","transit"]}}"# "directions route way drive walk navigate itinéraire";
    "read_wikipedia" web Create "Read Wikipedia" "Short introduction of a Wikipedia article. The topic is sent to Wikipedia." ["topic"] r#"{"topic":{"type":"string"},"language":{"type":"string","description":"Language code, normally en"}}"# "wikipedia who what is facts encyclopedia qui";
    "define_word" web Create "Look up a word" "Meaning of an English word from a free dictionary. The word is sent to dictionaryapi.dev." ["word"] r#"{"word":{"type":"string"}}"# "define meaning dictionary word definition définition";
    "convert_currency" web Create "Convert money" "Converts between currencies with the rate of the day, from exchangerate-api.com." ["amount", "from", "to"] r#"{"amount":{"type":"number"},"from":{"type":"string","description":"Code such as USD, EUR, JPY"},"to":{"type":"string"}}"# "currency exchange rate dollar euro franc money convert devise change";
    "get_sun_times" web Create "Read sunrise and sunset" "Sunrise, sunset and hours of daylight in a town." [] r#"{"place":{"type":"string"}}"# "sunrise sunset sun daylight dark lever coucher soleil";
    "get_air_quality" web Create "Read the air quality" "Air quality index, fine dust and UV in a town." [] r#"{"place":{"type":"string"}}"# "air quality pollution uv dust smog qualité pollution";
    "get_holidays" web Create "List public holidays" "Coming public holidays of a country." ["country"] r#"{"country":{"type":"string","description":"Two letters such as FR, US, ZA"}}"# "holiday public bank day off country férié jours";
    "check_website" web Act "Check a website" "Tells whether a public website answers, and how quickly." ["url"] r#"{"url":{"type":"string"}}"# "website down up online check site works panne";
    "read_news_feed" web Act "Read a news feed" "Latest headlines of an RSS or Atom feed." ["url"] r#"{"url":{"type":"string"}}"# "rss feed atom headlines news blog flux";
    // clipboard
    "add_to_clipboard" clipboard Create "Add to the clipboard" "Adds text below what is already on the clipboard." ["text"] r#"{"text":{"type":"string"}}"# "clipboard append add copied ajouter";
    "clear_clipboard" clipboard Create "Empty the clipboard" "Removes what is on the clipboard, for example a password." [] "{}" "clipboard clear empty delete password vider";
    "clean_clipboard" clipboard Private "Tidy up the copied text" "Removes formatting, extra spaces and empty lines from the text on the clipboard." [] "{}" "clipboard clean plain text formatting nettoyer";
    "save_clipboard_as_note" clipboard Private "Save the copied text as a note" "Creates a note from the text on the clipboard." [] r#"{"title":{"type":"string"}}"# "clipboard note save copied enregistrer";
    // files
    "get_file_info" files Private "Read file details" "Size, type and dates of a file or folder inside an authorised folder." ["path"] r#"{"path":{"type":"string"}}"# "file size date properties details propriétés";
    "measure_folder" files Private "Measure a folder" "Size of a folder, its number of files, and its largest subfolders." ["path"] r#"{"path":{"type":"string"}}"# "folder size big space files count taille dossier";
    "count_files" files Private "Count files by type" "How many files of each type a folder contains, and their size." ["path"] r#"{"path":{"type":"string"}}"# "count files types extension how many combien";
    "find_duplicate_files" files Private "Find duplicate files" "Files with exactly the same content in the authorised folders." [] "{}" "duplicate files same copies space doublons";
    "find_files_by_type" files Private "Find files of a type" "Files with an ending such as pdf or jpg in the authorised folders, newest first." ["type"] r#"{"type":{"type":"string","description":"pdf, jpg, docx, ..."}}"# "find files type pdf images photos documents extension";
    "find_old_files" files Private "Find old files" "Files that have not changed for a long time, the largest first." ["months"] r#"{"months":{"type":"integer","description":"1 to 240"}}"# "old files unused archive clean anciens";
    "find_empty_folders" files Private "Find empty folders" "Folders without any content in the authorised folders." [] "{}" "empty folders clean vides dossiers";
    "search_in_file" files Private "Search in a file" "Lines of a text file that contain some words." ["path", "words"] r#"{"path":{"type":"string"},"words":{"type":"string"}}"# "search inside file lines grep contains chercher";
    "read_table" files Private "Read a table" "Columns, number of rows and first rows of a CSV file." ["path"] r#"{"path":{"type":"string"},"rows":{"type":"integer","description":"1 to 100, normally 10"}}"# "csv table columns rows data spreadsheet tableau";
    "compare_files" files Private "Compare two files" "Lines that differ between two text files." ["first", "second"] r#"{"first":{"type":"string"},"second":{"type":"string"}}"# "compare files difference versions comparer";
    "hash_file" files Private "Calculate the checksum of a file" "SHA-256 checksum, to check a download." ["path"] r#"{"path":{"type":"string"}}"# "checksum hash sha256 verify download somme";
    "add_to_document" files Act "Add to a document" "Adds text to the end of a document in the folder Documents, NEXUS." ["name", "text"] r#"{"name":{"type":"string"},"text":{"type":"string"}}"# "append document add text continue ajouter";
    "back_up_file" files Act "Copy a file as a backup" "Makes a copy beside the file with today's date in its name." ["path"] r#"{"path":{"type":"string"}}"# "backup copy safe version sauvegarde";
    "compress_files" files Act "Compress to a ZIP" "Packs a file or folder into a ZIP beside it. Nothing is overwritten." ["path"] r#"{"path":{"type":"string"}}"# "zip compress archive pack compresser";
    "extract_archive" files Act "Unpack a ZIP" "Unpacks a ZIP into a new folder beside it. Programs inside are not started." ["path"] r#"{"path":{"type":"string"}}"# "unzip extract archive unpack décompresser";
    "organise_folder" files Danger "Sort a folder" "Moves the files of a folder into subfolders for pictures, documents, music and so on. Nothing is deleted or overwritten." ["path"] r#"{"path":{"type":"string"}}"# "organise sort tidy folder downloads files ranger trier";
    "show_file_in_folder" files Act "Show a file in its folder" "Opens Explorer with the file selected." ["path"] r#"{"path":{"type":"string"}}"# "show locate explorer reveal file emplacement";
    // notes and tasks
    "edit_note" notes Create "Change a note" "Gives a note a new title or text." ["id"] r#"{"id":{"type":"integer"},"title":{"type":"string"},"body":{"type":"string"}}"# "note change edit update rename modifier";
    "create_tasks" tasks Create "Create several tasks" "Adds one task for every line of a text." ["lines"] r#"{"lines":{"type":"string"}}"# "tasks several list plan add steps plusieurs tâches";
    "rename_task" tasks Create "Rename a task" "Gives a task a new title." ["id", "title"] r#"{"id":{"type":"integer"},"title":{"type":"string"}}"# "task rename title change renommer";
    "schedule_task" tasks Create "Give a task a time" "Sets or removes the time of a task." ["id"] r#"{"id":{"type":"integer"},"due":{"type":"string","description":"YYYY-MM-DDTHH:MM, empty to remove"}}"# "task due time postpone move deadline reporter échéance";
    "start_task" tasks Create "Start a task" "Marks a task as being worked on." ["id"] r#"{"id":{"type":"integer"}}"# "task start begin working commencer";
    "list_due_tasks" tasks Read "List what is due" "Open tasks that are late or due today." [] "{}" "due overdue late today tasks retard aujourd'hui";
    "search_tasks" tasks Read "Search tasks" "Tasks whose title or details contain some words." ["words"] r#"{"words":{"type":"string"}}"# "find task search chercher tâche";
    "summarise_tasks" tasks Read "Summarise the tasks" "How many tasks are open, late and done this week." [] "{}" "progress done open tasks summary week bilan avancement";
    "clear_finished_tasks" tasks Danger "Delete finished tasks" "Permanently deletes all completed and cancelled tasks." [] "{}" "clear delete finished completed tasks nettoyer terminées";
    "snooze_reminder" tasks Create "Move a reminder" "Moves a reminder by some minutes from now." ["id", "minutes"] r#"{"id":{"type":"integer"},"minutes":{"type":"integer","description":"1 to 10080"}}"# "snooze later reminder postpone reporter rappel";
    "stop_focus_session" tasks Create "End the focus session" "Ends the running focus session early." [] "{}" "stop end focus pomodoro arrêter concentration";
    // prompts, memory, conversations
    "list_saved_prompts" memory Read "List saved prompts" "Titles of the user's saved prompts." [] "{}" "saved prompts templates list modèles";
    "save_prompt" memory Create "Save a prompt" "Keeps a prompt for later use. It then appears after a slash in the message field." ["title", "prompt"] r#"{"title":{"type":"string"},"prompt":{"type":"string"}}"# "save prompt template reuse enregistrer";
    "list_remembered_facts" memory Private "List remembered facts" "Everything NEXUS was asked to remember." [] "{}" "remember memory know about me facts mémoire";
    "list_saved_messages" memory Private "List saved messages" "Messages the user marked with a star." [] "{}" "saved starred messages favourites favoris";
    "get_usage_insights" memory Private "Read how NEXUS is used" "Messages, days in a row, words, focus time and most used models." [] "{}" "insights statistics usage streak how often utilisation";
    "list_conversations" conversations Private "List conversations" "The latest conversations with their ids." [] "{}" "conversations chats list recent discussions";
    "rename_conversation" conversations Create "Rename a conversation" "Gives a conversation a new title." ["id", "title"] r#"{"id":{"type":"integer"},"title":{"type":"string"}}"# "rename conversation chat title renommer";
    "pin_conversation" conversations Create "Pin a conversation" "Keeps a conversation at the top of the list, or ends that." ["id", "pinned"] r#"{"id":{"type":"integer"},"pinned":{"type":"boolean"}}"# "pin conversation top favourite épingler";
    "move_conversation" conversations Create "Move a conversation to a folder" "Sorts a conversation into a folder of the list. An empty name removes it from its folder." ["id"] r#"{"id":{"type":"integer"},"folder":{"type":"string"}}"# "folder conversation organise sort move classer";
    "delete_conversation" conversations Danger "Delete a conversation" "Permanently deletes a conversation and its messages." ["id"] r#"{"id":{"type":"integer"}}"# "delete conversation remove chat supprimer";
    "save_conversation_as_note" conversations Create "Save a conversation as a note" "Copies all messages of a conversation into a new note." ["id"] r#"{"id":{"type":"integer"}}"# "conversation note save copy archive enregistrer";
    // NEXUS itself
    "open_nexus_settings" nexus Create "Open the NEXUS settings" "Opens one page of the settings of NEXUS." ["page"] r#"{"page":{"type":"string","enum":["general","providers","local","appearance","cards","accessibility","voice","plugins","privacy","monitor","shortcuts","updates","about"]}}"# "nexus settings options voice models appearance réglages";
    "open_nexus_view" nexus Create "Open a tool of NEXUS" "Opens one of the views of NEXUS." ["view"] r#"{"view":{"type":"string","enum":["tasks","reminders","notes","prompts","workflows","documents","saved","calendar","setup","briefing","focus","insights","health","cheatSheet","help","cards","processes","disks","network","battery","logs"]}}"# "open show view notes calendar briefing insights shortcuts help ouvrir";
    "set_nexus_size" nexus Create "Change the size of NEXUS" "Sets the zoom, the text size or the icon size of NEXUS in percent." [] r#"{"zoom":{"type":"integer","description":"50 to 300"},"text":{"type":"integer","description":"80 to 200"},"icons":{"type":"integer","description":"80 to 160"}}"# "zoom bigger smaller text size icons larger taille agrandir texte";
    "show_or_hide_card" nexus Create "Show or hide a card" "Shows or hides one card of the NEXUS screens." ["card", "visible"] r#"{"card":{"type":"string","enum":["hero","feed","cpu","memory","storage","battery","timeline","monitor","quick","recent","reminders","notes","healthCard","assistantSide","core","stats","saved","gauges","live","history","info","hardware","logs","programs","drives","activitySide","feedL","logsL","kinds"]},"visible":{"type":"boolean"}}"# "card hide show dashboard remove panel carte masquer afficher";
    "set_reading_aloud" nexus Create "Turn reading aloud on or off" "Lets NEXUS speak its replies, or keeps it silent, and sets the speed. Only when the user asks to turn the voice on or off or to change its speed, not when they ask for a language." [] r#"{"on":{"type":"boolean"},"speed_percent":{"type":"integer","description":"50 to 200"}}"# "voice speak read aloud silent speed faster slower voix parler";
    "set_answer_style" nexus Create "Change how NEXUS answers" "Chooses the style of all following answers." ["style"] r#"{"style":{"type":"string","enum":["balanced","concise","friendly","professional","teacher","creative"]}}"# "style tone short friendly professional answers ton réponses";
    "set_nexus_language" nexus Create "Change the language of NEXUS" "Switches the menus and buttons of the program to another of more than 200 languages. Only when the user asks for the menus or the interface. Never when they want to be answered or spoken to in a language: then just answer in it." ["language"] r#"{"language":{"type":"string","description":"Name of the language in English, or its code"}}"# "language english french interface langue français anglais";
    "set_accessibility" nexus Create "Change an accessibility setting" "Turns one of the accessibility helps of NEXUS on or off." ["option", "on"] r#"{"option":{"type":"string","enum":["high_contrast","large_buttons","plain_surfaces","underline_links","strong_focus","reduce_motion","flash_for_alerts"]},"on":{"type":"boolean"}}"# "accessibility contrast motion buttons focus contraste accessibilité";
    "set_nexus_notifications" nexus Create "Turn NEXUS notifications on or off" "Decides whether NEXUS shows Windows notifications and plays its quiet sounds." [] r#"{"notifications":{"type":"boolean"},"sounds":{"type":"boolean"}}"# "notifications sounds quiet mute nexus silence";
    "set_weather_town" nexus Create "Set the town for the weather" "The town used for the weather in the briefing. Its name is sent to Open-Meteo." ["town"] r#"{"town":{"type":"string"}}"# "weather town city home place ville météo";
    "stop_speaking" nexus Create "Stop speaking" "Silences the voice of NEXUS at once." [] "{}" "stop quiet silence voice speaking tais";
    "check_for_updates" nexus Create "Check for a new NEXUS" "Asks GitHub whether a newer version of NEXUS exists." [] "{}" "update new version nexus latest mise à jour";
    "get_nexus_info" nexus Read "Read about NEXUS" "Version, number of actions and shortcuts, and the most important settings of NEXUS." [] "{}" "nexus version about can do features aide";
    "list_ai_models" nexus Read "List AI models" "The connected providers and the models known on this computer." [] "{}" "models ai providers available list gemini claude modèles";
}

/// Actions for which NEXUS itself contacts a service on the internet.
pub const ONLINE: &[&str] = &["read_web_page", "get_weather", "read_wikipedia", "define_word", "convert_currency", "get_sun_times", "get_air_quality", "get_holidays", "check_website", "read_news_feed", "test_internet", "check_for_updates"];

fn random(max: u64) -> Result<u64> {
    use windows::Win32::Security::Cryptography::{BCryptGenRandom, BCRYPT_USE_SYSTEM_PREFERRED_RNG};
    let limit = u64::MAX - u64::MAX % max.max(1);
    loop {
        let mut b = [0u8; 8];
        unsafe { BCryptGenRandom(None, &mut b, BCRYPT_USE_SYSTEM_PREFERRED_RNG) }.ok()?;
        let v = u64::from_le_bytes(b);
        if v < limit {
            return Ok(v % max.max(1));
        }
    }
}
fn draw(options: &str, count: i64) -> Result<String> {
    let mut l: Vec<&str> = options.split(if options.contains('\n') { '\n' } else { ',' }).map(str::trim).filter(|x| !x.is_empty()).collect();
    if l.is_empty() {
        return Err(Error::invalid("The list is empty."));
    }
    let mut out = vec![];
    for _ in 0..count.clamp(1, 100) {
        if l.is_empty() {
            break;
        }
        out.push(l.swap_remove(random(l.len() as u64)? as usize));
    }
    Ok(out.join("\n"))
}

fn qr(text: &str) -> Result<String> {
    let c = qrcode::QrCode::new(text.as_bytes()).map_err(|_| Error::invalid("That text is too long for a QR code."))?;
    Ok(c.render::<qrcode::render::svg::Color>().min_dimensions(480, 480).build())
}

/// Every file below a folder, without following links.
fn files_in(d: &Path) -> Vec<(PathBuf, u64)> {
    let mut v = vec![];
    knowledge::walk(d, &CancellationToken::new(), |p, m| {
        v.push((p.to_path_buf(), m.len()));
        v.len() < 200_000
    });
    v
}
fn mb(b: u64) -> String {
    if b >= 1_000_000_000 { format!("{:.2} GB", b as f64 / 1e9) } else if b >= 100_000 { format!("{:.1} MB", b as f64 / 1e6) } else { format!("{} KB", b.div_ceil(1000)) }
}
fn all_files(st: &AppState) -> Result<Vec<PathBuf>> {
    Ok(knowledge::folders(st)?.into_iter().map(|f| PathBuf::from(f.path)).collect())
}
fn text_of(p: &Path) -> Result<String> {
    let m = std::fs::metadata(p)?;
    if m.len() > 20_000_000 {
        return Err(Error::invalid("That file is too large to read."));
    }
    documents::extract_text(p)
}
fn sha(p: &Path) -> Result<String> {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    let mut f = std::fs::File::open(p)?;
    let mut b = vec![0u8; 1 << 20];
    loop {
        let n = std::io::Read::read(&mut f, &mut b)?;
        if n == 0 {
            break;
        }
        h.update(&b[..n]);
    }
    Ok(h.finalize().iter().map(|x| format!("{x:02x}")).collect())
}
/// Same size first, because only those can be equal and reading every file would take long.
fn duplicates(roots: Vec<PathBuf>) -> Result<String> {
    let mut by: HashMap<u64, Vec<PathBuf>> = HashMap::new();
    for r in roots {
        for (p, n) in files_in(&r) {
            if n > 1000 {
                by.entry(n).or_default().push(p);
            }
        }
    }
    let mut out: Vec<(u64, Vec<PathBuf>)> = vec![];
    let mut read = 0u64;
    let mut groups: Vec<_> = by.into_iter().filter(|g| g.1.len() > 1).collect();
    groups.sort_by_key(|g| std::cmp::Reverse(g.0));
    for (n, l) in groups {
        read += n * l.len() as u64;
        // About ten seconds of reading.
        if read > 5_000_000_000 {
            continue;
        }
        let mut same: HashMap<String, Vec<PathBuf>> = HashMap::new();
        for p in l {
            if let Ok(h) = sha(&p) {
                same.entry(h).or_default().push(p);
            }
        }
        out.extend(same.into_values().filter(|s| s.len() > 1).map(|s| (n, s)));
    }
    if out.is_empty() {
        return Ok("There are no duplicate files.".into());
    }
    let waste: u64 = out.iter().map(|x| x.0 * (x.1.len() as u64 - 1)).sum();
    Ok(format!("{} groups of equal files. The copies use {}.\n\n{}", out.len(), mb(waste), out.iter().take(25).map(|(n, l)| format!("{} each:\n{}", mb(*n), l.iter().map(|p| format!("  {}", p.display())).collect::<Vec<_>>().join("\n"))).collect::<Vec<_>>().join("\n")))
}
/// A name beside `p` that does not exist yet.
fn free_name(p: &Path, stem: &str, ext: &str) -> Result<PathBuf> {
    let dir = p.parent().ok_or_else(|| Error::invalid("That path cannot be used."))?;
    (1..500).map(|i| dir.join(format!("{stem}{}{ext}", if i == 1 { String::new() } else { format!(" ({i})") }))).find(|x| !x.exists()).ok_or_else(|| Error::Other("Too many files with that name.".into()))
}
fn compress(src: &Path) -> Result<PathBuf> {
    use std::io::Write;
    let name = src.file_name().map(|n| n.to_string_lossy().to_string()).ok_or_else(|| Error::invalid("That path cannot be used."))?;
    let list = if src.is_dir() { files_in(src) } else { vec![(src.to_path_buf(), std::fs::metadata(src)?.len())] };
    if list.iter().map(|x| x.1).sum::<u64>() > 4_000_000_000 {
        return Err(Error::invalid("More than 4 GB cannot be compressed here."));
    }
    let to = free_name(src, src.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or(name).as_str(), ".zip")?;
    let mut z = zip::ZipWriter::new(std::fs::OpenOptions::new().write(true).create_new(true).open(&to)?);
    let o = zip::write::SimpleFileOptions::default().large_file(true);
    let base = src.parent().unwrap_or(src);
    let bad = |e: zip::result::ZipError| Error::Other(e.to_string());
    for (p, _) in &list {
        let rel = p.strip_prefix(base).unwrap_or(p).to_string_lossy().replace('\\', "/");
        z.start_file(rel, o).map_err(bad)?;
        std::io::copy(&mut std::fs::File::open(p)?, &mut z)?;
    }
    z.finish().map_err(bad)?.flush()?;
    Ok(to)
}
/// Unpacks into a new folder. Entries that point outside of it are refused, and so is an archive that grows beyond reason.
fn extract(src: &Path) -> Result<(PathBuf, usize)> {
    let bad = |_| Error::invalid("That is not a readable ZIP file.");
    let mut z = zip::ZipArchive::new(std::fs::File::open(src)?).map_err(bad)?;
    if z.len() > 20_000 {
        return Err(Error::invalid("That archive contains too many files."));
    }
    let dir = free_name(src, &src.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default(), "")?;
    std::fs::create_dir(&dir)?;
    let (mut n, mut left) = (0, 4_000_000_000u64);
    for i in 0..z.len() {
        let e = z.by_index(i).map_err(bad)?;
        let Some(rel) = e.enclosed_name() else { return Err(Error::Denied("That archive tries to write outside its folder. Nothing more was unpacked.".into())) };
        let to = dir.join(rel);
        if e.is_dir() {
            std::fs::create_dir_all(&to)?;
            continue;
        }
        if let Some(p) = to.parent() {
            std::fs::create_dir_all(p)?;
        }
        let mut f = std::fs::OpenOptions::new().write(true).create_new(true).open(&to)?;
        let done = std::io::copy(&mut std::io::Read::take(e, left + 1), &mut f)?;
        if done > left {
            return Err(Error::invalid("That archive unpacks to more than 4 GB, so NEXUS stopped."));
        }
        left -= done;
        n += 1;
    }
    Ok((dir, n))
}
const KINDS: &[(&str, &[&str])] = &[
    ("Pictures", &["jpg", "jpeg", "png", "gif", "webp", "bmp", "svg", "heic", "tif", "tiff", "ico"]), ("Documents", &["pdf", "doc", "docx", "txt", "md", "rtf", "odt", "epub"]),
    ("Tables", &["xls", "xlsx", "csv", "ods"]), ("Presentations", &["ppt", "pptx", "odp"]), ("Music", &["mp3", "wav", "flac", "m4a", "ogg", "aac", "wma"]), ("Videos", &["mp4", "mkv", "mov", "avi", "webm", "wmv"]),
    ("Archives", &["zip", "rar", "7z", "tar", "gz", "iso"]), ("Programs", &["exe", "msi", "msix", "bat", "cmd", "ps1"]), ("Code", &["js", "ts", "py", "rs", "java", "c", "cpp", "h", "cs", "html", "css", "json", "xml", "yml", "yaml", "sql", "ipynb"]),
];
fn organise(d: &Path) -> Result<String> {
    let mut n: HashMap<&str, usize> = HashMap::new();
    let mut kept = 0;
    for e in std::fs::read_dir(d)?.flatten() {
        let p = e.path();
        // Hidden files, shortcuts and unfinished downloads stay where they are.
        let name = e.file_name().to_string_lossy().to_string();
        let ext = documents::ext(&p);
        if !e.file_type().is_ok_and(|t| t.is_file()) || name.starts_with(['.', '~']) || matches!(ext.as_str(), "lnk" | "url" | "ini" | "tmp" | "crdownload" | "part" | "") {
            continue;
        }
        let kind = KINDS.iter().find(|k| k.1.contains(&ext.as_str())).map_or("Other", |k| k.0);
        let to = d.join(kind);
        std::fs::create_dir_all(&to)?;
        if to.join(&name).exists() || std::fs::rename(&p, to.join(&name)).is_err() {
            kept += 1;
        } else {
            *n.entry(kind).or_default() += 1;
        }
    }
    if n.is_empty() {
        return Ok("There was nothing to sort.".into());
    }
    let mut l: Vec<_> = n.into_iter().collect();
    l.sort_by_key(|x| std::cmp::Reverse(x.1));
    Ok(format!("Sorted: {}.{}", l.iter().map(|(k, c)| format!("{c} to {k}")).collect::<Vec<_>>().join(", "), if kept > 0 { format!(" {kept} files stayed, because their name was taken or they are open.") } else { String::new() }))
}
/// One line of CSV, with quoted fields.
fn csv_line(l: &str, sep: char) -> Vec<String> {
    let (mut out, mut cur, mut quoted) = (vec![], String::new(), false);
    let mut c = l.chars().peekable();
    while let Some(x) = c.next() {
        match x {
            '"' if quoted && c.peek() == Some(&'"') => { cur.push('"'); c.next(); }
            '"' => quoted = !quoted,
            x if x == sep && !quoted => out.push(std::mem::take(&mut cur)),
            x => cur.push(x),
        }
    }
    out.push(cur);
    out
}
fn table(t: &str, rows: usize) -> Result<String> {
    let l: Vec<&str> = t.lines().filter(|l| !l.trim().is_empty()).collect();
    let head = l.first().ok_or_else(|| Error::invalid("That file is empty."))?;
    let sep = [',', ';', '\t', '|'].into_iter().max_by_key(|s| head.matches(*s).count()).unwrap_or(',');
    let row = |l: &str| format!("| {} |", csv_line(l, sep).iter().map(|c| clip(c.trim(), 60).replace('|', "/")).collect::<Vec<_>>().join(" | "));
    let n = csv_line(head, sep).len();
    Ok(format!("{} rows, {n} columns\n\n{}\n|{}\n{}", l.len() - 1, row(head), "---|".repeat(n), l.iter().skip(1).take(rows).map(|l| row(l)).collect::<Vec<_>>().join("\n")))
}

fn search_url(base: &str, q: &[(&str, &str)]) -> Result<String> {
    reqwest::Url::parse_with_params(base, q).map(|u| u.to_string()).map_err(|_| Error::invalid("That search is not valid."))
}

pub async fn run(app: &AppHandle, name: &str, a: &Value) -> Result<String> {
    let st = app.state::<AppState>();
    let raw = |k: &str| a[k].as_str().unwrap_or("");
    let s = |k: &str| raw(k).trim().to_string();
    let f = |k: &str| a[k].as_f64().unwrap_or(0.0);
    let changed = |what: &str| app.emit("changed", what);
    let save = |c: Settings| crate::apply_settings(app, c);
    let or_none = |l: Vec<String>, none: &str| if l.is_empty() { none.to_string() } else { l.join("\n") };
    let town = || Some(s("place")).filter(|p| !p.is_empty()).unwrap_or_else(|| st.cfg().weather_place);
    Ok(match name {
        // text
        "count_words" => texts::count(raw("text")),
        "change_case" => texts::change_case(raw("text"), raw("style"))?,
        "sort_lines" => texts::sort_lines(raw("text"), a["descending"] == true),
        "remove_duplicate_lines" => texts::unique_lines(raw("text")),
        "replace_text" => {
            let n = raw("text").matches(raw("find")).count();
            format!("{}\n\n[{n} replaced]", raw("text").replace(raw("find"), raw("replace")))
        }
        "extract_emails" => or_none(texts::emails(raw("text")), "There are no email addresses in that text."),
        "extract_links" => or_none(texts::links(raw("text")), "There are no links in that text."),
        "extract_numbers" => {
            let n = texts::numbers(raw("text"));
            if n.is_empty() { "There are no numbers in that text.".into() } else { format!("{}\nSum: {}", n.iter().map(f64::to_string).collect::<Vec<_>>().join(", "), n.iter().sum::<f64>()) }
        }
        "clean_text" => texts::clean(raw("text")),
        "compare_texts" => texts::compare(raw("first"), raw("second"))?,
        "encode_text" => texts::encode(raw("text"), raw("format"))?,
        "decode_text" => texts::decode(raw("text"), raw("format"))?,
        "hash_text" => texts::hash(raw("text").as_bytes()),
        "format_json" => serde_json::from_str::<Value>(raw("text")).map_err(|e| Error::invalid(format!("This is not valid JSON: {e}"))).and_then(|v| Ok(serde_json::to_string_pretty(&v)?))?,
        "create_qr_code" => {
            let svg = qr(&s("text"))?;
            let dir = app.path().picture_dir()?.join("NEXUS");
            std::fs::create_dir_all(&dir)?;
            let p = dir.join(format!("QR code {}.svg", chrono::Local::now().format("%Y-%m-%d %H-%M-%S")));
            std::fs::write(&p, svg)?;
            tools::shell_open(&p.to_string_lossy())?;
            format!("Saved {}", p.display())
        }
        // numbers
        "calculate_percentage" => texts::percentage(raw("kind"), f("a"), f("b"))?,
        "split_bill" => texts::split_bill(f("total"), int(a, "people"), f("tip_percent"))?,
        "loan_payment" => texts::loan(f("amount"), f("yearly_rate"), int(a, "months"))?,
        "savings_growth" => texts::savings(f("start"), f("monthly"), f("yearly_rate"), int(a, "years"))?,
        "summarize_numbers" => texts::statistics(raw("numbers"))?,
        "convert_number_base" => texts::number_base(raw("value"), int(a, "from"), int(a, "to"))?,
        "random_number" => {
            let (lo, hi) = (int(a, "from").min(int(a, "to")), int(a, "from").max(int(a, "to")));
            let span = hi.checked_sub(lo).and_then(|x| x.checked_add(1)).ok_or_else(|| Error::invalid("These limits are too far apart."))? as u64;
            (0..a["count"].as_i64().unwrap_or(1).clamp(1, 100)).map(|_| random(span).map(|r| (lo + r as i64).to_string())).collect::<Result<Vec<_>>>()?.join(", ")
        }
        "pick_random" => draw(raw("options"), a["count"].as_i64().unwrap_or(1))?,
        "convert_colour" => texts::colour(raw("colour"))?,
        // dates
        "world_time" => texts::world_time(raw("place"))?,
        "convert_time" => texts::convert_time(raw("time"), raw("from"), raw("to"))?,
        "add_to_date" => texts::add_to_date(raw("from"), int(a, "days"), int(a, "weeks"), int(a, "months"))?,
        "week_number" => texts::week(raw("date"))?,
        "calculate_age" => texts::age(raw("birth_date"))?,
        "show_month" => texts::month(raw("month"))?,
        "moon_phase" => texts::moon(raw("date"))?,
        // computer
        "get_battery_details" => match monitor::battery() {
            None => "This computer has no battery.".into(),
            Some(b) => format!("Charge: {:.0}%\nState: {}{}", b.percent, monitor::battery_label(&b), b.seconds_left.map_or(String::new(), |s| format!("\nTime left: about {}h {:02}m", s / 3600, s % 3600 / 60))),
        },
        "get_screen_info" => or_none(desktop::screens(), "No screen is connected."),
        "get_power_plan" => format!("The power plan is {}.", desktop::power_plan()?),
        "set_power_plan" => {
            desktop::set_power_plan(raw("plan"))?;
            format!("The power plan is now {}.", desktop::power_plan()?)
        }
        "turn_off_screen" => {
            desktop::screen_off()?;
            "The screen turns off in two seconds.".into()
        }
        "keep_awake" => {
            desktop::keep_awake(a["on"] == true);
            if a["on"] == true { "The computer stays awake while NEXUS runs." } else { "The computer may sleep again." }.into()
        }
        "list_startup_programs" => or_none(desktop::startup_programs(), "Nothing starts with Windows."),
        "get_top_programs" => {
            let mut p = blocking(monitor::processes).await?;
            if raw("by") == "cpu" {
                p.sort_by(|x, y| y.cpu.total_cmp(&x.cpu));
            }
            p.iter().take(10).map(|p| format!("{}: processor {:.1}%, memory {} MB", p.name, p.cpu, p.mem / 1_048_576)).collect::<Vec<_>>().join("\n")
        }
        "get_usage_history" => {
            let h = int(a, "hours").clamp(1, 168);
            let p = monitor::history(&st, h * 60, 200)?;
            if p.is_empty() {
                return Ok("Nothing was recorded in that time.".into());
            }
            let of = |g: fn(&monitor::Point) -> f64| { let v: Vec<f64> = p.iter().map(g).collect(); (v.iter().sum::<f64>() / v.len() as f64, v.iter().copied().fold(0.0, f64::max)) };
            let (c, m) = (of(|p| p.cpu), of(|p| p.mem));
            format!("Last {h} hours, while NEXUS was running:\nProcessor: {:.0}% on average, {:.0}% at most\nMemory: {:.0}% on average, {:.0}% at most", c.0, c.1, m.0, m.1)
        }
        "end_program" => format!("Ended {}.", desktop::end_program(&s("name"))?),
        "hibernate_computer" => {
            desktop::sleep(true)?;
            "The computer hibernates in three seconds.".into()
        }
        "shut_down_later" => {
            let m = int(a, "minutes");
            if !(1..=1440).contains(&m) {
                return Err(Error::invalid("Choose between 1 and 1440 minutes."));
            }
            blocking(move || desktop::power_off_in(m)).await?;
            format!("The computer shuts down in {m} minutes. This can still be cancelled.")
        }
        "get_recycle_bin" => {
            let (n, b) = desktop::recycle_bin()?;
            if n == 0 { "The Recycle Bin is empty.".into() } else { format!("{n} items, {}", mb(b.max(0) as u64)) }
        }
        "open_windows_tool" => {
            let exe = match raw("tool") {
                "task_manager" => "taskmgr.exe", "device_manager" => "devmgmt.msc", "disk_cleanup" => "cleanmgr.exe", "disk_management" => "diskmgmt.msc", "event_viewer" => "eventvwr.msc", "resource_monitor" => "resmon.exe",
                "control_panel" => "control.exe", "character_map" => "charmap.exe", "magnifier" => "magnify.exe", "on_screen_keyboard" => "osk.exe", "system_information" => "msinfo32.exe", "services" => "services.msc",
                _ => return Err(Error::invalid("Unknown tool.")),
            };
            let p = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into())).join("System32").join(exe);
            tools::shell_open(&p.to_string_lossy())?;
            "The tool is open.".into()
        }
        "test_internet" => web::latency(&st).await?,
        // sound and screen
        "change_volume" => {
            desktop::set_volume(i64::from(desktop::volume()?.0) + int(a, "by").clamp(-100, 100))?;
            format!("Volume {}%", desktop::volume()?.0)
        }
        "get_microphone" => {
            let (v, m) = desktop::microphone()?;
            format!("Microphone level {v}%{}", if m { ", muted" } else { "" })
        }
        "mute_microphone" => {
            desktop::set_microphone(None, Some(a["muted"] == true))?;
            if a["muted"] == true { "The microphone is off for all programs." } else { "The microphone is on." }.into()
        }
        "set_microphone_level" => {
            desktop::set_microphone(Some(int(a, "percent")), None)?;
            format!("Microphone level {}%", desktop::microphone()?.0)
        }
        "change_brightness" => {
            let v = (i64::from(desktop::brightness()?) + int(a, "by").clamp(-100, 100)).clamp(5, 100);
            desktop::set_brightness(v)?;
            format!("Brightness {v}%")
        }
        "set_windows_theme" => {
            let light = raw("theme") == "light";
            blocking(move || desktop::set_windows_theme(light)).await?;
            format!("Windows is now {}.", raw("theme"))
        }
        "set_wallpaper" => {
            let p = knowledge::authorize(&st, &s("path"))?;
            if !["jpg", "jpeg", "png", "bmp"].contains(&documents::ext(&p).as_str()) {
                return Err(Error::invalid("Choose a JPG, PNG or BMP picture."));
            }
            desktop::set_wallpaper(&p)?;
            "The desktop picture has changed.".into()
        }
        // windows
        "minimize_window" => format!("Minimised “{}”.", desktop::show(&s("name"), "minimize")?),
        "maximize_window" => format!("Maximised “{}”.", desktop::show(&s("name"), "maximize")?),
        "restore_window" => format!("Restored “{}”.", desktop::show(&s("name"), "restore")?),
        "snap_window" => format!("Moved “{}”.", desktop::snap(&s("name"), raw("side"))?),
        "arrange_side_by_side" => format!("“{}” is on the right, “{}” on the left.", desktop::snap(&s("right"), "right")?, desktop::snap(&s("left"), "left")?),
        "resize_window" => format!("Resized “{}”.", desktop::resize(&s("name"), int(a, "width"), int(a, "height"))?),
        "move_window_to_next_screen" => format!("Moved “{}”.", desktop::next_monitor(&s("name"))?),
        "keep_window_on_top" => {
            let t = desktop::keep_on_top(&s("name"), a["on"] == true)?;
            if a["on"] == true { format!("“{t}” stays on top.") } else { format!("“{t}” no longer stays on top.") }
        }
        "minimize_all_windows" | "open_task_view" | "new_virtual_desktop" | "open_quick_settings" | "open_notification_center" | "open_clipboard_history" | "start_screen_snip" | "switch_virtual_desktop" => {
            desktop::windows_keys(match name {
                "minimize_all_windows" => "minimize_all", "open_task_view" => "task_view", "new_virtual_desktop" => "new_desktop", "open_quick_settings" => "quick_settings",
                "open_notification_center" => "notifications", "open_clipboard_history" => "clipboard_history", "start_screen_snip" => "snip",
                _ => if raw("direction") == "previous" { "previous_desktop" } else { "next_desktop" },
            })?;
            "Done.".into()
        }
        // internet, in the browser
        "search_images" | "search_news" | "search_videos" | "search_music" | "translate_online" | "get_directions" => {
            let q = s("query");
            let u = match name {
                "search_images" => search_url("https://www.google.com/search", &[("udm", "2"), ("q", &q)]),
                "search_news" => search_url("https://news.google.com/search", &[("q", &q)]),
                "search_videos" => search_url("https://www.youtube.com/results", &[("search_query", &q)]),
                "search_music" if raw("service") == "youtube_music" => search_url("https://music.youtube.com/search", &[("q", &q)]),
                "search_music" => {
                    let mut u = reqwest::Url::parse("https://open.spotify.com/search/").map_err(|_| Error::invalid("That search is not valid."))?;
                    u.path_segments_mut().map_err(|()| Error::invalid("That search is not valid."))?.pop_if_empty().push(&q);
                    Ok(u.to_string())
                }
                "translate_online" => search_url("https://translate.google.com/", &[("sl", "auto"), ("tl", &s("to")), ("text", &clip(raw("text"), 4000)), ("op", "translate")]),
                _ => {
                    let (from, to, by) = (s("from"), s("to"), s("by"));
                    let mut p = vec![("api", "1"), ("destination", to.as_str())];
                    if !from.is_empty() { p.push(("origin", &from)) }
                    if !by.is_empty() { p.push(("travelmode", &by)) }
                    search_url("https://www.google.com/maps/dir/", &p)
                }
            }?;
            tools::open_url(app, &u)?;
            "It is open in the browser. Its content is not visible to you.".into()
        }
        // internet, read by NEXUS
        "read_wikipedia" => web::wikipedia(&st, &s("topic"), &s("language")).await?,
        "define_word" => web::define(&st, &s("word")).await?,
        "convert_currency" => web::currency(&st, f("amount"), &s("from"), &s("to")).await?,
        "get_sun_times" => web::sun(&st, &town()).await?,
        "get_air_quality" => web::air(&st, &town()).await?,
        "get_holidays" => web::holidays(&st, &s("country")).await?,
        "check_website" => web::check(&st, &s("url")).await?,
        "read_news_feed" => web::feed(&st, &s("url")).await?,
        // clipboard
        "add_to_clipboard" => {
            let old = desktop::clipboard()?;
            desktop::set_clipboard(&if old.is_empty() { raw("text").to_string() } else { format!("{}\r\n{}", old.trim_end(), raw("text")) })?;
            "Added to the clipboard.".into()
        }
        "clear_clipboard" => {
            desktop::set_clipboard("")?;
            "The clipboard is empty.".into()
        }
        "clean_clipboard" => {
            let t = texts::clean(&desktop::clipboard()?);
            if t.is_empty() { return Ok("There is no text on the clipboard.".into()) }
            desktop::set_clipboard(&t)?;
            format!("Tidied up. The clipboard now holds {} characters of plain text.", t.chars().count())
        }
        "save_clipboard_as_note" => {
            let t = desktop::clipboard()?;
            let first = t.lines().find(|l| !l.trim().is_empty()).ok_or_else(|| Error::invalid("There is no text on the clipboard."))?;
            let title = Some(s("title")).filter(|x| !x.is_empty()).unwrap_or_else(|| clip(first.trim(), 80));
            automation::save_item(&st, "notes", &Item { title, body: t.clone(), ..Default::default() })?;
            changed("notes")?;
            "Saved as a note.".into()
        }
        // files
        "get_file_info" => {
            let p = knowledge::authorize(&st, &s("path"))?;
            let m = std::fs::metadata(&p)?;
            let at = |t: std::io::Result<std::time::SystemTime>| t.ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or("unknown".into(), |d| texts::when(d.as_millis() as i64));
            format!("{}\nKind: {}\nSize: {}\nChanged: {}\nCreated: {}", p.display(), if m.is_dir() { "folder".into() } else { format!("{} file", documents::ext(&p)) }, if m.is_dir() { "see measure_folder".into() } else { mb(m.len()) }, at(m.modified()), at(m.created()))
        }
        "measure_folder" | "count_files" => {
            let d = folder(&st, &s("path"))?;
            let by_type = name == "count_files";
            blocking(move || {
                let l = files_in(&d);
                let mut m: HashMap<String, (u64, u64)> = HashMap::new();
                for (p, n) in &l {
                    let k = if by_type { documents::ext(p) } else { p.strip_prefix(&d).ok().filter(|r| r.components().count() > 1).and_then(|r| r.components().next()).map(|c| c.as_os_str().to_string_lossy().to_string()).unwrap_or_else(|| "(directly inside)".into()) };
                    let e = m.entry(if k.is_empty() { "(no ending)".into() } else { k }).or_default();
                    *e = (e.0 + 1, e.1 + n);
                }
                let mut v: Vec<_> = m.into_iter().collect();
                v.sort_by_key(|x| std::cmp::Reverse(x.1 .1));
                Ok(format!("{} files, {}\n\n{}", l.len(), mb(l.iter().map(|x| x.1).sum()), v.iter().take(25).map(|(k, (c, n))| format!("{k}: {c} files, {}", mb(*n))).collect::<Vec<_>>().join("\n")))
            })
            .await?
        }
        "find_duplicate_files" => {
            let r = all_files(&st)?;
            blocking(move || duplicates(r)).await?
        }
        "find_files_by_type" | "find_old_files" => {
            let r = all_files(&st)?;
            let e = s("type").trim_start_matches(['.', '*']).to_lowercase();
            let old = name == "find_old_files";
            let before = std::time::SystemTime::now() - std::time::Duration::from_secs(int(a, "months").clamp(1, 240) as u64 * 2_629_800);
            blocking(move || {
                let mut l: Vec<(PathBuf, u64, std::time::SystemTime)> = vec![];
                for d in r {
                    knowledge::walk(&d, &CancellationToken::new(), |p, m| {
                        let t = m.modified().unwrap_or(std::time::UNIX_EPOCH);
                        if if old { t < before } else { documents::ext(p) == e } { l.push((p.to_path_buf(), m.len(), t)) }
                        true
                    });
                }
                if old { l.sort_by_key(|x| std::cmp::Reverse(x.1)) } else { l.sort_by_key(|x| std::cmp::Reverse(x.2)) }
                if l.is_empty() { return Ok("No such files in the authorised folders.".into()) }
                Ok(format!("{} files, {}\n\n{}", l.len(), mb(l.iter().map(|x| x.1).sum()), l.iter().take(40).map(|x| format!("{} ({})", x.0.display(), mb(x.1))).collect::<Vec<_>>().join("\n")))
            })
            .await?
        }
        "find_empty_folders" => {
            let r = all_files(&st)?;
            blocking(move || {
                fn look(d: &Path, out: &mut Vec<String>, depth: usize) {
                    let Ok(l) = std::fs::read_dir(d) else { return };
                    let l: Vec<_> = l.flatten().collect();
                    if l.is_empty() && depth > 0 { out.push(d.display().to_string()) }
                    if depth < 12 && out.len() < 200 { for e in l { if e.file_type().is_ok_and(|t| t.is_dir()) { look(&e.path(), out, depth + 1) } } }
                }
                let mut out = vec![];
                for d in r { look(&d, &mut out, 0) }
                Ok(if out.is_empty() { "There are no empty folders.".into() } else { out.join("\n") })
            })
            .await?
        }
        "search_in_file" => {
            let p = knowledge::authorize(&st, &s("path"))?;
            let w = s("words").to_lowercase();
            let t = blocking(move || text_of(&p)).await?;
            or_none(t.lines().enumerate().filter(|(_, l)| l.to_lowercase().contains(&w)).take(60).map(|(i, l)| format!("{}: {}", i + 1, clip(l.trim(), 240))).collect(), "Those words are not in the file.")
        }
        "read_table" => {
            let p = knowledge::authorize(&st, &s("path"))?;
            let n = a["rows"].as_i64().unwrap_or(10).clamp(1, 100) as usize;
            table(&blocking(move || text_of(&p)).await?, n)?
        }
        "compare_files" => {
            let (x, y) = (knowledge::authorize(&st, &s("first"))?, knowledge::authorize(&st, &s("second"))?);
            clip_long(&blocking(move || texts::compare(&text_of(&x)?, &text_of(&y)?)).await?)
        }
        "hash_file" => {
            let p = knowledge::authorize(&st, &s("path"))?;
            blocking(move || sha(&p)).await?
        }
        "add_to_document" => {
            use std::io::Write;
            let p = app.path().document_dir()?.join("NEXUS").join(tools::safe_name(&s("name"))?);
            let mut f = std::fs::OpenOptions::new().append(true).open(&p).map_err(|_| Error::NotFound("There is no document with that name in the folder Documents, NEXUS.".into()))?;
            write!(f, "\n{}\n", raw("text"))?;
            format!("Added to {}", p.display())
        }
        "back_up_file" => {
            let p = knowledge::authorize(&st, &s("path"))?;
            let e = documents::ext(&p);
            let stem = format!("{} {}", p.file_stem().map(|x| x.to_string_lossy().to_string()).unwrap_or_default(), chrono::Local::now().format("%Y-%m-%d"));
            let to = free_name(&p, &stem, &if e.is_empty() { String::new() } else { format!(".{e}") })?;
            let n = plain_name(&to.file_name().map(|x| x.to_string_lossy().to_string()).unwrap_or_default())?;
            place(&st, &s("path"), p.parent().unwrap_or(&p), &n, false)?
        }
        "compress_files" => {
            let p = knowledge::authorize(&st, &s("path"))?;
            format!("Created {}", blocking(move || compress(&p)).await?.display())
        }
        "extract_archive" => {
            let p = knowledge::authorize(&st, &s("path"))?;
            let (d, n) = blocking(move || extract(&p)).await?;
            format!("Unpacked {n} files to {}", d.display())
        }
        "organise_folder" => {
            let d = folder(&st, &s("path"))?;
            blocking(move || organise(&d)).await?
        }
        "show_file_in_folder" => {
            use tauri_plugin_opener::OpenerExt;
            let p = knowledge::authorize(&st, &s("path"))?;
            app.opener().reveal_item_in_dir(knowledge::plain(&p)).map_err(|e| Error::Other(e.to_string()))?;
            "Explorer shows the file.".into()
        }
        // notes and tasks
        "edit_note" => {
            let n = note(&st, int(a, "id"))?;
            let pick = |k: &str, old: &str| a[k].as_str().filter(|v| !v.trim().is_empty()).unwrap_or(old).to_string();
            automation::save_item(&st, "notes", &Item { title: pick("title", &n.title), body: pick("body", &n.body), ..n })?;
            changed("notes")?;
            "The note was changed.".into()
        }
        "create_tasks" => {
            let l: Vec<&str> = raw("lines").lines().map(|l| l.trim().trim_start_matches(['-', '*', '•', ' '])).filter(|l| !l.is_empty()).take(50).collect();
            for t in &l {
                automation::add_task(&st, &clip(t, 190), "", "ai", None, "pending")?;
            }
            changed("tasks")?;
            format!("{} tasks created.", l.len())
        }
        "rename_task" | "schedule_task" => {
            let due = raw("due").trim();
            let due = if due.is_empty() { None } else { Some(tools::parse_when(due)?) };
            let t = automation::change_task(&st, int(a, "id"), (name == "rename_task").then(|| s("title")), (name == "schedule_task").then_some(due))?;
            changed("tasks")?;
            format!("{}{}", t.title, t.due_at.map_or(String::new(), |d| format!(", due {}", texts::when(d))))
        }
        "start_task" => format!("Started: {}", automation::update_task(app, int(a, "id"), "running")?.title),
        "list_due_tasks" | "search_tasks" | "summarise_tasks" => {
            let all = automation::tasks(&st, None, None)?;
            let now = crate::db::now();
            let end = chrono::Local::now().date_naive().succ_opt().and_then(|d| d.and_hms_opt(0, 0, 0)).and_then(|d| d.and_local_timezone(chrono::Local).earliest()).map_or(now, |d| d.timestamp_millis());
            let open = |t: &&automation::Task| matches!(t.status.as_str(), "pending" | "running");
            let line = |t: &automation::Task| format!("{}: {} [{}]{}", t.id, t.title, t.status, t.due_at.map_or(String::new(), |d| format!(" {}{}", texts::when(d), if d < now { ", late" } else { "" })));
            match name {
                "list_due_tasks" => or_none(all.iter().filter(open).filter(|t| t.due_at.is_some_and(|d| d < end)).map(line).collect(), "Nothing is due today."),
                "search_tasks" => { let w = s("words").to_lowercase(); or_none(all.iter().filter(|t| format!("{} {}", t.title, t.detail).to_lowercase().contains(&w)).take(40).map(line).collect(), "No task contains those words.") }
                _ => format!("Open: {}\nLate: {}\nDone in the last 7 days: {}", all.iter().filter(open).count(), all.iter().filter(open).filter(|t| t.due_at.is_some_and(|d| d < now)).count(), all.iter().filter(|t| t.status == "completed" && t.finished_at.is_some_and(|f| f > now - 7 * 86_400_000)).count()),
            }
        }
        "clear_finished_tasks" => {
            let n = st.db.lock().execute("DELETE FROM tasks WHERE status IN ('completed','cancelled')", [])?;
            changed("tasks")?;
            format!("{n} finished tasks were deleted.")
        }
        "snooze_reminder" => {
            let m = int(a, "minutes").clamp(1, 10_080);
            let due = crate::db::now() + m * 60_000;
            if st.db.lock().execute("UPDATE reminders SET due_at=?2, done=0 WHERE id=?1", [int(a, "id"), due])? == 0 {
                return Err(Error::NotFound("That reminder no longer exists.".into()));
            }
            changed("reminders")?;
            format!("It rings again at {}.", texts::when(due))
        }
        "stop_focus_session" => {
            if st.focus_until.load(std::sync::atomic::Ordering::Relaxed) == 0 { return Ok("No focus session is running.".into()) }
            actions::end_focus(app, 1, "", false)?;
            "The focus session has ended.".into()
        }
        // prompts, memory, conversations
        "list_saved_prompts" => or_none(automation::items(&st, "prompts")?.iter().map(|p| format!("{}: {}", p.title, clip(&p.body, 120))).collect(), "There are no saved prompts."),
        "save_prompt" => {
            automation::save_item(&st, "prompts", &Item { title: s("title"), body: s("prompt"), ..Default::default() })?;
            changed("prompts")?;
            "The prompt was saved.".into()
        }
        "list_remembered_facts" => or_none(automation::items(&st, "memories")?.iter().map(|m| format!("- {}", m.title)).collect(), "Nothing has been remembered yet."),
        "list_saved_messages" => or_none(conv::starred(&st)?.iter().take(30).map(|m| format!("{}: {}", m.conversation, clip(&m.excerpt, 200))).collect(), "There are no saved messages."),
        "get_usage_insights" => {
            let i = serde_json::to_value(conv::insights(&st)?)?;
            format!("Messages in 12 weeks: {}\nDays in a row: {}\nWords written: {}\nTasks completed: {}\nMinutes of focus: {}\nMost used models: {}", i["days"].as_array().map_or(0, |d| d.iter().filter_map(Value::as_i64).sum()), i["streak"], i["words"], i["tasksDone"], i["focusMinutes"],
                i["models"].as_array().map(|m| m.iter().take(3).map(|x| x[0].as_str().unwrap_or("").to_string()).collect::<Vec<_>>().join(", ")).unwrap_or_default())
        }
        "list_conversations" => or_none(conv::list(&st, None)?.iter().filter(|c| !c.temporary).take(40).map(|c| format!("{}: {} ({} messages, {}){}", c.id, c.title, c.messages, texts::when(c.updated_at), if c.pinned { ", pinned" } else { "" })).collect(), "There are no conversations."),
        "rename_conversation" | "pin_conversation" | "move_conversation" => {
            let p = match name {
                "rename_conversation" => conv::Patch { title: Some(s("title")), ..Default::default() },
                "pin_conversation" => conv::Patch { pinned: Some(a["pinned"] == true), ..Default::default() },
                _ => conv::Patch { folder: Some(s("folder")), ..Default::default() },
            };
            let c = conv::update(&st, int(a, "id"), &p)?;
            changed("conversations")?;
            format!("Changed “{}”.", c.title)
        }
        "delete_conversation" => {
            let c = conv::get(&st, int(a, "id"))?;
            if st.jobs.lock().unwrap_or_else(|p| p.into_inner()).contains_key(&format!("chat-{}", c.id)) {
                return Err(Error::invalid("The open conversation cannot delete itself."));
            }
            conv::delete(&st, c.id)?;
            changed("conversations")?;
            format!("Deleted “{}”.", c.title)
        }
        "save_conversation_as_note" => {
            let c = conv::get(&st, int(a, "id"))?;
            automation::save_item(&st, "notes", &Item { title: clip(&c.title, 190), body: conv::markdown(&st, c.id)?, ..Default::default() })?;
            changed("notes")?;
            "Saved as a note.".into()
        }
        // NEXUS
        "open_nexus_settings" => {
            app.emit_to("main", "navigate", format!("settings/{}", s("page")))?;
            "The settings are open.".into()
        }
        "open_nexus_view" => {
            app.emit_to("main", "navigate", format!("view/{}", s("view")))?;
            "It is open.".into()
        }
        "set_nexus_size" => {
            let mut c = st.cfg();
            let p = |k: &str, old: f32| a[k].as_i64().map_or(old, |v| v as f32 / 100.0);
            (c.ui_scale, c.text_scale, c.icon_scale) = (p("zoom", c.ui_scale), p("text", c.text_scale), p("icons", c.icon_scale));
            let c = save(c)?;
            format!("Zoom {:.0}%, text {:.0}%, icons {:.0}%.", c.ui_scale * 100.0, c.text_scale * 100.0, c.icon_scale * 100.0)
        }
        "show_or_hide_card" => {
            let mut c = st.cfg();
            c.cards.insert(s("card"), if a["visible"] == true { "on" } else { "off" }.into());
            save(c)?;
            "The cards have changed.".into()
        }
        "set_reading_aloud" => {
            let mut c = st.cfg();
            c.speak_replies = a["on"].as_bool().unwrap_or(c.speak_replies);
            c.tts_rate = a["speed_percent"].as_i64().map_or(c.tts_rate, |v| v as f32 / 100.0);
            let c = save(c)?;
            format!("Reading aloud is {}, speed {:.0}%.", if c.speak_replies { "on" } else { "off" }, c.tts_rate * 100.0)
        }
        "set_answer_style" => {
            save(Settings { tone: s("style"), ..st.cfg() })?;
            "The style has changed.".into()
        }
        "set_nexus_language" => {
            let language = crate::languages::find(&s("language")).ok_or_else(|| Error::invalid("NEXUS does not know that language."))?;
            save(Settings { language: language.into(), ..st.cfg() })?;
            "The language has changed.".into()
        }
        "set_accessibility" => {
            let mut c = st.cfg();
            let on = a["on"] == true;
            match raw("option") {
                "high_contrast" => c.high_contrast = on, "large_buttons" => c.large_targets = on, "plain_surfaces" => c.solid_panels = on, "underline_links" => c.underline_links = on,
                "strong_focus" => c.strong_focus = on, "flash_for_alerts" => c.visual_alerts = on, "reduce_motion" => c.reduced_motion = if on { "on" } else { "system" }.into(),
                _ => return Err(Error::invalid("Unknown option.")),
            }
            save(c)?;
            "The setting has changed.".into()
        }
        "set_nexus_notifications" => {
            let mut c = st.cfg();
            c.notifications = a["notifications"].as_bool().unwrap_or(c.notifications);
            c.sounds = a["sounds"].as_bool().unwrap_or(c.sounds);
            save(c)?;
            "The setting has changed.".into()
        }
        "set_weather_town" => {
            let w = web::weather(&st, &s("town")).await?;
            let town = w.place.split(',').next().unwrap_or("").to_string();
            save(Settings { weather_place: town, ..st.cfg() })?;
            format!("The town is now {}. {:.0} °C at the moment.", w.place, w.temp)
        }
        "stop_speaking" => {
            app.emit("run-command", "stopVoice")?;
            "The voice has stopped.".into()
        }
        "check_for_updates" if crate::package::from_store() => "This edition comes from the Microsoft Store, which installs new versions by itself.".into(),
        "check_for_updates" => {
            let u = serde_json::to_value(crate::updates::check(&st).await?)?;
            match u["available"]["version"].as_str() { Some(v) => format!("Version {v} is available. It can be installed in Settings, Updates."), None => format!("Version {} is the newest.", env!("CARGO_PKG_VERSION")) }
        }
        "get_nexus_info" => {
            let c = st.cfg();
            format!("NEXUS {}\nActions: {}\nShortcuts: {}\nModel: {}\nReading aloud: {}\nLocal-only mode: {}\nFolders it may read: {}", env!("CARGO_PKG_VERSION"), tools::all().count(), c.shortcuts.values().filter(|v| !v.is_empty()).count(), c.default_model.unwrap_or_else(|| "none".into()), if c.speak_replies { "on" } else { "off" }, if c.local_only { "on" } else { "off" }, knowledge::folders(&st)?.len())
        }
        "list_ai_models" => {
            let p = chat::provider_configs(&st)?;
            let m = st.model_cache.lock().unwrap_or_else(|p| p.into_inner());
            let c = st.cfg();
            or_none(p.iter().map(|p| {
                let mut l: Vec<&str> = m.keys().filter_map(|k| k.strip_prefix(&format!("{}/", p.id))).collect();
                l.sort_unstable();
                format!("{} ({}): {}", p.name, if p.is_local() { "on this computer" } else { "online" }, if l.is_empty() { "models are listed after the first contact".into() } else { l.into_iter().take(40).map(|x| if Some(x) == c.default_model.as_deref() { format!("{x} (in use)") } else { x.into() }).collect::<Vec<_>>().join(", ") })
            }).collect(), "No provider is connected.")
        }
        _ => return crate::more::run(app, name, a).await,
    })
}

/// Finds further actions by words. Models see only the likeliest ones, because describing all of them costs time and money.
pub fn find(words: &str, usable: impl Fn(&Def) -> bool) -> String {
    let w = tools::split(words);
    let mut l: Vec<(usize, &Def)> = tools::all().filter(|d| usable(d)).map(|d| (tools::relevance(d, &w), d)).filter(|x| x.0 > 0).collect();
    l.sort_by_key(|x| std::cmp::Reverse(x.0));
    if l.is_empty() {
        return "No action fits. Try other words, or tell the user that this is not possible.".into();
    }
    l.iter().take(10).map(|(_, d)| json!({"action": d.name, "description": d.description, "arguments": tools::schema(d)["properties"], "required": d.required}).to_string()).collect::<Vec<_>>().join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_action_is_carried_out() {
        // The name of an action appears in its definition and again where it is carried out.
        let all = [include_str!("tools.rs"), include_str!("actions.rs"), include_str!("extra.rs"), include_str!("more.rs"), include_str!("calendar.rs")].concat();
        for d in tools::all() {
            let arm = |s: &str| all.contains(&format!("\"{}\"{s}", d.name));
            assert!(arm(" =>") || arm(" | \""), "{} does nothing", d.name);
            assert!(d.words.split(' ').count() >= 3 && d.description.ends_with('.'), "{}", d.name);
        }
        assert!(tools::all().count() >= 200, "{}", tools::all().count());
        for o in ONLINE { assert!(tools::def(o).is_some(), "{o}") }
    }
    #[test]
    fn the_right_action_is_found() {
        for (ask, want) in [("exchange rate dollars to francs", "convert_currency"), ("put notepad on the left half", "snap_window"), ("unzip this archive", "extract_archive"), ("what time is it in Tokyo city", "world_time"), ("split the restaurant bill", "split_bill"), ("mute my microphone", "mute_microphone"), ("raccourcis français langue", "set_nexus_language"), ("make the text bigger zoom", "set_nexus_size")] {
            let f = find(ask, |_| true);
            assert!(f.lines().take(6).any(|l| l.contains(&format!("\"{want}\""))), "{ask}: {f}");
        }
        assert!(find("qqqq", |_| true).starts_with("No action"));
    }
    #[test]
    fn chance_is_within_limits() {
        assert!((0..200).all(|_| random(6).unwrap() < 6) && random(1).unwrap() == 0);
        let d = draw("a, b ,c", 9).unwrap();
        let mut l: Vec<&str> = d.lines().collect();
        l.sort_unstable();
        assert_eq!(l, ["a", "b", "c"]);
        assert!(draw(" , ", 1).is_err());
        assert!(qr("https://example.org").unwrap().contains("<svg") && qr(&"x".repeat(9000)).is_err());
    }
    #[test]
    fn tables() {
        assert_eq!(csv_line(r#"a,"b, ""c""",d"#, ','), ["a", "b, \"c\"", "d"]);
        let t = table("name;age\nAnn;3\nBob;4\n", 1).unwrap();
        assert!(t.starts_with("2 rows, 2 columns") && t.contains("| Ann | 3 |") && !t.contains("Bob"));
    }
    #[test]
    fn archives_come_back_as_they_were() {
        let d = tempfile::tempdir().unwrap();
        let src = d.path().join("stuff");
        std::fs::create_dir_all(src.join("sub")).unwrap();
        std::fs::write(src.join("a.txt"), "one").unwrap();
        std::fs::write(src.join("sub").join("é.txt"), "two").unwrap();
        let z = compress(&src).unwrap();
        assert!(z.ends_with("stuff.zip") && compress(&src).unwrap().ends_with("stuff (2).zip"));
        let (to, n) = extract(&z).unwrap();
        assert!(n == 2 && to.ends_with("stuff (2)"));
        assert_eq!(std::fs::read_to_string(to.join("stuff").join("sub").join("é.txt")).unwrap(), "two");
        std::fs::write(d.path().join("bad.zip"), "no").unwrap();
        assert!(extract(&d.path().join("bad.zip")).is_err());
        // an entry that climbs out of the folder
        let evil = d.path().join("evil.zip");
        let mut w = zip::ZipWriter::new(std::fs::File::create(&evil).unwrap());
        w.start_file("../../out.txt", zip::write::SimpleFileOptions::default()).unwrap();
        std::io::Write::write_all(&mut w, b"x").unwrap();
        w.finish().unwrap();
        assert!(extract(&evil).is_err() && !d.path().parent().unwrap().join("out.txt").exists());
    }
    #[test]
    fn sorting_a_folder_loses_nothing() {
        let d = tempfile::tempdir().unwrap();
        for n in ["a.jpg", "b.PDF", "c.xyz", "note.lnk", ".hidden", "d.mp3"] { std::fs::write(d.path().join(n), n).unwrap() }
        std::fs::create_dir(d.path().join("Pictures")).unwrap();
        std::fs::write(d.path().join("Pictures").join("a.jpg"), "older").unwrap();
        let r = organise(d.path()).unwrap();
        assert!(r.contains("1 to Documents") && r.contains("1 files stayed"), "{r}");
        assert_eq!(std::fs::read_to_string(d.path().join("Pictures").join("a.jpg")).unwrap(), "older");
        assert!(d.path().join("a.jpg").exists() && d.path().join("Documents").join("b.PDF").exists() && d.path().join("Other").join("c.xyz").exists() && d.path().join(".hidden").exists());
        assert!(duplicates(vec![d.path().into()]).unwrap().starts_with("There are no"));
        for n in ["x1", "x2"] { std::fs::write(d.path().join(n), "y".repeat(5000)).unwrap() }
        assert!(duplicates(vec![d.path().into()]).unwrap().starts_with("1 groups"));
    }
}
