//! Actions beyond NEXUS itself: operating other programs, Office files, PDF, pictures, recordings and messages.
//! The rules are those of `tools`: typed arguments, no shell, and the user's permission for what reaches outside.
use crate::{
    actions::{blocking, clip_long, defs, folder, int, plain_name},
    automation::{self, Item},
    chat, control, desktop, documents,
    error::{Error, Result},
    formats, knowledge, office, overlay,
    pictures::{self, Change},
    settings::Settings,
    shell,
    state::AppState,
    switch, texts,
    tools::{self, Def, Risk},
};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_dialog::DialogExt;

defs! {
    MORE2:
    // operating other programs. An empty window means the one the user is working in.
    "read_window" control Private "Read a window" "Everything in a program's window: its texts, fields, buttons and links with numbers. Read it before you press or fill in something, and again after the window has changed." [] r#"{"window":{"type":"string","description":"Program or part of the title. Empty for the one in front"}}"# "read window program app screen see buttons fields what open lire fenêtre";
    "read_screen" control Private "Read the screen" "All words visible on the screen, recognised in a picture on this computer. For programs that read_window cannot read." [] "{}" "screen read see look text visible words écran voir";
    "find_on_screen" control Private "Find something on the screen" "Tells where a button or some words are, in pixels." ["text"] r#"{"text":{"type":"string"},"window":{"type":"string"}}"# "find where button screen position located trouver bouton";
    "get_front_window" control Private "Read which window is in front" "Title, program, size and place of the window the user is working in." [] "{}" "front active current window program working fenêtre active";
    "get_selected_text" control Private "Read the selected text" "The text the user has marked in another program." [] "{}" "selected marked highlighted text selection this translate explain sélection";
    "describe_under_pointer" control Private "Read what is under the pointer" "Name and kind of the thing the mouse points at." [] "{}" "pointer mouse this what cursor here pointeur souris";
    "wait_for_text" control Private "Wait until something appears" "Waits until a button or some words can be seen in a window." ["text"] r#"{"text":{"type":"string"},"window":{"type":"string"},"seconds":{"type":"integer","description":"1 to 90, normally 15"}}"# "wait until appears loaded ready finished attendre";
    "wait_seconds" control Create "Wait a moment" "Does nothing for some seconds, for example while a program starts." ["seconds"] r#"{"seconds":{"type":"integer","description":"1 to 60"}}"# "wait pause seconds moment attendre";
    "click_control" control Act "Press a button or link" "Presses something in a window by its name, or by its number from read_window." ["control"] r#"{"control":{"type":"string"},"window":{"type":"string"},"how":{"type":"string","enum":["single","double","right","middle"]}}"# "click press button link tab open select cliquer appuyer bouton";
    "click_text" control Act "Press some words on the screen" "Presses the place where some words can be seen, in programs that read_window cannot read." ["text"] r#"{"text":{"type":"string"},"window":{"type":"string"},"which":{"type":"integer","description":"2 for the second place with these words"},"how":{"type":"string","enum":["single","double","right","middle"]}}"# "click press words text screen game cliquer mots";
    "click_at" control Act "Press a point on the screen" "Presses a place given in pixels, as told by find_on_screen." ["x", "y"] r#"{"x":{"type":"integer"},"y":{"type":"integer"},"how":{"type":"string","enum":["single","double","right","middle"]}}"# "click point pixel coordinates position cliquer";
    "move_pointer" control Act "Move the mouse pointer" "Moves the pointer to a place in pixels, for example to show a tooltip." ["x", "y"] r#"{"x":{"type":"integer"},"y":{"type":"integer"}}"# "move mouse pointer cursor hover déplacer souris";
    "drag_pointer" control Act "Drag with the mouse" "Holds the mouse button at one place and lets it go at another, to move, mark or draw something." ["from_x", "from_y", "to_x", "to_y"] r#"{"from_x":{"type":"integer"},"from_y":{"type":"integer"},"to_x":{"type":"integer"},"to_y":{"type":"integer"}}"# "drag drop move slide draw select glisser déposer";
    "scroll_window" control Act "Scroll" "Scrolls in a window." ["direction"] r#"{"direction":{"type":"string","enum":["down","up","left","right","top","bottom"]},"window":{"type":"string"},"steps":{"type":"integer","description":"1 to 60, normally 5"}}"# "scroll down up page further défiler descendre monter";
    "type_text" control Act "Type text" "Types text where the cursor is in another program." ["text"] r#"{"text":{"type":"string"},"window":{"type":"string"}}"# "type write text dictate enter keyboard taper écrire dicter";
    "insert_text" control Act "Insert or replace text" "Puts a text at the cursor at once, or in place of the marked text. Better than typing for more than a sentence." ["text"] r#"{"text":{"type":"string"},"window":{"type":"string"}}"# "insert replace paste selected text rewrite correct insérer remplacer";
    "fill_field" control Act "Fill in a field" "Writes into a field of a window, given by its name or its number from read_window." ["field", "text"] r#"{"field":{"type":"string"},"text":{"type":"string"},"window":{"type":"string"}}"# "fill field form enter type box input remplir champ";
    "fill_form" control Act "Fill in a form" "Fills in several fields. One line for each, such as Name: Ann." ["fields"] r#"{"fields":{"type":"string"},"window":{"type":"string"}}"# "fill form fields several complete remplir formulaire";
    "press_keys" control Act "Press keys" "Presses a key or a combination in a window, such as Enter, Tab, Escape, F5 or Ctrl+Shift+T." ["keys"] r#"{"keys":{"type":"string"},"times":{"type":"integer","description":"1 to 50"},"window":{"type":"string"}}"# "press key keyboard shortcut enter tab escape touche raccourci";
    "use_program_command" control Act "Use a usual command" "Carries out a command nearly every program or browser has: copy, paste, undo, save, find, tabs, back, refresh and so on." ["command"] r#"{"command":{"type":"string","enum":["select_all","copy","cut","paste","undo","redo","save","save_as","print","find","replace","new","open","bold","italic","underline","start_of_document","end_of_document","delete","new_tab","close_tab","reopen_tab","next_tab","previous_tab","refresh","back","forward","bookmark","downloads","history","address_bar","private_window","zoom_in","zoom_out","zoom_normal","full_screen"]},"window":{"type":"string"}}"# "copy paste cut undo save print find tab browser back refresh bold copier coller annuler enregistrer onglet";
    "choose_option" control Act "Choose from a drop-down list" "Opens a drop-down list in a window and chooses an entry." ["field", "option"] r#"{"field":{"type":"string"},"option":{"type":"string"},"window":{"type":"string"}}"# "choose select option dropdown list combo choisir liste";
    "set_checkbox" control Act "Set a checkbox" "Turns a checkbox or switch in a window on or off." ["control", "on"] r#"{"control":{"type":"string"},"on":{"type":"boolean"},"window":{"type":"string"}}"# "checkbox tick switch toggle setting case cocher";
    "open_menu" control Act "Use a menu" "Goes through the menus of a program, such as File > Save as." ["path"] r#"{"path":{"type":"string"},"window":{"type":"string"}}"# "menu file edit view entry ribbon menus fichier";
    "point_at" control Create "Show where something is" "Draws a frame around a button or some words, to show the user where to press." ["text"] r#"{"text":{"type":"string"},"note":{"type":"string","description":"Short explanation beside the frame"},"window":{"type":"string"},"seconds":{"type":"number","description":"Normally 8"}}"# "show where point teach explain highlight button help montrer où";
    "draw_on_screen" control Create "Draw on the screen" "Draws a frame, circle, arrow, line or short text over everything. It disappears by itself and clicks go through it." ["shape", "x", "y"] r#"{"shape":{"type":"string","enum":["frame","circle","arrow","line","text"]},"x":{"type":"integer"},"y":{"type":"integer"},"to_x":{"type":"integer"},"to_y":{"type":"integer"},"text":{"type":"string"},"seconds":{"type":"number"}}"# "draw arrow circle annotate mark screen dessiner flèche";
    "clear_drawings" control Create "Remove the drawings" "Removes everything NEXUS has drawn on the screen." [] "{}" "clear remove drawings marks arrows effacer dessins";
    "search_selected_text" control Act "Search the web for the selected text" "Opens a web search for the text the user has marked." [] "{}" "search selected google look up marked chercher sélection";
    "read_selected_aloud" control Private "Read the selected text aloud" "Speaks the text the user has marked in another program." [] "{}" "read aloud selected speak marked lire sélection voix";
    "save_selected_as_note" control Private "Save the selected text as a note" "Makes a note of the text the user has marked." [] r#"{"title":{"type":"string"}}"# "save selected note keep marked noter sélection";
    // windows
    "move_window" windows Act "Move a window" "Puts the upper left corner of a window at a place in pixels." ["name", "x", "y"] r#"{"name":{"type":"string"},"x":{"type":"integer"},"y":{"type":"integer"}}"# "move window position place déplacer fenêtre";
    "tile_windows" windows Act "Arrange all windows" "Places all open windows beside and below each other." [] "{}" "tile arrange all windows grid overview ranger fenêtres";
    "minimize_other_windows" windows Act "Minimise all other windows" "Leaves only one window open and minimises the rest." [] r#"{"name":{"type":"string","description":"Empty for the one in front"}}"# "minimise others focus only this window autres fenêtres";
    "close_program_windows" windows Danger "Close all windows of a program" "Asks every window of a program to close." ["name"] r#"{"name":{"type":"string"}}"# "close all windows program every quit fermer toutes";
    "set_window_transparency" windows Act "Make a window transparent" "Lets what is behind a window shine through. 0 makes it solid again." ["name", "percent"] r#"{"name":{"type":"string"},"percent":{"type":"integer","description":"0 to 80"}}"# "transparent see through window opacity transparence";
    "close_virtual_desktop" windows Act "Close the virtual desktop" "Closes the current virtual desktop. Its windows move to the next one." [] "{}" "close virtual desktop remove fermer bureau virtuel";
    "open_start_menu" windows Act "Open the Start menu" "Opens or closes the Start menu." [] "{}" "start menu open windows démarrer";
    "open_emoji_picker" windows Act "Open the emoji picker" "Opens the window with emoji, symbols and pictures of Windows." [] "{}" "emoji smiley symbols picker émoticônes";
    "project_screen" windows Act "Choose how screens are used" "Opens the choice between one screen, both, or an extended screen." [] "{}" "project second screen duplicate extend beamer projeter écran";
    "take_window_picture" screen Act "Take a picture of one window" "Saves a picture of a single window in Pictures, NEXUS." ["name"] r#"{"name":{"type":"string"}}"# "screenshot window single picture capture fenêtre";
    // sound of single programs
    "list_program_volumes" sound Read "List the volume of programs" "Programs that use the loudspeaker, with their own volume." [] "{}" "volume mixer programs sound each app mélangeur";
    "set_program_volume" sound Create "Change the volume of one program" "Makes a single program louder or quieter." ["name", "percent"] r#"{"name":{"type":"string"},"percent":{"type":"integer","description":"0 to 100"}}"# "volume program app louder quieter spotify browser mixer";
    "mute_program" sound Create "Mute one program" "Silences a single program or lets it be heard again." ["name", "muted"] r#"{"name":{"type":"string"},"muted":{"type":"boolean"}}"# "mute silence program app browser couper programme";
    "get_now_playing" sound Private "Read what is playing" "Title, artist and position of the music or video that is playing." [] "{}" "playing song music title artist now track chanson musique";
    // Windows itself
    "align_taskbar" screen Act "Move the taskbar buttons" "Places the buttons of the taskbar on the left or in the middle." ["side"] r#"{"side":{"type":"string","enum":["left","centre"]}}"# "taskbar start button left centre align barre tâches";
    "show_file_endings" files Act "Show or hide file endings" "Decides whether Explorer shows endings such as .docx." ["on"] r#"{"on":{"type":"boolean"}}"# "file extension ending show hide explorer extensions";
    "show_hidden_files" files Act "Show or hide hidden files" "Decides whether Explorer shows hidden files." ["on"] r#"{"on":{"type":"boolean"}}"# "hidden files show hide explorer cachés";
    "set_pointer_speed" computer Act "Change the speed of the mouse" "Makes the mouse pointer faster or slower." ["speed"] r#"{"speed":{"type":"integer","description":"1 slow to 20 fast, normally 10"}}"# "mouse speed pointer fast slow sensitivity souris vitesse";
    "swap_mouse_buttons" computer Act "Swap the mouse buttons" "Exchanges the left and right mouse button for left-handed people, or puts them back." ["on"] r#"{"on":{"type":"boolean"}}"# "mouse left handed swap buttons gaucher";
    "create_desktop_link" files Act "Put a link on the desktop" "Creates a link to a web page on the desktop." ["name", "url"] r#"{"name":{"type":"string"},"url":{"type":"string"}}"# "desktop shortcut link icon web page raccourci bureau";
    "get_date_time" dates Read "Read date and time" "Date, time, time zone and calendar week." [] "{}" "time date today now clock day heure date";
    // choosing files
    "choose_file" files Create "Let the user choose a file" "Opens the file window of Windows. The chosen file is then read and may be used for the rest of the session." [] "{}" "choose pick file open select read this document choisir fichier";
    "allow_folder" files Create "Let the user allow a folder" "Opens the folder window of Windows. NEXUS may then use the files in the chosen folder." [] "{}" "allow folder access permission files authorise autoriser dossier";
    // documents
    "create_word_document" files Act "Create a Word document" "Writes a Word file from Markdown with headings, lists and tables into Documents, NEXUS." ["name", "content"] r#"{"name":{"type":"string"},"content":{"type":"string","description":"Markdown"}}"# "word docx document write letter report create rédiger lettre";
    "create_spreadsheet" files Act "Create an Excel spreadsheet" "Writes an Excel file from rows separated by lines and semicolons, or a Markdown table. A line # Name begins another sheet, and = begins a formula." ["name", "content"] r#"{"name":{"type":"string"},"content":{"type":"string"}}"# "excel xlsx spreadsheet table rows budget create tableur";
    "create_presentation" files Act "Create a PowerPoint presentation" "Writes slides from Markdown. Every heading # or ## begins a slide." ["name", "content"] r#"{"name":{"type":"string"},"content":{"type":"string","description":"Markdown"}}"# "powerpoint pptx slides presentation create présentation diapositives";
    "create_pdf" files Act "Create a PDF" "Writes a PDF from Markdown with headings, lists and tables into Documents, NEXUS." ["name", "content"] r#"{"name":{"type":"string"},"content":{"type":"string","description":"Markdown"}}"# "pdf create write document print créer";
    "create_text_file" files Act "Create a text file" "Writes a text file of any harmless kind, such as json, xml, yaml, svg, tex, ics or srt. Programs and scripts are refused." ["name", "content"] r#"{"name":{"type":"string","description":"With its ending"},"content":{"type":"string"}}"# "file json xml yaml svg create save code fichier";
    "convert_document" files Act "Convert a document" "Writes any readable document again as Word, PDF, HTML, Markdown, text, Excel or CSV beside it." ["path", "to"] r#"{"path":{"type":"string"},"to":{"type":"string","enum":["docx","pdf","html","md","txt","xlsx","csv"]}}"# "convert pdf word docx html change format convertir";
    "read_spreadsheet" files Private "Read a spreadsheet" "Rows of one sheet of an Excel or OpenDocument file, with the names of all sheets." ["path"] r#"{"path":{"type":"string"},"sheet":{"type":"string"},"from_row":{"type":"integer"},"rows":{"type":"integer","description":"1 to 500, normally 60"}}"# "excel xlsx ods spreadsheet sheet rows read tableur feuille";
    "summarise_column" files Private "Summarise a column" "Sum, average, smallest and largest number of a column in a spreadsheet or CSV file." ["path", "column"] r#"{"path":{"type":"string"},"column":{"type":"string","description":"Its heading or a letter such as B"},"sheet":{"type":"string"}}"# "sum average total column excel csv somme colonne";
    "replace_in_file" files Act "Replace words in a file" "Replaces words in a text file after making a copy of it." ["path", "find", "replace"] r#"{"path":{"type":"string"},"find":{"type":"string"},"replace":{"type":"string"}}"# "replace change file text words edit remplacer modifier";
    "add_to_file" files Act "Add to a file" "Adds text to the end of a text file in an authorised folder." ["path", "text"] r#"{"path":{"type":"string"},"text":{"type":"string"}}"# "add append file text line ajouter";
    "rename_files" files Danger "Rename several files" "Replaces a part of the names of all files in a folder. Nothing is overwritten." ["folder", "find", "replace"] r#"{"folder":{"type":"string"},"find":{"type":"string"},"replace":{"type":"string"}}"# "rename many files batch names renommer plusieurs";
    "list_archive" files Private "List what is in an archive" "Names and sizes of the files in a ZIP." ["path"] r#"{"path":{"type":"string"}}"# "zip archive list contents inside contenu";
    "read_from_archive" files Private "Read a file in an archive" "Reads one file in a ZIP without unpacking it." ["path", "file"] r#"{"path":{"type":"string"},"file":{"type":"string"}}"# "zip archive read inside file lire";
    // pdf
    "merge_pdfs" files Act "Join PDF files" "Puts several PDF files one after the other into a new one. One path per line." ["paths"] r#"{"paths":{"type":"string"}}"# "pdf merge join combine together fusionner";
    "keep_pdf_pages" files Act "Take pages out of a PDF" "Writes some pages of a PDF into a new file." ["path", "pages"] r#"{"path":{"type":"string"},"pages":{"type":"string","description":"Such as 1-3, 5"}}"# "pdf pages split extract take extraire";
    "turn_pdf_pages" files Act "Turn the pages of a PDF" "Turns all pages of a PDF and writes a new file." ["path", "degrees"] r#"{"path":{"type":"string"},"degrees":{"type":"integer","description":"90, 180 or 270"}}"# "pdf rotate turn pages tourner";
    "count_pdf_pages" files Private "Count the pages of a PDF" "Number of pages of a PDF." ["path"] r#"{"path":{"type":"string"}}"# "pdf pages how many count combien";
    "pictures_to_pdf" files Act "Put pictures into a PDF" "Makes a PDF with one picture on each page. One path per line." ["paths"] r#"{"paths":{"type":"string"}}"# "pictures photos scans pdf images";
    // pictures
    "read_picture_text" files Private "Read the text in a picture" "Recognises the words in a photo, scan or screenshot on this computer." ["path"] r#"{"path":{"type":"string"}}"# "ocr picture photo scan text recognise image texte";
    "get_picture_info" files Private "Read picture details" "Width, height and size of a picture." ["path"] r#"{"path":{"type":"string"}}"# "picture image size width height pixels";
    "convert_picture" files Act "Convert a picture" "Writes a picture again as png, jpg, bmp, tiff or gif. Also reads HEIC photos if Windows can." ["path", "to"] r#"{"path":{"type":"string"},"to":{"type":"string","enum":["png","jpg","bmp","tiff","gif"]}}"# "convert picture image heic png jpg convertir";
    "resize_picture" files Act "Resize a picture" "Writes a smaller or larger copy of a picture." ["path", "width"] r#"{"path":{"type":"string"},"width":{"type":"integer","description":"Pixels"}}"# "resize picture smaller larger compress redimensionner";
    "turn_picture" files Act "Turn a picture" "Writes a turned copy of a picture." ["path", "degrees"] r#"{"path":{"type":"string"},"degrees":{"type":"integer","description":"90, 180 or 270, clockwise"}}"# "rotate turn picture photo tourner";
    "crop_picture" files Act "Cut out a part of a picture" "Writes a part of a picture into a new file." ["path", "x", "y", "width", "height"] r#"{"path":{"type":"string"},"x":{"type":"integer"},"y":{"type":"integer"},"width":{"type":"integer"},"height":{"type":"integer"}}"# "crop cut part picture recadrer";
    // recordings
    "transcribe_recording" files Private "Write down a recording" "Turns the speech in an audio or video file into text, with the speech recognition chosen in the settings." ["path"] r#"{"path":{"type":"string"}}"# "transcribe audio video recording mp3 mp4 speech text transcrire";
    // people and the web
    "write_whatsapp" web Act "Prepare a WhatsApp message" "Opens WhatsApp with a message. The user sends it." ["text"] r#"{"text":{"type":"string"},"number":{"type":"string","description":"With the country code. Empty to choose the person in WhatsApp"}}"# "whatsapp message chat write envoyer";
    "write_sms" web Act "Prepare a text message" "Opens the program for text messages with a message. The user sends it." ["number", "text"] r#"{"number":{"type":"string"},"text":{"type":"string"}}"# "sms text message phone texto";
    "call_number" web Act "Prepare a call" "Opens the telephone program of Windows with a number. The user starts the call." ["number"] r#"{"number":{"type":"string"}}"# "call phone number dial appeler téléphone";
    "add_calendar_event" web Act "Hand an event to another calendar program" "Opens an event in Outlook or another calendar program of Windows, where the user saves it. Only when the user names such a program. Otherwise use create_event." ["title", "start"] r#"{"title":{"type":"string"},"start":{"type":"string","description":"YYYY-MM-DDTHH:MM"},"minutes":{"type":"integer","description":"Normally 60"},"place":{"type":"string"},"note":{"type":"string"}}"# "calendar event appointment meeting outlook google rendez-vous";
    "create_contact" web Act "Create a contact card" "Creates a contact file and opens it, so that it can be saved." ["name"] r#"{"name":{"type":"string"},"phone":{"type":"string"},"email":{"type":"string"},"company":{"type":"string"}}"# "contact person vcard phone address carte";
    "search_site" web Act "Search on a website" "Opens the search of a well-known site in the browser." ["site", "query"] r#"{"site":{"type":"string","enum":["youtube","amazon","ebay","github","stackoverflow","wikipedia","reddit","linkedin","x","facebook","instagram","tiktok","pinterest","netflix","imdb","maps","scholar","gmail","drive","booking"]},"query":{"type":"string"}}"# "search site youtube amazon github reddit linkedin shop chercher";
    "open_web_app" web Act "Open a web application" "Opens a well-known web application, or a new empty document in one." ["app"] r#"{"app":{"type":"string","enum":["gmail","google_calendar","google_drive","new_google_doc","new_google_sheet","new_google_slides","outlook","onedrive","whatsapp","chatgpt","gemini","claude","github","notion","canva","google_photos","youtube","google_translate","google_meet","zoom"]}}"# "open gmail drive docs calendar outlook web app ouvrir";
    // NEXUS itself
    "talk_with_nexus" nexus Create "Start a spoken conversation" "Opens the small window in which NEXUS listens and answers aloud." [] "{}" "talk speak conversation voice listen parler";
    "take_meeting_notes" nexus Act "Take meeting notes" "Writes down what is said in a call, meeting or lesson, from the microphone and the sound of the computer, and sums it up when it is stopped. Use stop to end it." ["what"] r#"{"what":{"type":"string","enum":["start","stop"]}}"# "meeting notes record transcribe call lesson teams zoom réunion notes";
    "arrange_nexus" nexus Create "Arrange the window of NEXUS" "Moves the sidebar to the left, to the right or lets it lie freely, or puts all cards back in their place." ["what"] r#"{"what":{"type":"string","enum":["sidebar_left","sidebar_right","sidebar_free","reset"]}}"# "move sidebar left right cards layout arrange reset déplacer";
    "choose_model" nexus Create "Change the AI model" "Changes the model that answers, by a part of its name." ["name"] r#"{"name":{"type":"string"}}"# "model switch change use gemini claude gpt local modèle";
    "set_model_switching" nexus Create "Turn automatic model switching on or off" "Decides whether another model answers when the chosen one cannot." ["on"] r#"{"on":{"type":"boolean"}}"# "switch automatically model fails fallback another bascule";
    "set_sidebar" nexus Create "Change the sidebar" "Makes the sidebar of NEXUS wide or narrow." ["width"] r#"{"width":{"type":"string","enum":["wide","narrow"]}}"# "sidebar narrow wide hide show left barre latérale";
}

/// Actions whose permission can be given once for a whole conversation, because one task needs many of them.
pub const TOGETHER: &str = "control";
/// Files actions that need no authorised folder, because the user chooses the file or a new one is made.
pub const FREE: &[&str] = &["choose_file", "allow_folder", "create_word_document", "create_spreadsheet", "create_presentation", "create_pdf", "create_text_file", "show_file_endings", "show_hidden_files", "create_desktop_link"];

const SITES: &[(&str, &str)] = &[
    ("youtube", "https://www.youtube.com/results?search_query="), ("amazon", "https://www.amazon.com/s?k="), ("ebay", "https://www.ebay.com/sch/i.html?_nkw="), ("github", "https://github.com/search?q="),
    ("stackoverflow", "https://stackoverflow.com/search?q="), ("wikipedia", "https://en.wikipedia.org/w/index.php?search="), ("reddit", "https://www.reddit.com/search/?q="), ("linkedin", "https://www.linkedin.com/search/results/all/?keywords="),
    ("x", "https://x.com/search?q="), ("facebook", "https://www.facebook.com/search/top?q="), ("instagram", "https://www.instagram.com/explore/search/keyword/?q="), ("tiktok", "https://www.tiktok.com/search?q="), ("pinterest", "https://www.pinterest.com/search/pins/?q="),
    ("netflix", "https://www.netflix.com/search?q="), ("imdb", "https://www.imdb.com/find/?q="), ("maps", "https://www.google.com/maps/search/?api=1&query="), ("scholar", "https://scholar.google.com/scholar?q="), ("gmail", "https://mail.google.com/mail/u/0/#search/"),
    ("drive", "https://drive.google.com/drive/search?q="), ("booking", "https://www.booking.com/searchresults.html?ss="),
];
const APPS: &[(&str, &str)] = &[
    ("gmail", "https://mail.google.com/"), ("google_calendar", "https://calendar.google.com/"), ("google_drive", "https://drive.google.com/"), ("new_google_doc", "https://docs.new/"), ("new_google_sheet", "https://sheets.new/"), ("new_google_slides", "https://slides.new/"),
    ("outlook", "https://outlook.live.com/mail/"), ("onedrive", "https://onedrive.live.com/"), ("whatsapp", "https://web.whatsapp.com/"), ("chatgpt", "https://chatgpt.com/"), ("gemini", "https://gemini.google.com/"), ("claude", "https://claude.ai/"), ("github", "https://github.com/"),
    ("notion", "https://www.notion.so/"), ("canva", "https://www.canva.com/"), ("google_photos", "https://photos.google.com/"), ("youtube", "https://www.youtube.com/"), ("google_translate", "https://translate.google.com/"), ("google_meet", "https://meet.google.com/"), ("zoom", "https://app.zoom.us/wc/"),
];

pub fn encoded(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}
fn phone(s: &str) -> Result<String> {
    let n: String = s.chars().filter(|c| c.is_ascii_digit() || *c == '+').collect();
    if (3..=16).contains(&n.len()) && !n[1..].contains('+') { Ok(n) } else { Err(Error::invalid("That is not a telephone number.")) }
}
/// A name that is not taken yet.
fn free(dir: &Path, stem: &str, ext: &str) -> PathBuf {
    (1..).map(|i| dir.join(if i == 1 { format!("{stem}.{ext}") } else { format!("{stem} ({i}).{ext}") })).find(|p| !p.exists()).unwrap_or_else(|| dir.join(format!("{stem}.{ext}")))
}
fn stem(p: &Path) -> String {
    p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "File".into())
}
fn own_dir(app: &AppHandle) -> Result<PathBuf> {
    let d = app.path().document_dir()?.join("NEXUS");
    std::fs::create_dir_all(&d)?;
    Ok(d)
}
/// Where a new document goes. An ending the user wrote is not repeated.
fn new_file(app: &AppHandle, name: &str, ext: &str) -> Result<PathBuf> {
    let n = name.trim();
    let n = n.get(..n.len().saturating_sub(ext.len() + 1)).filter(|_| n.to_lowercase().ends_with(&format!(".{ext}"))).unwrap_or(n);
    Ok(free(&own_dir(app)?, &plain_name(n)?, ext))
}
/// NEXUS may go on working with what it has just made.
fn made(st: &AppState, p: &Path) -> String {
    if let Ok(real) = p.canonicalize() {
        st.picked.lock().unwrap_or_else(|p| p.into_inner()).insert(real);
    }
    format!("Created {}", p.display())
}
fn picture(p: &Path) -> Result<Vec<u8>> {
    if std::fs::metadata(p)?.len() > 100 * 1024 * 1024 {
        return Err(Error::invalid("That file is larger than 100 MB."));
    }
    Ok(std::fs::read(p)?)
}
fn sheet<'a>(all: &'a [formats::Sheet], name: &str) -> Result<&'a formats::Sheet> {
    let n = name.trim().to_lowercase();
    all.iter().find(|s| n.is_empty() || s.name.to_lowercase() == n).ok_or_else(|| Error::NotFound(format!("There is no such sheet. There are: {}.", all.iter().map(|s| s.name.as_str()).collect::<Vec<_>>().join(", "))))
}
fn all_sheets(p: &Path) -> Result<Vec<formats::Sheet>> {
    let e = documents::ext(p);
    if matches!(e.as_str(), "csv" | "tsv" | "txt") {
        return Ok(vec![formats::Sheet { name: stem(p), rows: office::rows(&documents::extract_text(p)?) }]);
    }
    std::panic::catch_unwind(|| formats::sheets(std::fs::read(p)?)).unwrap_or_else(|_| Err(Error::invalid("That file is damaged and could not be read.")))
}
/// Numbers as people write them: 1 234,50 or 1,234.50 or $12.
pub fn amount(s: &str) -> Option<f64> {
    let t: String = s.chars().filter(|c| c.is_ascii_digit() || matches!(c, '.' | ',' | '-')).collect();
    let (dot, comma) = (t.rfind('.'), t.rfind(','));
    let t = match (dot, comma) {
        (Some(d), Some(c)) if c > d => t.replace('.', "").replace(',', "."),
        (Some(_), Some(_)) => t.replace(',', ""),
        (None, Some(c)) if t.len() - c != 4 || t.matches(',').count() > 1 && t.len() - c == 3 => t.replace(',', "."),
        (None, Some(_)) => t.replace(',', ""),
        _ => t,
    };
    if s.chars().filter(|c| c.is_alphabetic()).count() > 4 { None } else { t.parse().ok() }
}
fn column(rows: &[Vec<String>], want: &str) -> Result<usize> {
    let w = want.trim().to_lowercase();
    let head = rows.first().ok_or_else(|| Error::invalid("The table is empty."))?;
    head.iter().position(|h| h.trim().to_lowercase() == w)
        .or_else(|| (w.len() == 1 && w.as_bytes()[0].is_ascii_lowercase()).then(|| (w.as_bytes()[0] - b'a') as usize).filter(|i| rows.iter().any(|r| r.len() > *i)))
        .ok_or_else(|| Error::NotFound(format!("There is no such column. There are: {}.", head.join(", "))))
}
fn ics(title: &str, start: i64, minutes: i64, place: &str, note: &str) -> String {
    let t = |ms: i64| chrono::DateTime::from_timestamp_millis(ms).map(|d| d.format("%Y%m%dT%H%M%SZ").to_string()).unwrap_or_default();
    let e = |s: &str| s.replace('\\', "\\\\").replace(';', "\\;").replace(',', "\\,").replace("\r\n", "\\n").replace(['\n', '\r'], "\\n");
    format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//NEXUS//EN\r\nBEGIN:VEVENT\r\nUID:{start}-{}@nexus\r\nDTSTAMP:{}\r\nDTSTART:{}\r\nDTEND:{}\r\nSUMMARY:{}\r\nLOCATION:{}\r\nDESCRIPTION:{}\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n", crate::db::now(), t(crate::db::now()), t(start), t(start + minutes * 60_000), e(title), e(place), e(note))
}

pub async fn run(app: &AppHandle, name: &str, a: &Value) -> Result<String> {
    let st = app.state::<AppState>();
    let raw = |k: &str| a[k].as_str().unwrap_or("").to_string();
    let s = |k: &str| raw(k).trim().to_string();
    let args = a.clone();
    let file = |k: &str| knowledge::authorize(&st, &s(k));
    let files = |k: &str| -> Result<Vec<PathBuf>> {
        let l: Vec<String> = raw(k).lines().map(|l| l.trim().trim_matches('"').to_string()).filter(|l| !l.is_empty()).collect();
        if l.is_empty() || l.len() > 100 { return Err(Error::invalid("Give between 1 and 100 files, one on each line.")) }
        l.iter().map(|p| knowledge::authorize(&st, p)).collect()
    };
    let beside = |p: &Path, add: &str, ext: &str| free(p.parent().unwrap_or(p), &format!("{}{add}", stem(p)), ext);
    let save = |c: Settings| crate::apply_settings(app, c);
    macro_rules! control { ($f:path) => { blocking(move || $f(&args)).await? } }
    Ok(match name {
        "read_window" => { let w = s("window"); blocking(move || control::read_window(&w)).await? }
        "read_screen" => blocking(control::read_screen).await?,
        "find_on_screen" => control!(control::find),
        "get_front_window" => blocking(control::front_window).await?,
        "get_selected_text" => clip_long(&blocking(control::selected).await?),
        "describe_under_pointer" => blocking(control::under_pointer).await?,
        "wait_for_text" => control!(control::wait_for),
        "wait_seconds" => {
            tokio::time::sleep(std::time::Duration::from_secs(int(a, "seconds").clamp(1, 60) as u64)).await;
            "The time is over.".into()
        }
        "click_control" => control!(control::click),
        "click_text" => control!(control::click_text),
        "click_at" => control!(control::click_at),
        "move_pointer" => control!(control::move_to),
        "drag_pointer" => control!(control::drag),
        "scroll_window" => control!(control::scroll),
        "type_text" => control!(control::type_text),
        "insert_text" => control!(control::insert),
        "fill_field" | "fill_form" => control!(control::fill),
        "press_keys" => control!(control::press),
        "use_program_command" => control!(control::command),
        "choose_option" => control!(control::choose),
        "set_checkbox" => control!(control::check),
        "open_menu" => control!(control::menu),
        "point_at" => control!(control::point_at),
        "draw_on_screen" => control!(control::draw),
        "clear_drawings" => {
            overlay::clear();
            "The screen is clean again.".into()
        }
        "search_selected_text" => {
            let t = blocking(control::selected).await?;
            tools::open_url(app, &format!("https://www.google.com/search?q={}", encoded(&crate::activity::clip(t.trim(), 300))))?
        }
        "read_selected_aloud" => {
            let t = blocking(control::selected).await?;
            crate::say_in_one(app, clip_long(&t))?;
            "Reading it aloud.".into()
        }
        "save_selected_as_note" => {
            let t = blocking(control::selected).await?;
            let title = Some(s("title")).filter(|t| !t.is_empty()).unwrap_or_else(|| crate::activity::clip(t.trim().lines().next().unwrap_or("Selection"), 80));
            automation::save_item(&st, "notes", &Item { title, body: t, ..Default::default() })?;
            app.emit("changed", "notes")?;
            "Note saved.".into()
        }
        // windows
        "move_window" => { let (n, x, y) = (s("name"), int(a, "x"), int(a, "y")); format!("Moved {}", blocking(move || shell::move_window(&n, x, y)).await?) }
        "tile_windows" => format!("Arranged {} windows.", blocking(shell::tile).await?),
        "minimize_other_windows" => { let n = s("name"); format!("Minimised {} windows.", blocking(move || shell::minimize_others(&n)).await?) }
        "close_program_windows" => { let n = s("name"); format!("Asked {} windows to close.", blocking(move || shell::close_all(&n)).await?) }
        "set_window_transparency" => { let (n, p) = (s("name"), int(a, "percent")); format!("Changed {}", blocking(move || shell::transparency(&n, p)).await?) }
        "close_virtual_desktop" => { desktop::windows_keys("close_desktop")?; "The virtual desktop is closed.".into() }
        "open_start_menu" => { desktop::windows_keys("start")?; "The Start menu was opened or closed.".into() }
        "open_emoji_picker" => { desktop::windows_keys("emoji")?; "The emoji picker is open.".into() }
        "project_screen" => { desktop::windows_keys("project")?; "The choice of screens is open.".into() }
        "take_window_picture" => {
            let n = s("name");
            let (title, png) = blocking(move || shell::picture_of(&n)).await?;
            let dir = app.path().picture_dir()?.join("NEXUS");
            std::fs::create_dir_all(&dir)?;
            let p = free(&dir, &format!("Window {}", chrono::Local::now().format("%Y-%m-%d %H-%M-%S")), "png");
            std::fs::write(&p, png)?;
            format!("{title}: {}", made(&st, &p))
        }
        // sound
        "list_program_volumes" => {
            let l = blocking(shell::sounding).await?;
            if l.is_empty() { "No program has made a sound yet.".into() } else { l.iter().map(|x| format!("{}: {}%{}", x.program, x.percent, if x.muted { ", muted" } else { "" })).collect::<Vec<_>>().join("\n") }
        }
        "set_program_volume" => { let (n, p) = (s("name"), int(a, "percent")); format!("{} is at {}%.", blocking(move || shell::set_sound(&n, Some(p), None)).await?, p.clamp(0, 100)) }
        "mute_program" => { let (n, m) = (s("name"), a["muted"] == true); format!("{} is {}.", blocking(move || shell::set_sound(&n, None, Some(m))).await?, if m { "muted" } else { "no longer muted" }) }
        "get_now_playing" => blocking(shell::now_playing).await?,
        // Windows itself
        "align_taskbar" => { shell::align_taskbar(s("side") == "centre")?; format!("The buttons of the taskbar are now {}.", if s("side") == "centre" { "in the middle" } else { "on the left" }) }
        "show_file_endings" => { shell::show_extensions(a["on"] == true)?; format!("File endings are {}.", if a["on"] == true { "shown" } else { "hidden" }) }
        "show_hidden_files" => { shell::show_hidden(a["on"] == true)?; format!("Hidden files are {}.", if a["on"] == true { "shown" } else { "hidden" }) }
        "set_pointer_speed" => format!("The speed of the mouse is {} of 20.", shell::pointer_speed(Some(int(a, "speed")))?),
        "swap_mouse_buttons" => { shell::swap_buttons(a["on"] == true); if a["on"] == true { "The right mouse button is now the main one." } else { "The left mouse button is the main one again." }.into() }
        "create_desktop_link" => {
            let url = tools::check_url(&s("url"))?;
            let p = free(&app.path().desktop_dir()?, &plain_name(&s("name"))?, "url");
            std::fs::write(&p, format!("[InternetShortcut]\r\nURL={url}\r\n"))?;
            format!("Created {}", p.display())
        }
        "get_date_time" => format!("{}\n{}", chrono::Local::now().format("%A, %d %B %Y, %H:%M:%S (UTC%:z)"), texts::week("")?),
        // choosing
        "choose_file" => {
            let d = app.dialog().clone();
            let p = tauri::async_runtime::spawn_blocking(move || d.file().blocking_pick_file()).await?.and_then(|f| f.into_path().ok()).ok_or_else(|| Error::invalid("The user chose no file."))?;
            if let Ok(real) = p.canonicalize() { st.picked.lock().unwrap_or_else(|p| p.into_inner()).insert(real); }
            let q = p.clone();
            // A picture without words or a program is still a chosen file.
            let t = blocking(move || documents::extract_text(&q)).await.unwrap_or_else(|e| format!("[{e}]"));
            format!("The user chose {}\n\n{}", p.display(), clip_long(&t))
        }
        "allow_folder" => {
            let d = app.dialog().clone();
            let p = tauri::async_runtime::spawn_blocking(move || d.file().blocking_pick_folder()).await?.and_then(|f| f.into_path().ok()).ok_or_else(|| Error::invalid("The user chose no folder."))?;
            knowledge::add(&st, &p)?;
            app.emit("changed", "folders")?;
            format!("NEXUS may now use the files in {}. The user can take this back in Settings, Privacy.", p.display())
        }
        // documents
        "create_word_document" => { let p = new_file(app, &s("name"), "docx")?; std::fs::write(&p, office::docx(&raw("content"))?)?; made(&st, &p) }
        "create_presentation" => { let p = new_file(app, &s("name"), "pptx")?; std::fs::write(&p, office::pptx(&raw("content"))?)?; made(&st, &p) }
        "create_spreadsheet" => { let p = new_file(app, &s("name"), "xlsx")?; std::fs::write(&p, office::xlsx(&office::tables(&raw("content")))?)?; made(&st, &p) }
        "create_pdf" => {
            let (p, work) = (new_file(app, &s("name"), "pdf")?, st.data_dir.clone());
            let (page, q) = (office::html(&raw("content"), &stem(&p)), p.clone());
            blocking(move || office::pdf(&page, &q, &work)).await?;
            made(&st, &p)
        }
        "create_text_file" => {
            let n = plain_name(&s("name"))?;
            let e = documents::ext(Path::new(&n));
            if e.is_empty() || tools::RUNNABLE.contains(&e.as_str()) || matches!(e.as_str(), "dll" | "sys" | "sh" | "docx" | "xlsx" | "pptx" | "pdf") {
                return Err(Error::Denied("Files of this kind are not written this way.".into()));
            }
            let p = new_file(app, &n, &e)?;
            std::fs::write(&p, raw("content"))?;
            made(&st, &p)
        }
        "convert_document" => {
            let (p, to, work) = (file("path")?, s("to"), st.data_dir.clone());
            let q = beside(&p, "", &to);
            let r = q.clone();
            blocking(move || {
                let from = documents::ext(&p);
                let table = matches!(from.as_str(), "csv" | "tsv" | "xlsx" | "xlsm" | "xls" | "xlsb" | "ods");
                if matches!(to.as_str(), "xlsx" | "csv") {
                    let l = if table { all_sheets(&p)?.into_iter().map(|s| (s.name, s.rows)).collect() } else { office::tables(&documents::extract_text(&p)?) };
                    let quote = |c: &String| if c.contains([',', '"', '\n']) { format!("\"{}\"", c.replace('"', "\"\"")) } else { c.clone() };
                    let b = if to == "xlsx" { office::xlsx(&l)? } else { l.first().map(|t| t.1.iter().map(|r| r.iter().map(quote).collect::<Vec<_>>().join(",")).collect::<Vec<_>>().join("\r\n")).unwrap_or_default().into_bytes() };
                    return Ok(std::fs::write(&r, b)?);
                }
                let md = if table {
                    let cell = |c: &String| c.replace('|', "\\|").replace('\n', " ");
                    all_sheets(&p)?.iter().map(|s| { let n = s.rows.iter().map(Vec::len).max().unwrap_or(1); let line = |r: &Vec<String>| format!("| {} |", (0..n).map(|i| r.get(i).map(&cell).unwrap_or_default()).collect::<Vec<_>>().join(" | ")); let mut l: Vec<String> = s.rows.iter().map(line).collect(); if !l.is_empty() { l.insert(1, format!("|{}", "---|".repeat(n))) } format!("## {}\n\n{}\n", s.name, l.join("\n")) }).collect::<Vec<_>>().join("\n")
                } else {
                    let t = documents::extract_text(&p)?;
                    // Plain texts mean every line as they wrote it.
                    if from == "md" || from == "markdown" { t } else { t.lines().map(str::trim_end).collect::<Vec<_>>().join("\n\n") }
                };
                match to.as_str() {
                    "docx" => std::fs::write(&r, office::docx(&md)?)?,
                    "pdf" => office::pdf(&office::html(&md, &stem(&p)), &r, &work)?,
                    "html" => std::fs::write(&r, office::html(&md, &stem(&p)))?,
                    _ => std::fs::write(&r, if table { md } else { documents::extract_text(&p)? })?,
                }
                Ok(())
            }).await?;
            made(&st, &q)
        }
        "read_spreadsheet" => {
            let (p, n) = (file("path")?, s("sheet"));
            let (from, count) = (int(a, "from_row").max(1) as usize, a["rows"].as_i64().unwrap_or(60).clamp(1, 500) as usize);
            blocking(move || {
                let all = all_sheets(&p)?;
                let sh = sheet(&all, &n)?;
                Ok(clip_long(&format!("Sheets: {}\nSheet {}: {} rows\n{}", all.iter().map(|s| s.name.as_str()).collect::<Vec<_>>().join(", "), sh.name, sh.rows.len(), sh.rows.iter().enumerate().skip(from - 1).take(count).map(|(i, r)| format!("{}: {}", i + 1, r.join(" | "))).collect::<Vec<_>>().join("\n"))))
            }).await?
        }
        "summarise_column" => {
            let (p, n, c) = (file("path")?, s("sheet"), s("column"));
            blocking(move || {
                let all = all_sheets(&p)?;
                let sh = sheet(&all, &n)?;
                let i = column(&sh.rows, &c)?;
                let v: Vec<f64> = sh.rows.iter().skip(1).filter_map(|r| r.get(i)).filter_map(|x| amount(x)).collect();
                if v.is_empty() { return Err(Error::invalid("That column contains no numbers.")) }
                let sum: f64 = v.iter().sum();
                let r = |x: f64| (x * 1e6).round() / 1e6;
                Ok(format!("{} numbers\nSum: {}\nAverage: {}\nSmallest: {}\nLargest: {}", v.len(), r(sum), r(sum / v.len() as f64), r(v.iter().copied().fold(f64::INFINITY, f64::min)), r(v.iter().copied().fold(f64::NEG_INFINITY, f64::max))))
            }).await?
        }
        "replace_in_file" | "add_to_file" => {
            let p = file("path")?;
            let e = documents::ext(&p);
            if tools::RUNNABLE.contains(&e.as_str()) || std::fs::metadata(&p)?.len() > 20 * 1024 * 1024 {
                return Err(Error::Denied("NEXUS does not change programs, scripts or very large files.".into()));
            }
            let b = std::fs::read(&p)?;
            // Only files that come back exactly as they were may be written again.
            let t = String::from_utf8(b).ok().filter(|t| !t.contains('\0')).ok_or_else(|| Error::invalid("Only plain text files can be changed."))?;
            if name == "add_to_file" {
                let gap = if t.is_empty() || t.ends_with('\n') { "" } else { "\n" };
                std::fs::write(&p, format!("{t}{gap}{}\n", raw("text")))?;
                format!("Added to {}", p.display())
            } else {
                let n = t.matches(&raw("find")).count();
                if n == 0 { return Err(Error::NotFound("These words are not in the file. Nothing was changed.".into())) }
                let copy = beside(&p, " before change", &e);
                std::fs::copy(&p, &copy)?;
                std::fs::write(&p, t.replace(&raw("find"), &raw("replace")))?;
                format!("Replaced {n} times in {}. The earlier version is {}.", p.display(), copy.display())
            }
        }
        "rename_files" => {
            let (d, find, with) = (folder(&st, &s("folder"))?, raw("find"), raw("replace"));
            let mut n = 0;
            for e in std::fs::read_dir(&d)?.flatten().filter(|e| e.path().is_file()) {
                let old = e.file_name().to_string_lossy().to_string();
                if !old.contains(&find) { continue }
                let new = plain_name(&old.replace(&find, &with))?;
                // A new ending could turn a text into a program.
                if new == old || d.join(&new).exists() || documents::ext(Path::new(&new)) != documents::ext(Path::new(&old)) { continue }
                std::fs::rename(e.path(), d.join(new))?;
                n += 1;
            }
            format!("Renamed {n} files.")
        }
        "list_archive" => { let p = file("path")?; blocking(move || Ok(formats::listing(&mut formats::unzip(std::fs::read(p)?, "archive")?))).await? }
        "read_from_archive" => {
            let (p, f) = (file("path")?, s("file"));
            clip_long(&blocking(move || {
                let mut z = formats::unzip(std::fs::read(p)?, "archive")?;
                let names = formats::names(&z);
                let n = names.iter().find(|n| **n == f).or_else(|| names.iter().find(|n| n.to_lowercase().ends_with(&f.to_lowercase()))).cloned().ok_or_else(|| Error::NotFound("There is no such file in the archive.".into()))?;
                let b = formats::entry(&mut z, &n).ok_or_else(|| Error::invalid("That file could not be read."))?;
                documents::text_of(&documents::ext(Path::new(&n)), b, None)
            }).await?)
        }
        // pdf
        "merge_pdfs" => { let l = files("paths")?; let q = beside(&l[0], " joined", "pdf"); let r = q.clone(); let n = blocking(move || office::pdf_join(&l, &r)).await?; format!("{} with {n} pages.", made(&st, &q)) }
        "keep_pdf_pages" => { let (p, w) = (file("path")?, s("pages")); let q = beside(&p, " pages", "pdf"); let r = q.clone(); let n = blocking(move || office::pdf_keep(&p, &w, &r)).await?; format!("{} with {n} pages.", made(&st, &q)) }
        "turn_pdf_pages" => {
            let (p, d) = (file("path")?, int(a, "degrees"));
            if d % 90 != 0 { return Err(Error::invalid("Pages can be turned by 90, 180 or 270 degrees.")) }
            let q = beside(&p, " turned", "pdf"); let r = q.clone();
            blocking(move || office::pdf_turn(&p, d, &r)).await?;
            made(&st, &q)
        }
        "count_pdf_pages" => { let p = file("path")?; format!("{} pages", blocking(move || office::pdf_pages(&p)).await?) }
        "pictures_to_pdf" => {
            let l = files("paths")?;
            let q = beside(&l[0], "", "pdf"); let r = q.clone();
            blocking(move || {
                let mut v = vec![];
                for p in &l { let j = pictures::convert(picture(p)?, "jpg", Change { longest: Some(2400), ..Default::default() })?; let (w, h) = pictures::size(j.clone())?; v.push((j, w, h)) }
                office::pdf_of_pictures(v, &r)
            }).await?;
            made(&st, &q)
        }
        // pictures
        "read_picture_text" => { let p = file("path")?; let t = blocking(move || Ok(pictures::lines(&pictures::read(picture(&p)?)?))).await?; if t.trim().is_empty() { "There is no text in that picture.".into() } else { t } }
        "get_picture_info" => { let p = file("path")?; let n = std::fs::metadata(&p)?.len(); let (w, h) = blocking(move || pictures::size(picture(&p)?)).await?; format!("{w} x {h} pixels, {} KB", n.div_ceil(1024)) }
        "convert_picture" | "resize_picture" | "turn_picture" | "crop_picture" => {
            let p = file("path")?;
            let own = match documents::ext(&p).as_str() { e @ ("png" | "bmp" | "tiff" | "gif") => e.to_string(), "tif" => "tiff".into(), _ => "jpg".into() };
            let n = |k: &str| int(a, k).clamp(0, 100_000) as u32;
            let (to, add, c) = match name {
                "convert_picture" => (s("to"), "", Change::default()),
                "resize_picture" => (own, " resized", Change { width: Some(n("width").max(1)), ..Default::default() }),
                "turn_picture" => {
                    if int(a, "degrees") % 90 != 0 { return Err(Error::invalid("Pictures can be turned by 90, 180 or 270 degrees.")) }
                    (own, " turned", Change { quarter_turns: int(a, "degrees").rem_euclid(360) as u32 / 90, ..Default::default() })
                }
                _ => (own, " part", Change { crop: Some([n("x"), n("y"), n("width"), n("height")]), ..Default::default() }),
            };
            let q = beside(&p, add, &to); let r = q.clone();
            blocking(move || Ok(std::fs::write(&r, pictures::convert(picture(&p)?, &to, c)?)?)).await?;
            made(&st, &q)
        }
        "transcribe_recording" => { let p = file("path")?; clip_long(&crate::voice::transcribe_file(app, &p).await?) }
        // people and the web
        "write_whatsapp" => {
            let n = s("number");
            let to = if n.is_empty() { String::new() } else { phone(&n)?.trim_start_matches('+').to_string() };
            tools::open_url(app, &format!("https://wa.me/{to}?text={}", encoded(&crate::activity::clip(&raw("text"), 2000))))?;
            "WhatsApp was opened with the message. The user sends it.".into()
        }
        "write_sms" => { tools::shell_open(&format!("sms:{}?body={}", phone(&s("number"))?, encoded(&crate::activity::clip(&raw("text"), 1000))))?; "The message is prepared. The user sends it.".into() }
        "call_number" => { tools::shell_open(&format!("tel:{}", phone(&s("number"))?))?; "The telephone program was asked to open. The user starts the call.".into() }
        "add_calendar_event" => {
            let start = tools::parse_when(&s("start"))?;
            let p = free(&own_dir(app)?, &plain_name(&crate::activity::clip(&s("title").replace(['/', '\\', ':', '?', '*', '"', '<', '>', '|'], "-"), 80))?, "ics");
            std::fs::write(&p, ics(&s("title"), start, a["minutes"].as_i64().unwrap_or(60).clamp(1, 20_160), &s("place"), &s("note")))?;
            tools::shell_open(&p.to_string_lossy())?;
            format!("Opened {}. The user saves it in the calendar.", p.display())
        }
        "create_contact" => {
            let e = |k: &str| s(k).replace('\\', "\\\\").replace(';', "\\;").replace(',', "\\,").replace(['\n', '\r'], " ");
            let p = free(&own_dir(app)?, &plain_name(&s("name"))?, "vcf");
            let line = |k: &str, v: String| if v.is_empty() { v } else { format!("{k}:{v}\r\n") };
            std::fs::write(&p, format!("BEGIN:VCARD\r\nVERSION:3.0\r\nFN:{0}\r\nN:{0};;;;\r\n{1}{2}{3}END:VCARD\r\n", e("name"), line("TEL", e("phone")), line("EMAIL", e("email")), line("ORG", e("company"))))?;
            tools::shell_open(&p.to_string_lossy())?;
            format!("Opened {}", p.display())
        }
        "search_site" => { let u = SITES.iter().find(|x| x.0 == s("site")).ok_or_else(|| Error::invalid("Unknown site."))?.1; tools::open_url(app, &format!("{u}{}", encoded(&s("query"))))? }
        "open_web_app" => tools::open_url(app, APPS.iter().find(|x| x.0 == s("app")).ok_or_else(|| Error::invalid("Unknown application."))?.1)?,
        // NEXUS itself
        "take_meeting_notes" => {
            if s("what") == "stop" {
                if !crate::meeting::active() { return Err(Error::invalid("NEXUS is not taking notes at the moment.")) }
                crate::meeting::stop(app);
                "The recording has ended. The notes are being written and will be saved under Notes in a moment.".into()
            } else {
                crate::meeting::start(app)?;
                "NEXUS now writes down what is said. Remind the user to tell the others about it.".into()
            }
        }
        "arrange_nexus" => { app.emit_to("main", "navigate", format!("arrange/{}", s("what")))?; "Done.".into() }
        "talk_with_nexus" => { crate::open_talk(app); "The conversation window is open.".into() }
        "choose_model" => {
            let w = s("name").to_lowercase();
            let mut best: Option<(usize, String, String)> = None;
            let c = st.cfg();
            for p in chat::provider_configs(&st)?.into_iter().filter(|p| p.is_local() || (!c.local_only && chat::has_key(p))) {
                let Ok((_, q)) = chat::connect(&st, &p.id) else { continue };
                let Ok(Ok(l)) = tokio::time::timeout(std::time::Duration::from_secs(10), q.models()).await else { continue };
                chat::cache_caps(&st, &p.id, &l);
                for m in l.iter().filter(|m| m.id.to_lowercase().contains(&w) || m.name.to_lowercase().contains(&w)) {
                    let r = m.id.len();
                    if best.as_ref().is_none_or(|b| r < b.0) { best = Some((r, p.id.clone(), m.id.clone())) }
                }
            }
            let (_, p, m) = best.ok_or_else(|| Error::NotFound("No connected model has that name.".into()))?;
            save(Settings { default_provider: Some(p.clone()), default_model: Some(m.clone()), ..c })?;
            app.emit("model-chosen", json!({"provider": p, "model": m}))?;
            switch::forget(&st);
            format!("{m} answers from the next message on.")
        }
        "set_model_switching" => { save(Settings { auto_switch: a["on"] == true, ..st.cfg() })?; if a["on"] == true { "Another model steps in when the chosen one cannot answer." } else { "Only the chosen model answers now." }.into() }
        "set_sidebar" => { app.emit_to("main", "navigate", format!("rail/{}", s("width")))?; format!("The sidebar is {}.", s("width")) }
        _ => return Err(Error::invalid(format!("Unknown tool: {name}."))),
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lists_match_their_actions() {
        for (n, k, l) in [("search_site", "site", SITES), ("open_web_app", "app", APPS)] {
            let p: Value = serde_json::from_str(tools::def(n).unwrap().props).unwrap();
            let e: Vec<&str> = p[k]["enum"].as_array().unwrap().iter().filter_map(|x| x.as_str()).collect();
            assert_eq!(e, l.iter().map(|x| x.0).collect::<Vec<_>>());
            assert!(l.iter().all(|x| tools::check_url(x.1).is_ok()));
        }
        assert!(FREE.iter().all(|n| tools::def(n).is_some_and(|d| d.group == "files")));
        assert!(tools::all().count() >= 300, "{}", tools::all().count());
    }
    #[test]
    fn numbers_as_people_write_them() {
        for (s, n) in [("1,234.50", 1234.5), ("1.234,50 €", 1234.5), ("$12", 12.0), ("1,234", 1234.0), ("3,5", 3.5), ("-7", -7.0), ("1 200", 1200.0)] { assert_eq!(amount(s), Some(n), "{s}") }
        assert!(amount("total").is_none() && amount("").is_none());
        let r = vec![vec!["Item".into(), "Price".into()], vec!["Tea".into(), "2".into()]];
        assert_eq!((column(&r, "price").unwrap(), column(&r, "A").unwrap(), column(&r, "x").is_err()), (1, 0, true));
    }
    #[test]
    fn events_and_numbers_are_written_safely() {
        let t = ics("Lunch; with, Ann", 1_800_000_000_000, 30, "", "a\nb");
        assert!(t.contains("SUMMARY:Lunch\\; with\\, Ann\r\n") && t.contains("DESCRIPTION:a\\nb\r\n") && t.contains("DTSTART:20270115T080000Z") && t.contains("DTEND:20270115T083000Z"));
        assert_eq!(phone("+250 (788) 123-456").unwrap(), "+250788123456");
        assert!(phone("tel:x").is_err() && phone("1+2+3").is_err());
    }
    #[test]
    fn new_files_never_replace_old_ones() {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join("a.pdf"), "x").unwrap();
        assert!(free(d.path(), "a", "pdf").ends_with("a (2).pdf"));
    }
}
