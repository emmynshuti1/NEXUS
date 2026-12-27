//! Finds out whether a message asks for something to be done on this computer.
//!
//! A small model that is shown actions uses them for everything: asked who wrote Hamlet, it writes a note. Asked to
//! decide by itself, it is wrong nearly as often. Measured with 2 and 4 billion parameters, it is right when it either
//! just talks, or is told that something has to be done and sees only what fits. So NEXUS decides, by words.

/// Things people ask for. Words without accents, in English, French, Spanish, German, Portuguese, Italian, Swahili and
/// Kinyarwanda, and what does them. Several words stand together where one alone would say too little.
const THINGS: &[(&str, &[&str])] = &[
    ("remind|reminder|reminders|rappelle|rappeler|rappel|rappels|fais moi penser|recuerdame|recordatorio|recordatorios|erinnere|erinnerung|erinnerungen|lembre|lembrete|lembretes|ricordami|promemoria|nikumbushe|kumbusho|unyibutse|nyibutsa|ibutsa", &["create_reminder", "list_reminders", "delete_reminder"]),
    ("timer|alarm|countdown|minuteur|minuterie|alarme|temporizador|alarma|wecker|stoppuhr|sveglia|kipima muda", &["start_timer", "create_reminder"]),
    ("task|tasks|todo|to do list|tache|taches|tarea|tareas|aufgabe|aufgaben|tarefa|tarefas|compito|compiti|igikorwa", &["create_task", "list_tasks", "complete_task", "delete_task"]),
    ("a note|note that|note down|my notes|notes|une note|mes notes|una nota|notas|notiz|notizen|uma nota|appunto|appunti|andika ukumbusho", &["create_note", "list_notes", "read_note", "add_to_note"]),
    ("remember that|souviens toi|retiens que|recuerda que|merk dir|lembra te|ricorda che|kumbuka kwamba|wibuke ko", &["remember_fact"]),
    ("calendar|appointment|appointments|my schedule|my day|am i free|free tomorrow|free today|free time|next meeting|my meetings|calendrier|agenda|rendez vous|rdv|suis je libre|calendario|cita|citas|estoy libre|kalender|termin|termine|bin ich frei|calendario|compromisso|appuntamento|appuntamenti|kalenda|miadi|kalendari|gahunda", &["list_events", "find_free_time", "create_event", "find_event"]),
    ("battery|batterie|akku|bateria|batteria|betri|bateri", &["get_battery_details", "get_system_status"]),
    ("volume|louder|quieter|mute|unmute|plus fort|moins fort|le son|volumen|el sonido|lautstarke|lauter|leiser|stumm|o som|piu forte|punguza sauti|ongeza sauti|ijwi rya mudasobwa", &["change_volume", "set_volume", "mute_sound", "get_volume"]),
    ("brightness|brighter|dimmer|luminosite|brillo|helligkeit|heller|dunkler|brilho|luminosita|mwangaza", &["change_brightness", "set_brightness"]),
    ("screenshot|screen shot|picture of the screen|capture d ecran|captura de pantalla|captura de tela|bildschirmfoto|schermata|picha ya skrini", &["take_screenshot", "take_window_picture"]),
    ("weather|forecast|umbrella|rain today|rain tomorrow|meteo|quel temps|clima|que tiempo hace|pronostico|wetter|previsao|hali ya hewa|iteganyagihe|ikirere", &["get_weather"]),
    ("what time|what is the time|what s the time|quelle heure|que hora|wie spat|wieviel uhr|wie viel uhr|que horas|che ora|che ore|saa ngapi|isaha|ni saa", &["get_date_time", "world_time"]),
    ("my music|the music|some music|this song|next song|song is this|song is playing|playlist|spotify|la musique|de la musique|cette chanson|la musica|la cancion|die musik|das lied|muziki|umuziki", &["control_media", "search_music"]),
    ("cpu|ram|processor|processeur|disk|disks|drive|storage|free space|disque|disco|festplatte|my computer|this computer|my pc|my laptop|mon ordinateur|mon pc|mi ordenador|mi computadora|mein computer|meinem computer|mein pc|meu computador|il mio computer|kompyuta yangu|mudasobwa yanjye", &["get_system_status", "list_disks", "run_system_check", "get_top_programs"]),
    ("wifi|wi fi|bluetooth|wlan", &["open_windows_settings", "get_network_info", "test_internet"]),
    ("dark mode|light mode|dark theme|light theme|windows theme|theme of windows|theme of nexus|theme clair|theme sombre|mode sombre|mode clair|modo oscuro|modo claro|tema oscuro|tema claro|tema scuro|tema chiaro|dunkelmodus|dunkles design|helles design", &["set_windows_theme", "change_appearance"]),
    ("wallpaper|fond d ecran|fondo de pantalla|hintergrundbild|papel de parede|sfondo", &["set_wallpaper"]),
    ("clipboard|presse papiers|portapapeles|zwischenablage|area de transferencia|appunti di windows", &["read_clipboard", "copy_to_clipboard", "clear_clipboard"]),
    ("headlines|the news|latest news|news about|actualites|les nouvelles|noticias|nachrichten|notizie|habari za leo|amakuru agezweho", &["search_news"]),
    ("search the web|search for|look up|google|on the web|on the internet|online for|cherche sur|sur internet|en internet|busca en|im internet|na internet|su internet|kwenye mtandao|kuri interineti", &["search_web", "read_web_page", "open_url"]),
    ("convert|convertis|convertir|convierte|umrechnen|rechne um|converta|converti|badilisha kuwa", &["convert_units", "convert_currency"]),
    ("recycle bin|corbeille|papelera|papierkorb|lixeira|cestino", &["get_recycle_bin", "empty_recycle_bin"]),
    ("word document|document word|spreadsheet|excel|powerpoint|presentation file|a pdf|un pdf|ein pdf|word dokument|documento word|tableur", &["create_word_document", "create_spreadsheet", "create_presentation", "create_pdf"]),
    ("focus session|session de concentration", &["start_focus_session", "stop_focus_session"]),
    ("read aloud|read this aloud|say aloud|lis a voix haute|vorlesen|lies vor|lee en voz alta", &["speak_aloud"]),
    ("directions to|the way to|itineraire|como llegar|wegbeschreibung|route nach", &["get_directions", "open_map"]),
];

/// Words that begin a wish and say by themselves what is to be done.
const BEGIN: &[(&str, &[&str])] = &[
    ("open|launch|ouvre|ouvrir|lance|lancer|abre|abrir|offne|offnen|abra|apri|fungua|fungura", &["open_application", "open_url", "open_windows_settings", "open_folder", "open_file"]),
    ("close|quit|ferme|fermer|cierra|cerrar|schliesse|schliess|schließe|feche|fechar|chiudi|funga", &["close_window", "close_program_windows"]),
    ("click|type|press|scroll|fill|clique|cliquer|tape|appuie|remplis|haz clic|escribe en|klicke|tippe|drucke|scrolle|fulle|clicca|bofya|kanda", &["read_window", "click_control", "fill_field", "type_text", "press_keys", "scroll_window"]),
    ("minimize|minimise|reduis|minimiza|minimiere", &["minimize_window", "minimize_all_windows"]),
    ("maximize|maximise|agrandis|maximiza|maximiere", &["maximize_window"]),
    ("lock|verrouille|bloquea|sperre|sperr", &["lock_computer"]),
    ("restart|reboot|redemarre|reinicia|neustart|starte neu", &["restart_computer"]),
    ("shut down|shutdown|power off|turn off the computer|eteins l ordinateur|apaga el ordenador|fahre herunter|zima kompyuta|zimya mudasobwa", &["shut_down_computer", "shut_down_later", "cancel_shutdown"]),
    ("sleep|hibernate|mets en veille", &["sleep_computer", "hibernate_computer"]),
    ("play|pause|resume|skip|joue|mets de la|reproduce|pon la|spiele|spiel|toca|riproduci|cheza|kina", &["control_media", "search_music"]),
    ("email|mail|envoie un mail|envoie un email|manda un correo|schicke eine mail", &["compose_email"]),
    ("call|appelle|llama a|rufe|ligue para|chiama|piga simu|hamagara", &["call_number"]),
];

/// Words that begin a wish, but only together with something an action knows: “set the volume”, not “set a good example”.
const DO: &str = "set|turn|switch|enable|disable|start|stop|begin|cancel|take|make|create|add|delete|remove|erase|clear|empty|rename|move|copy|paste|save|print|show|find|search|look|check|read|list|schedule|plan|book|change|increase|decrease|raise|lower|snap|resize|hide|connect|disconnect|record|pin|mets|mettre|allume|eteins|active|desactive|demarre|arrete|annule|prends|fais|cree|ajoute|supprime|efface|vide|renomme|deplace|copie|colle|enregistre|imprime|montre|affiche|trouve|cherche|verifie|lis|planifie|change|augmente|baisse|monte|note|pon|activa|desactiva|enciende|apaga|empieza|para|cancela|toma|haz|crea|anade|agrega|borra|elimina|quita|mueve|copia|pega|guarda|imprime|muestra|encuentra|busca|revisa|programa|cambia|sube|baja|stelle|stell|schalte|schalt|mach|mache|erstelle|fuge|losche|entferne|verschiebe|kopiere|speichere|drucke|zeige|zeig|finde|suche|prufe|andere|starte|stoppe|coloque|ligue|desligue|crie|adicione|apague|remova|mostre|procure|mude|aumente|diminua|metti|accendi|spegni|aggiungi|cancella|rimuovi|mostra|trova|cerca|cambia|alza|abbassa|weka|washa|zima|anza|simamisha|ongeza|ondoa|tafuta|onyesha|badilisha|punguza|hifadhi|shyira|tangira|hagarika|ongera|siba|shaka|erekana|hindura|gabanya|bika";

/// How questions begin that need knowledge and not the computer.
const KNOW: &str = "how do|how does|how did|how can|how to|how would|why|explain|what is a|what is an|what are|what does|what do|what was|what were|who|whose|define|translate|tell me a|tell me about|give me|summarize|summarise|compare|is it|do you|are you|did you|have you|describe|imagine|suggest|recommend|write|comment fonctionne|comment faire|comment puis|comment on|comment dit|pourquoi|explique|qu est ce|qui est|qui a|traduis|ecris|raconte|donne moi|resume|decris|propose|como funciona|como puedo|como se|por que|explica|que es|quien|traduce|escribe|cuentame|dame|resume|describe|wie funktioniert|wie kann|wie macht|wie geht|warum|erklare|was ist ein|was sind|wer|ubersetze|schreib|schreibe|erzahl|gib mir|fasse|beschreibe|como posso|quem|traduza|escreva|come funziona|come posso|perche|spiega|cos e|chi|traduci|scrivi|kwa nini|eleza|nani|tafsiri|kuki|sobanura|ninde|andika";
/// Such a question is about this computer after all when it says so.
const OWN: &str = "my|this computer|this pc|this laptop|mon|ma|mes|cet ordinateur|mi|mis|este ordenador|mein|meine|meinem|meinen|dieser computer|meu|minha|mio|mia|yangu|yanjye|yanje";
/// Work on words. What the words speak of does not matter: “Translate: my battery is empty”.
const WORDS: &str = "write|translate|summarize|summarise|correct|rewrite|rephrase|shorten|proofread|how do you say|define|compare|ecris|traduis|resume|corrige|reformule|comment dit on|escribe|traduce|corrige|schreib|schreibe|ubersetze|korrigiere|fasse|escreva|traduza|corrija|scrivi|traduci|correggi|andika|tafsiri|sahihisha|kosora";
/// “Write a note” is a wish, “write a poem” is not.
const WRITTEN: &str = "my notes|my tasks|my day|my calendar|mes notes|mes taches|a note|une note|una nota|notiz|uma nota|task|tache|tarea|aufgabe|reminder|rappel|recordatorio|erinnerung|word document|document word|word dokument|spreadsheet|excel|powerpoint|pdf|clipboard|calendar|calendrier";
const POLITE: &str = "please|can|could|would|will|you|nexus|hey|hi|hello|ok|okay|now|then|and|also|just|i|want|need|d|like|to|let|s|us|me|for|kindly|peux|pourrais|veux|tu|vous|pouvez|pourriez|il|te|plait|svp|stp|je|voudrais|que|bonjour|salut|puedes|podrias|por|favor|quiero|hola|kannst|konntest|du|bitte|ich|mochte|mal|hallo|pode|poderia|voce|quero|ola|puoi|potresti|per|favore|vorrei|ciao|tafadhali|naomba|nyamuneka|ndashaka";
const THANKS: &str = "thanks|thank|merci|gracias|danke|obrigado|obrigada|grazie|asante|murakoze|great|super|perfect|parfait|perfecto|bye|goodbye";
const YES: &str = "yes|yeah|yep|sure|do it|go ahead|please do|oui|d accord|vas y|si|claro|hazlo|ja|mach das|sim|certo|ndiyo|sawa|yego";

/// Small letters without accents, words divided by single spaces, with one space before and after.
fn plain(s: &str) -> String {
    let mut out = String::from(" ");
    for c in s.to_lowercase().chars() {
        let c = match c {
            'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' => 'a',
            'ç' => 'c',
            'è' | 'é' | 'ê' | 'ë' => 'e',
            'ì' | 'í' | 'î' | 'ï' => 'i',
            'ñ' => 'n',
            'ò' | 'ó' | 'ô' | 'õ' | 'ö' => 'o',
            'ù' | 'ú' | 'û' | 'ü' => 'u',
            c if c.is_alphanumeric() => c,
            _ => ' ',
        };
        if c != ' ' || !out.ends_with(' ') {
            out.push(c);
        }
    }
    if !out.ends_with(' ') {
        out.push(' ');
    }
    out
}
fn has(text: &str, list: &str) -> bool {
    list.split('|').any(|w| text.contains(&format!(" {w} ")))
}
fn begins(text: &str, list: &str) -> bool {
    list.split('|').any(|w| text.starts_with(&format!(" {w} ")))
}
/// The message without “hey NEXUS, could you please”.
fn core(text: &str) -> String {
    let mut words: Vec<&str> = text.split_whitespace().collect();
    // “How would you” begins with no polite word, so nothing of a question is lost here.
    while words.len() > 1 && POLITE.split('|').any(|p| p == words[0]) {
        words.remove(0);
    }
    format!(" {} ", words.join(" "))
}
/// “17 times 23”, “15 % of 80”, “(3+4)*2”
fn sum(text: &str) -> bool {
    let t: Vec<String> = text.to_lowercase().chars().flat_map(|c| if "+*×÷^%=()".contains(c) { vec![' ', c, ' '] } else if ",;?!".contains(c) { vec![' '] } else { vec![c] }).collect::<String>().split_whitespace().map(str::to_string).collect();
    let digit = |w: Option<&String>| w.is_some_and(|w| w.starts_with(|c: char| c.is_ascii_digit()) && w.chars().all(|c| c.is_ascii_digit() || c == '.'));
    let sign = |w: &str| matches!(w, "+" | "*" | "×" | "÷" | "^" | "%" | "/" | "x" | "times" | "plus" | "minus" | "divided" | "multiplied" | "percent" | "fois" | "moins" | "divisé" | "pourcent" | "por" | "más" | "menos" | "entre" | "mal" | "geteilt" | "minuten" | "prozent" | "vezes" | "mais" | "per" | "più" | "meno" | "mara" | "gukuba");
    (1..t.len()).any(|i| sign(&t[i]) && t[i] != "minuten" && (digit(t.get(i - 1)) || t[i - 1] == ")") && (digit(t.get(i + 1)) || t.get(i + 1).is_some_and(|w| w == "(") || digit(t.get(i + 2))))
}

/// What came before in the conversation.
#[derive(Default)]
pub struct Before<'a> {
    pub question: &'a str,
    /// Actions of the last answer.
    pub used: Vec<String>,
}
/// The actions that a message asks for, the most fitting first. Nothing means that the model should simply answer.
/// `fits` finds actions whose own words appear in the message, and says whether one of a plugin is among them.
pub fn read(text: &str, before: &Before, fits: impl Fn(&str) -> (Vec<&'static str>, bool)) -> Vec<String> {
    let all = plain(text);
    let said = core(&all);
    let count = said.split_whitespace().count();
    if count == 0 || (has(&said, THANKS) && count <= 6) {
        return vec![];
    }
    if count <= 4 && begins(&all, YES) && !before.question.is_empty() {
        return read(before.question, &Before::default(), fits);
    }
    let mut out: Vec<String> = vec![];
    let mut add = |l: &[&str]| l.iter().for_each(|n| if !out.iter().any(|o| o == n) { out.push(n.to_string()) });
    let (near, plugin) = fits(&said);
    if plugin {
        add(&near);
    }
    let know = if begins(&said, WORDS) {
        !has(&said, WRITTEN)
    } else {
        // “What is RAM?” asks for a meaning, “What is my battery at?” for a reading.
        let meaning = count <= 3 && begins(&said, "what is|what s|was ist|que es|c est quoi|o que e");
        (begins(&said, KNOW) || begins(&all, KNOW) || meaning) && !has(&said, OWN)
    };
    let game = has(&said, "game|games|chess|quiz|jeu|juego|gioco|jogo|mchezo|umukino");
    if count <= 25 && sum(text) {
        add(&["calculate", "calculate_percentage"]);
    }
    for (words, tools) in BEGIN {
        if begins(&said, words) && !(game && tools[0] == "control_media") {
            add(tools);
        }
    }
    // Somebody who pastes a long text says at its beginning or its end what is to be done with it.
    let words: Vec<&str> = all.split_whitespace().collect();
    let short = if words.len() > 45 { format!(" {} . {} ", words[..15].join(" "), words[words.len() - 15..].join(" ")) } else { all.clone() };
    if !know {
        for (words, tools) in THINGS {
            if has(&short, words) {
                add(tools);
            }
        }
    }
    if begins(&said, DO) {
        add(&near);
    }
    // “Make it seven instead” after something was done
    if out.is_empty() && !know && !before.used.is_empty() && count <= 9 {
        out = before.used.clone();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn w(t: &str) -> Vec<String> {
        read(t, &Before::default(), |_| (vec![], false))
    }
    #[test]
    fn wishes_are_told_from_questions() {
        for (t, tool) in [
            ("Remind me at 6 pm to call Aline.", "create_reminder"), ("How is my battery?", "get_battery_details"), ("Make a note: buy milk.", "create_note"), ("Open Notepad.", "open_application"),
            ("Ajoute une tâche : payer le loyer.", "create_task"), ("What's the weather in Lisbon?", "get_weather"), ("Turn the volume down", "change_volume"), ("Set a timer for 5 minutes", "start_timer"),
            ("Take a screenshot", "take_screenshot"), ("Rappelle-moi demain à 8h d'appeler maman", "create_reminder"), ("Close Chrome", "close_window"), ("When am I free tomorrow?", "find_free_time"),
            ("Mets le thème clair", "set_windows_theme"), ("How much free space is on my disk?", "list_disks"), ("Unyibutse saa kumi guhamagara Aline", "create_reminder"), ("Nikumbushe kesho saa mbili kumpigia mama", "create_reminder"),
            ("What is 17 times 23?", "calculate"), ("15% of 80", "calculate"), ("(3+4)*2", "calculate"), ("Hey NEXUS, could you please open the calculator?", "open_application"), ("Write a note that the key is under the mat", "create_note"),
            ("Quelle heure est-il à Tokyo ?", "world_time"), ("Öffne die Einstellungen", "open_application"), ("Recuérdame llamar a Ana", "create_reminder"), ("Explain why my computer is slow", "get_system_status"), ("Fungua Chrome", "open_application"), ("Play some music", "control_media"), ("What is my battery at?", "get_battery_details"), ("Click on Save", "click_control"),
        ] {
            assert!(w(t).iter().any(|x| x == tool), "{t}: {:?}", w(t));
        }
        for t in [
            "Who wrote Hamlet?", "How do I cook rice?", "What is the capital of France?", "Say hello.", "What is a prime number? One sentence.", "Why is the sky blue? One sentence.", "speak french for me", "Quelle est la capitale du Kenya ?",
            "¿Cuál es el río más largo de África?", "Wie viele Tage hat ein Jahr?", "Translate good morning into Swahili.", "Tell me a short fact about lions.", "What day is it today?", "Write a two-line poem about rain.", "Umurwa mukuru w’u Rwanda ni uwuhe?",
            "Mji mkuu wa Tanzania ni upi?", "Explain photosynthesis to a child in two sentences.", "Is 91 a prime number?", "How do I open a jar?", "Write a short email to my boss that I am sick today.", "What is the meaning of life?",
            "Explain what a window function is in SQL.", "Give me three ideas for dinner.", "Bonjour, comment ça va ?", "Muraho, amakuru?", "Thanks, that helped!", "What can you do?", "How does a battery work?", "Tell me a story about a dragon",
            "Explain how a calendar app stores its events", "Write a song about my dog", "Let us play a game", "What is RAM?", "What song won in 1974?", "What is the theme of Hamlet?", "¿Por qué es azul el cielo?", "I was born on 26/12/1999", "Who won the World Cup in 2018?", "",
        ] {
            assert!(w(t).is_empty(), "{t}: {:?}", w(t));
        }
    }
    #[test]
    fn words_inside_a_text_do_not_count() {
        let long = format!("What do you think of this? {} It was a good day.", "The battery of the car was empty and the weather was bad, so we took the bus. ".repeat(6));
        assert!(w(&long).is_empty(), "{:?}", w(&long));
        assert!(w("Translate into French: my battery is empty").is_empty() && w("Correct this: i has set a reminder for my calendar").iter().all(|x| !x.contains("battery")));
        assert!(w("Summarize my notes").contains(&"list_notes".to_string()) && w(&format!("{} Remind me of this at five.", "Some words about nothing. ".repeat(20))).contains(&"create_reminder".to_string()));
        // A sum is recognised in a short message only.
        assert!(w(&format!("{} 3 x 4", "Many words. ".repeat(40))).is_empty());
    }
    #[test]
    fn a_conversation_goes_on() {
        let b = Before { question: "Remind me to call Aline", used: vec!["create_reminder".into()] };
        let go = |t: &str| read(t, &b, |_| (vec![], false));
        assert_eq!(go("Make it 7 pm instead"), ["create_reminder"]);
        assert!(go("Thank you!").is_empty() && go("Who is the president of Rwanda?").is_empty());
        let asked = Before { question: "Remind me to call Aline", used: vec![] };
        assert_eq!(read("Yes, please", &asked, |_| (vec![], false))[0], "create_reminder");
        assert!(read("And of Italy?", &asked, |_| (vec![], false)).is_empty());
        // “Set” needs something that an action knows, and an action of a plugin only needs its words.
        assert_eq!(read("Set the wallpaper colour", &Before::default(), |_| (vec!["set_wallpaper"], false)), ["set_wallpaper"]);
        assert!(read("The wall is blue", &Before::default(), |_| (vec!["set_wallpaper"], false)).is_empty());
        assert_eq!(read("Tell me a joke", &Before::default(), |_| (vec!["fun_joke"], true)), ["fun_joke"]);
    }
    #[test]
    fn every_name_is_an_action() {
        for n in THINGS.iter().chain(BEGIN).flat_map(|x| x.1) {
            assert!(crate::tools::def(n).is_some(), "{n}");
        }
        for l in THINGS.iter().chain(BEGIN).map(|x| x.0).chain([DO, KNOW, OWN, WORDS, WRITTEN, POLITE, THANKS, YES]) {
            for x in l.split('|') {
                assert_eq!(plain(x).trim(), x, "written differently");
            }
        }
    }
}
