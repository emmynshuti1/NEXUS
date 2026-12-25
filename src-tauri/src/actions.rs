//! The wider set of desktop actions. The same rules apply as in `tools`: typed arguments, no shell, and the user's
//! permission for everything that reaches outside NEXUS.
use crate::{
    activity::{self, clip},
    automation::{self, Item},
    calc, conversations, daily, desktop,
    error::{Error, Result},
    hardware, knowledge, monitor,
    settings::Settings,
    state::AppState,
    tools::{self, Def, Risk},
    web,
};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Emitter, Manager};
use tokio_util::sync::CancellationToken;

macro_rules! defs {
    ($list:ident: $($name:literal $group:ident $risk:ident $title:literal $desc:literal [$($req:literal),*] $props:literal $words:literal;)*) => {
        pub const $list: &[Def] = &[$(Def { name: $name, title: $title, description: $desc, risk: Risk::$risk, group: stringify!($group), words: $words, props: $props, required: &[$($req),*] }),*];
    };
}

pub(crate) use defs;

defs! {
    MORE:
    // computer
    "get_hardware_info" computer Read "Read hardware details" "Processor, graphics, memory, storage and Windows version of this computer." [] "{}" "specs processor graphics gpu ram windows version model computer laptop ordinateur";
    "get_network_info" computer Private "Read network details" "Local IP address, computer name and current network speed." [] "{}" "ip address network wifi internet hostname speed réseau";
    "list_disks" computer Read "List drives" "Every drive with its used and total space." [] "{}" "disk drive storage space free usb disque";
    "run_system_check" computer Create "Check the computer" "Checks storage, memory, battery and uptime, and returns a health score with advice." [] "{}" "health slow check problem fix speed performance lent santé";
    "cancel_shutdown" computer Create "Cancel a shutdown" "Cancels a shutdown or restart that is counting down." [] "{}" "cancel shutdown restart annuler";
    "lock_computer" computer Act "Lock the computer" "Locks the Windows session." [] "{}" "lock leave away verrouiller";
    "sleep_computer" computer Act "Put the computer to sleep" "Puts the computer to sleep after three seconds." [] "{}" "sleep suspend veille";
    "shut_down_computer" computer Danger "Shut down the computer" "Shuts Windows down after one minute. It can be cancelled during that time." [] "{}" "shutdown turn off power éteindre";
    "restart_computer" computer Danger "Restart the computer" "Restarts Windows after one minute. It can be cancelled during that time." [] "{}" "restart reboot redémarrer";
    "empty_recycle_bin" computer Danger "Empty the Recycle Bin" "Permanently deletes everything in the Recycle Bin." [] "{}" "recycle bin trash empty space corbeille";
    // sound and screen
    "get_volume" sound Read "Read the volume" "Current loudness in percent and whether sound is muted." [] "{}" "volume sound loud mute son";
    "set_volume" sound Create "Change the volume" "Sets the loudness of the computer." ["percent"] r#"{"percent":{"type":"integer","description":"0 to 100"}}"# "volume sound louder quieter loud son";
    "mute_sound" sound Create "Mute or unmute" "Turns the sound off or on again." ["muted"] r#"{"muted":{"type":"boolean"}}"# "mute unmute silence sound son muet";
    "control_media" sound Create "Control music and video" "Plays, pauses or skips in the player that is currently active." ["action"] r#"{"action":{"type":"string","enum":["play_pause","next","previous","stop"]}}"# "music song video play pause next previous skip spotify youtube musique";
    "get_brightness" screen Read "Read the brightness" "Brightness of the built-in screen in percent." [] "{}" "brightness screen dim luminosité";
    "set_brightness" screen Create "Change the brightness" "Sets the brightness of the built-in screen." ["percent"] r#"{"percent":{"type":"integer","description":"5 to 100"}}"# "brightness screen dim brighter darker luminosité";
    "take_screenshot" screen Act "Take a screenshot" "Saves a picture of the whole screen in the folder Pictures, NEXUS." [] "{}" "screenshot capture screen picture écran";
    "show_desktop" screen Act "Show the desktop" "Minimises or restores all windows." [] "{}" "desktop minimise hide windows bureau";
    // programs
    "list_applications" programs Read "List installed applications" "Names of installed applications. Give part of a name to narrow the list." [] r#"{"filter":{"type":"string"}}"# "installed applications programs apps logiciels";
    "list_windows" programs Private "List open windows" "Titles and programs of the windows that are open." [] "{}" "open windows running tabs fenêtres";
    "switch_window" programs Act "Switch to a window" "Brings an open window to the front." ["name"] r#"{"name":{"type":"string","description":"Program name or part of the window title"}}"# "switch focus window bring front fenêtre";
    "close_window" programs Act "Close a window" "Asks an open window to close, like its close button. The program may still ask to save." ["name"] r#"{"name":{"type":"string","description":"Program name or part of the window title"}}"# "close quit exit window program fermer";
    "open_windows_settings" programs Act "Open Windows settings" "Opens a page of the Windows settings." ["page"] r#"{"page":{"type":"string","enum":["home","display","sound","notifications","power","storage","bluetooth","wifi","network","personalization","apps","startup","accounts","language","accessibility","privacy","update","about"]}}"# "settings bluetooth wifi display update windows paramètres";
    // web
    "search_web" web Act "Search the web" "Opens a web search in the default browser." ["query"] r#"{"query":{"type":"string"}}"# "search google web internet find online chercher";
    "read_web_page" web Act "Read a web page" "Downloads a public web page and returns its text." ["url"] r#"{"url":{"type":"string","description":"Full https address"}}"# "read website page article link url summarise http site";
    "get_weather" web Create "Get the weather" "Current weather and a four-day forecast for a town. Without a place it uses the one in the settings." [] r#"{"place":{"type":"string"}}"# "weather rain temperature forecast sunny cold umbrella météo pluie";
    "open_map" web Act "Show a place on a map" "Opens a map of a place or address in the browser." ["place"] r#"{"place":{"type":"string"}}"# "map where directions address location carte";
    "compose_email" web Act "Write an email" "Opens a new message in the default mail application. The user reviews and sends it." ["subject", "body"] r#"{"to":{"type":"string"},"subject":{"type":"string"},"body":{"type":"string"}}"# "email mail message send write courriel";
    // clipboard
    "read_clipboard" clipboard Private "Read the clipboard" "Text that is currently on the clipboard." [] "{}" "clipboard copied paste presse-papiers";
    "copy_to_clipboard" clipboard Create "Copy to the clipboard" "Puts text on the clipboard." ["text"] r#"{"text":{"type":"string"}}"# "copy clipboard copier";
    "create_password" clipboard Create "Create a password" "Creates a strong random password and puts it on the clipboard. The password itself is not shown to the model." [] r#"{"length":{"type":"integer","description":"12 to 64, normally 20"}}"# "password secure generate mot de passe";
    // files
    "list_folder" files Private "List a folder" "Files and folders inside an authorised folder. Without a path it lists the authorised folders." [] r#"{"path":{"type":"string"}}"# "folder files list contents dossier";
    "find_recent_files" files Private "Find recent files" "Files in the authorised folders that changed in the last days." [] r#"{"days":{"type":"integer","description":"1 to 60, normally 7"}}"# "recent files yesterday latest changed récents";
    "find_large_files" files Private "Find large files" "The largest files in the authorised folders." [] "{}" "large big files space size gros";
    "open_folder" files Act "Open a folder" "Opens a well-known or an authorised folder in Explorer." ["folder"] r#"{"folder":{"type":"string","description":"documents, downloads, pictures, music, videos, desktop, nexus, or a full path inside an authorised folder"}}"# "open folder downloads documents pictures dossier";
    "create_folder" files Act "Create a folder" "Creates a folder inside an authorised folder." ["parent", "name"] r#"{"parent":{"type":"string"},"name":{"type":"string"}}"# "create new folder organise dossier";
    "copy_file" files Act "Copy a file" "Copies a file to another authorised folder. Nothing is overwritten." ["path", "folder"] r#"{"path":{"type":"string"},"folder":{"type":"string"}}"# "copy duplicate file copier";
    "move_file" files Act "Move a file" "Moves a file to another authorised folder. Nothing is overwritten." ["path", "folder"] r#"{"path":{"type":"string"},"folder":{"type":"string"}}"# "move organise sort file déplacer";
    "rename_file" files Act "Rename a file" "Renames a file inside an authorised folder. The file type stays the same." ["path", "name"] r#"{"path":{"type":"string"},"name":{"type":"string"}}"# "rename name file renommer";
    // notes and tasks
    "list_notes" notes Private "List notes" "Titles and ids of the user's notes. Give words to search for." [] r#"{"query":{"type":"string"}}"# "notes note find list";
    "read_note" notes Private "Read a note" "Full text of one note." ["id"] r#"{"id":{"type":"integer"}}"# "note read open lire";
    "add_to_note" notes Create "Add to a note" "Adds text to the end of a note." ["id", "text"] r#"{"id":{"type":"integer"},"text":{"type":"string"}}"# "note add append update ajouter";
    "delete_note" notes Danger "Delete a note" "Permanently deletes a note." ["id"] r#"{"id":{"type":"integer"}}"# "note delete remove supprimer";
    "reopen_task" tasks Create "Reopen a task" "Marks a finished task as open again." ["id"] r#"{"id":{"type":"integer"}}"# "task reopen undo tâche";
    "delete_task" tasks Act "Delete a task" "Removes a task." ["id"] r#"{"id":{"type":"integer"}}"# "task delete remove tâche";
    "list_reminders" tasks Read "List reminders" "Upcoming reminders with their ids." [] "{}" "reminders upcoming alarms rappels";
    "delete_reminder" tasks Act "Delete a reminder" "Removes a reminder." ["id"] r#"{"id":{"type":"integer"}}"# "reminder delete cancel rappel";
    "start_timer" tasks Create "Start a timer" "Reminds the user after a number of minutes." ["minutes"] r#"{"minutes":{"type":"integer","description":"1 to 1440"},"label":{"type":"string"}}"# "timer minutes alarm countdown minuteur";
    "start_focus_session" tasks Create "Start a focus session" "Starts a focus countdown in NEXUS and holds back its notifications." ["minutes"] r#"{"minutes":{"type":"integer","description":"5 to 180"},"label":{"type":"string"}}"# "focus concentrate pomodoro study work concentration";
    "get_briefing" tasks Private "Prepare the daily briefing" "Today's tasks, reminders, weather and the state of the computer in one text." [] "{}" "today briefing day agenda morning plan aujourd'hui";
    // memory and history
    "remember_fact" memory Act "Remember a fact" "Keeps a fact about the user for all future conversations." ["fact"] r#"{"fact":{"type":"string"}}"# "remember memory always prefer retenir";
    "forget_fact" memory Act "Forget a fact" "Removes a remembered fact. Give words that appear in it." ["words"] r#"{"words":{"type":"string"}}"# "forget remove memory oublier";
    "search_conversations" memory Private "Search past conversations" "Finds earlier conversations by words in them." ["query"] r#"{"query":{"type":"string"}}"# "earlier previous conversation said discussed history last time";
    // NEXUS itself
    "list_workflows" nexus Read "List workflows" "Names of the user's saved workflows." [] "{}" "workflow workflows automation";
    "open_nexus_screen" nexus Create "Open a screen of NEXUS" "Shows one of the NEXUS screens." ["screen"] r#"{"screen":{"type":"string","enum":["dashboard","assistant","system","activity","settings"]}}"# "open show screen dashboard settings nexus écran";
    "change_appearance" nexus Create "Change how NEXUS looks" "Changes the theme or accent colour of NEXUS." [] r#"{"theme":{"type":"string","enum":["dark","midnight","light","system"]},"accent":{"type":"string","enum":["blue","teal","green","violet","magenta","amber"]}}"# "theme colour color dark light look appearance thème";
    "show_notification" nexus Create "Show a notification" "Shows a Windows notification with the given text." ["text"] r#"{"text":{"type":"string"}}"# "notify notification alert";
    "speak_aloud" nexus Create "Say something aloud" "Reads a certain text aloud, only when the user asks for exactly that. Replies are read by themselves, so never use it for the reply." ["text"] r#"{"text":{"type":"string"}}"# "say speak aloud voice read dire";
    // numbers
    "calculate" numbers Read "Calculate" "Exact arithmetic with + - * / ^ % mod, brackets, sqrt, round, ln, log, sin, cos, tan, pi. Use it for every calculation." ["expression"] r#"{"expression":{"type":"string","description":"For example (1250*1.18)/12"}}"# "calculate sum percent plus times divided how much total calculer combien";
    "convert_units" numbers Read "Convert units" "Converts length, weight, temperature, volume, speed, data and time units." ["value", "from", "to"] r#"{"value":{"type":"number"},"from":{"type":"string","description":"Unit symbol such as km, mi, kg, lb, c, f, l, gal, gb"},"to":{"type":"string"}}"# "convert km miles kg pounds celsius fahrenheit litres convertir";
    "date_difference" numbers Read "Count days between dates" "Days between two dates, and the weekday of the second. Without a start it counts from today." ["to"] r#"{"from":{"type":"string","description":"YYYY-MM-DD"},"to":{"type":"string","description":"YYYY-MM-DD"}}"# "days until weeks between date weekday jours";
}

pub fn int(a: &Value, k: &str) -> i64 {
    a[k].as_i64().unwrap_or(0)
}
pub async fn blocking<T: Send + 'static>(f: impl FnOnce() -> Result<T> + Send + 'static) -> Result<T> {
    tauri::async_runtime::spawn_blocking(f).await?
}

const PAGES: &[(&str, &str)] = &[
    ("home", "ms-settings:"), ("display", "ms-settings:display"), ("sound", "ms-settings:sound"), ("notifications", "ms-settings:notifications"), ("power", "ms-settings:powersleep"),
    ("storage", "ms-settings:storagesense"), ("bluetooth", "ms-settings:bluetooth"), ("wifi", "ms-settings:network-wifi"), ("network", "ms-settings:network-status"),
    ("personalization", "ms-settings:personalization"), ("apps", "ms-settings:appsfeatures"), ("startup", "ms-settings:startupapps"), ("accounts", "ms-settings:yourinfo"),
    ("language", "ms-settings:regionlanguage"), ("accessibility", "ms-settings:easeofaccess"), ("privacy", "ms-settings:privacy"), ("microphone", "ms-settings:privacy-microphone"),
    ("update", "ms-settings:windowsupdate"), ("about", "ms-settings:about"),
];
pub fn open_settings(page: &str) -> Result<()> {
    let p = PAGES.iter().find(|p| p.0 == page).ok_or_else(|| Error::invalid("Unknown settings page."))?;
    tools::shell_open(p.1)
}

/// (unit, dimension, factor to the base unit)
const UNITS: &[(&str, u8, f64)] = &[
    ("mm", 0, 0.001), ("cm", 0, 0.01), ("m", 0, 1.0), ("km", 0, 1000.0), ("in", 0, 0.0254), ("ft", 0, 0.3048), ("yd", 0, 0.9144), ("mi", 0, 1609.344), ("nmi", 0, 1852.0),
    ("mg", 1, 1e-6), ("g", 1, 0.001), ("kg", 1, 1.0), ("t", 1, 1000.0), ("oz", 1, 0.028_349_523_125), ("lb", 1, 0.453_592_37), ("st", 1, 6.350_293_18),
    ("ml", 2, 0.001), ("cl", 2, 0.01), ("l", 2, 1.0), ("m3", 2, 1000.0), ("tsp", 2, 0.004_928_921_593_75), ("tbsp", 2, 0.014_786_764_781_25), ("cup", 2, 0.236_588_236_5), ("pt", 2, 0.473_176_473), ("gal", 2, 3.785_411_784),
    ("kmh", 3, 1.0 / 3.6), ("ms", 3, 1.0), ("mph", 3, 0.447_04), ("kn", 3, 0.514_444_444_444),
    ("b", 4, 1.0), ("kb", 4, 1e3), ("mb", 4, 1e6), ("gb", 4, 1e9), ("tb", 4, 1e12), ("kib", 4, 1024.0), ("mib", 4, 1_048_576.0), ("gib", 4, 1_073_741_824.0), ("tib", 4, 1_099_511_627_776.0),
    ("s", 5, 1.0), ("min", 5, 60.0), ("h", 5, 3600.0), ("d", 5, 86_400.0), ("wk", 5, 604_800.0),
    ("m2", 6, 1.0), ("km2", 6, 1e6), ("ha", 6, 1e4), ("ac", 6, 4_046.856_422_4), ("ft2", 6, 0.092_903_04),
];
pub fn convert(v: f64, from: &str, to: &str) -> Result<f64> {
    let norm = |u: &str| {
        let u: String = u.trim().to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect();
        match u.as_str() {
            "meter" | "metre" | "meters" | "metres" => "m", "kilometer" | "kilometers" | "kilometre" | "kilometres" => "km", "mile" | "miles" => "mi", "foot" | "feet" => "ft", "inch" | "inches" => "in",
            "yard" | "yards" => "yd", "kilogram" | "kilograms" | "kilos" => "kg", "gram" | "grams" => "g", "pound" | "pounds" | "lbs" => "lb", "ounce" | "ounces" => "oz", "liter" | "liters" | "litre" | "litres" => "l",
            "gallon" | "gallons" => "gal", "cups" => "cup", "celsius" => "c", "fahrenheit" => "f", "kelvin" => "k", "second" | "seconds" | "sec" => "s", "minute" | "minutes" => "min", "hour" | "hours" | "hr" => "h",
            "day" | "days" => "d", "week" | "weeks" => "wk", "hectare" | "hectares" => "ha", "acre" | "acres" => "ac", "knots" | "knot" => "kn", "kph" => "kmh",
            _ => return u,
        }
        .to_string()
    };
    let (f, t) = (norm(from), norm(to));
    let kelvin = |u: &str, v: f64| match u { "c" => Some(v + 273.15), "f" => Some((v - 32.0) / 1.8 + 273.15), "k" => Some(v), _ => None };
    if let (Some(k), true) = (kelvin(&f, v), matches!(t.as_str(), "c" | "f" | "k")) {
        return Ok(match t.as_str() { "c" => k - 273.15, "f" => (k - 273.15) * 1.8 + 32.0, _ => k });
    }
    let unit = |u: &str| UNITS.iter().find(|x| x.0 == u);
    match (unit(&f), unit(&t)) {
        (Some(a), Some(b)) if a.1 == b.1 => Ok(v * a.2 / b.2),
        (Some(_), Some(_)) => Err(Error::invalid("Those units measure different things.")),
        _ => Err(Error::invalid("That unit is not known. Use symbols such as km, mi, kg, lb, c, f, l, gb.")),
    }
}

fn days_between(from: Option<&str>, to: &str) -> Result<String> {
    let p = |s: &str| chrono::NaiveDate::parse_from_str(s.trim(), "%Y-%m-%d").map_err(|_| Error::invalid("Use dates like 2026-01-31."));
    let a = from.filter(|f| !f.trim().is_empty()).map(p).transpose()?.unwrap_or_else(|| chrono::Local::now().date_naive());
    let b = p(to)?;
    let n = (b - a).num_days();
    Ok(format!("{n} days ({} weeks and {} days) from {a} to {b}, a {}.", n.abs() / 7, n.abs() % 7, b.format("%A")))
}

/// Characters that are easy to mistake for each other are left out.
fn password(len: usize) -> Result<String> {
    const SETS: [&[u8]; 4] = [b"abcdefghijkmnpqrstuvwxyz", b"ABCDEFGHJKLMNPQRSTUVWXYZ", b"23456789", b"!#$%&*+-=?@_"];
    let all: Vec<u8> = SETS.concat();
    let pick = |n: usize| -> Result<usize> {
        // Rejection sampling, so that no character is more likely than another.
        loop {
            let mut b = [0u8; 1];
            random(&mut b)?;
            let limit = 256 - 256 % n;
            if (b[0] as usize) < limit {
                return Ok(b[0] as usize % n);
            }
        }
    };
    loop {
        let p = (0..len).map(|_| pick(all.len()).map(|i| all[i])).collect::<Result<Vec<u8>>>()?;
        if SETS.iter().all(|s| p.iter().any(|c| s.contains(c))) {
            return Ok(String::from_utf8_lossy(&p).to_string());
        }
    }
}
fn random(b: &mut [u8]) -> Result<()> {
    use windows::Win32::Security::Cryptography::{BCryptGenRandom, BCRYPT_USE_SYSTEM_PREFERRED_RNG};
    unsafe { BCryptGenRandom(None, b, BCRYPT_USE_SYSTEM_PREFERRED_RNG) }.ok().map_err(Into::into)
}

/// An authorised folder, or a folder inside one.
pub fn folder(st: &AppState, p: &str) -> Result<PathBuf> {
    let d = knowledge::authorize(st, p)?;
    if d.is_dir() { Ok(d) } else { Err(Error::invalid("That is not a folder.")) }
}
/// Puts a file somewhere new. Existing files are kept and programs are refused.
pub fn place(st: &AppState, from: &str, dir: &Path, name: &str, moved: bool) -> Result<String> {
    let src = knowledge::authorize(st, from)?;
    if !src.is_file() {
        return Err(Error::invalid("Only single files can be moved or copied."));
    }
    let to = dir.join(name);
    if to.exists() {
        return Err(Error::invalid("A file with that name is already there. Nothing was changed."));
    }
    if moved && std::fs::rename(&src, &to).is_ok() {
        return Ok(format!("Moved to {}", to.display()));
    }
    // Another drive, or a copy. create_new refuses a file that appeared in the meantime.
    let mut out = std::fs::OpenOptions::new().write(true).create_new(true).open(&to)?;
    std::io::copy(&mut std::fs::File::open(&src)?, &mut out)?;
    if moved {
        std::fs::remove_file(&src)?;
    }
    Ok(format!("{} to {}", if moved { "Moved" } else { "Copied" }, to.display()))
}
/// A plain file or folder name: no path, no reserved device, nothing Windows would reject.
pub fn plain_name(n: &str) -> Result<String> {
    let t = n.trim().trim_end_matches(['.', ' ']);
    let stem = t.split('.').next().unwrap_or("").to_uppercase();
    let reserved = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL") || (stem.len() == 4 && (stem.starts_with("COM") || stem.starts_with("LPT")) && stem.ends_with(|c: char| c.is_ascii_digit()));
    if t.is_empty() || t.len() > 150 || reserved || t.chars().any(|c| c.is_control() || r#"<>:"/\|?*"#.contains(c)) {
        return Err(Error::invalid("That name cannot be used on Windows."));
    }
    Ok(t.into())
}

fn gather(roots: Vec<knowledge::Folder>, keep: impl Fn(&std::fs::Metadata) -> bool, rank: impl Fn(&std::fs::Metadata) -> u64) -> String {
    let mut all = vec![];
    for r in roots {
        knowledge::walk(Path::new(&r.path), &CancellationToken::new(), |p, m| {
            if keep(m) {
                all.push((rank(m), format!("{} ({:.1} MB)", p.display(), m.len() as f64 / 1e6)));
            }
            true
        });
    }
    all.sort_by_key(|x| std::cmp::Reverse(x.0));
    all.truncate(30);
    if all.is_empty() { "No matching files in the authorised folders.".into() } else { all.into_iter().map(|x| x.1).collect::<Vec<_>>().join("\n") }
}

/// Where pictures of the screen are kept.
pub fn save_screenshot(app: &AppHandle) -> Result<PathBuf> {
    save_screenshot_in(&app.path().picture_dir()?)
}
pub fn save_screenshot_in(pictures: &Path) -> Result<PathBuf> {
    let dir = pictures.join("NEXUS");
    std::fs::create_dir_all(&dir)?;
    let p = dir.join(format!("Screenshot {}.png", chrono::Local::now().format("%Y-%m-%d %H-%M-%S")));
    std::fs::write(&p, desktop::capture()?)?;
    Ok(p)
}

pub fn start_focus(app: &AppHandle, minutes: i64, label: &str) -> Result<i64> {
    if !(1..=240).contains(&minutes) {
        return Err(Error::invalid("A focus session lasts between 1 and 240 minutes."));
    }
    let st = app.state::<AppState>();
    let end = crate::db::now() + minutes * 60_000;
    st.focus_until.store(end, std::sync::atomic::Ordering::Relaxed);
    let label = clip(label, 80);
    app.emit("focus", json!({"until": end, "minutes": minutes, "label": label}))?;
    activity::info(app, "user", "task", "target", "Focus session started", format!("{minutes} min"));
    Ok(end)
}
/// Ends the session. The minutes count only when it ran to the end.
pub fn end_focus(app: &AppHandle, minutes: i64, label: &str, finished: bool) -> Result<()> {
    let st = app.state::<AppState>();
    if st.focus_until.swap(0, std::sync::atomic::Ordering::Relaxed) == 0 {
        return Ok(());
    }
    if finished {
        let m = minutes.clamp(1, 240);
        st.db.lock().execute("INSERT INTO focus(started_at,minutes,label) VALUES(?1,?2,?3)", rusqlite::params![crate::db::now() - m * 60_000, m, clip(label, 80)])?;
        crate::notify(app, "Focus session finished", if label.trim().is_empty() { "Time for a break." } else { label });
        activity::info(app, "nexus", "task", "check", "Focus session finished", format!("{m} min"));
    }
    app.emit("focus", Value::Null)?;
    Ok(())
}

pub async fn run(app: &AppHandle, name: &str, a: &Value) -> Result<String> {
    let st = app.state::<AppState>();
    let s = |k: &str| a[k].as_str().unwrap_or("").trim().to_string();
    let changed = |what: &str| app.emit("changed", what);
    Ok(match name {
        "get_hardware_info" => {
            let h = blocking(hardware::read).await?;
            let gb = |b: u64| format!("{:.0} GB", b as f64 / 1_073_741_824.0);
            format!(
                "Windows: {} (build {})\nProcessor: {}, {} cores, {} threads\nMemory: {}{}\nGraphics: {}\nStorage: {}, {} free",
                h.os, h.os_build, h.cpu, h.cores, h.threads, gb(h.ram_total), h.ram_type.map_or(String::new(), |t| format!(" {t}")),
                h.gpus.iter().map(|g| g.name.clone()).collect::<Vec<_>>().join(", "), gb(h.storage_total), gb(h.storage_free)
            )
        }
        "get_network_info" => {
            let n = st.snap();
            let r = |v: f64| format!("{:.2} MB/s", v / 1_048_576.0);
            format!(
                "Local address: {}\nComputer name: {}\nReceiving: {}\nSending: {}",
                hardware::local_ip().unwrap_or_else(|| "not connected".into()), sysinfo::System::host_name().unwrap_or_default(), r(n.as_ref().map_or(0.0, |s| s.net_down)), r(n.map_or(0.0, |s| s.net_up))
            )
        }
        "list_disks" => {
            let v = blocking(|| Ok(monitor::volumes())).await?;
            v.iter().map(|d| format!("{} {}: {:.1} of {:.1} GB used{}", d.mount, d.name, d.used as f64 / 1_073_741_824.0, d.total as f64 / 1_073_741_824.0, if d.removable { ", removable" } else { "" })).collect::<Vec<_>>().join("\n")
        }
        "run_system_check" => {
            monitor::system_check(app, "nexus");
            let f = daily::health(st.snap().as_ref(), desktop::recycle_bin().map_or(0, |b| b.1));
            let list = f.iter().map(|f| format!("- {}: {}", f.title, f.value)).collect::<Vec<_>>().join("\n");
            format!("Health score: {} of 100\n{}\n\n{}", daily::score(&f), if list.is_empty() { "Nothing needs attention." } else { &list }, tools::status_text(&st))
        }
        "cancel_shutdown" => {
            blocking(desktop::cancel_power_off).await?;
            "The shutdown was cancelled.".into()
        }
        "lock_computer" => {
            desktop::lock()?;
            "The computer is locked.".into()
        }
        "sleep_computer" => {
            desktop::sleep(false)?;
            "The computer goes to sleep in three seconds.".into()
        }
        "shut_down_computer" | "restart_computer" => {
            let again = name == "restart_computer";
            blocking(move || desktop::power_off(again)).await?;
            format!("The computer {} in one minute. This can still be cancelled.", if again { "restarts" } else { "shuts down" })
        }
        "empty_recycle_bin" => {
            let (n, b) = desktop::recycle_bin()?;
            if n == 0 {
                return Ok("The Recycle Bin is already empty.".into());
            }
            blocking(desktop::empty_recycle_bin).await?;
            format!("Deleted {n} items and freed {:.1} MB.", b as f64 / 1e6)
        }
        "get_volume" => {
            let (v, m) = desktop::volume()?;
            format!("Volume {v}%{}", if m { ", muted" } else { "" })
        }
        "set_volume" => {
            desktop::set_volume(int(a, "percent"))?;
            format!("Volume set to {}%.", desktop::volume()?.0)
        }
        "mute_sound" => {
            let on = a["muted"] == true;
            desktop::set_mute(on)?;
            if on { "Sound is muted." } else { "Sound is on." }.into()
        }
        "control_media" => {
            desktop::media(&s("action"))?;
            "Sent to the active player.".into()
        }
        "get_brightness" => format!("Brightness {}%", desktop::brightness()?),
        "set_brightness" => {
            desktop::set_brightness(int(a, "percent"))?;
            format!("Brightness set to {}%.", int(a, "percent").clamp(5, 100))
        }
        "take_screenshot" => {
            let h = app.clone();
            format!("Saved {}", blocking(move || save_screenshot(&h)).await?.display())
        }
        "show_desktop" => {
            desktop::show_desktop()?;
            "Done.".into()
        }
        "list_applications" => {
            let f = s("filter").to_lowercase();
            let mut n: Vec<String> = blocking(|| Ok(tools::installed_apps())).await?.into_iter().map(|a| a.0).filter(|n| f.is_empty() || n.to_lowercase().contains(&f)).collect();
            n.sort_by_key(|n| n.to_lowercase());
            n.dedup();
            n.truncate(150);
            if n.is_empty() { "No installed application matches.".into() } else { n.join("\n") }
        }
        "list_windows" => {
            let w = desktop::windows();
            if w.is_empty() { "No windows are open.".into() } else { w.iter().map(|w| format!("{}: {}{}", w.program, clip(&w.title, 120), if w.minimized { " (minimised)" } else { "" })).collect::<Vec<_>>().join("\n") }
        }
        "switch_window" => format!("Switched to {}", desktop::focus(&s("name"))?),
        "close_window" => format!("Asked “{}” to close.", desktop::close(&s("name"))?),
        "open_windows_settings" => {
            open_settings(&s("page"))?;
            "The settings page is open.".into()
        }
        "search_web" => {
            let u = reqwest::Url::parse_with_params("https://www.google.com/search", [("q", s("query"))]).map_err(|_| Error::invalid("That search is not valid."))?;
            tools::open_url(app, u.as_str())?;
            "The search is open in the browser. Its results are not visible to you.".into()
        }
        "open_map" => {
            let u = reqwest::Url::parse_with_params("https://www.google.com/maps/search/?api=1", [("query", s("place"))]).map_err(|_| Error::invalid("That place is not valid."))?;
            tools::open_url(app, u.as_str())?;
            "The map is open in the browser.".into()
        }
        "read_web_page" => web::page(&st, &s("url")).await?,
        "get_weather" => {
            let p = Some(s("place")).filter(|p| !p.is_empty()).unwrap_or_else(|| st.cfg().weather_place);
            if p.is_empty() {
                return Err(Error::invalid("No place is known. Ask the user for their town, or let them set it in Settings, General."));
            }
            web::weather(&st, &p).await?.words()
        }
        "compose_email" => {
            use tauri_plugin_opener::OpenerExt;
            app.opener().open_url(mailto(&s("to"), &s("subject"), a["body"].as_str().unwrap_or(""))?, None::<&str>).map_err(|_| Error::Other("Windows has no mail application set up.".into()))?;
            "A new message is open for the user to review and send.".into()
        }
        "read_clipboard" => {
            let t = desktop::clipboard()?;
            if t.is_empty() { "There is no text on the clipboard.".into() } else { t.chars().take(20_000).collect() }
        }
        "copy_to_clipboard" => {
            desktop::set_clipboard(a["text"].as_str().unwrap_or(""))?;
            "Copied.".into()
        }
        "create_password" => {
            let n = a["length"].as_i64().unwrap_or(20).clamp(12, 64) as usize;
            desktop::set_clipboard(&password(n)?)?;
            format!("A password with {n} characters is on the clipboard.")
        }
        "list_folder" => {
            if s("path").is_empty() {
                let f = knowledge::folders(&st)?;
                return Ok(f.iter().map(|f| f.path.clone()).collect::<Vec<_>>().join("\n"));
            }
            let d = folder(&st, &s("path"))?;
            let mut l: Vec<(bool, String)> = std::fs::read_dir(&d)?
                .flatten()
                .filter_map(|e| {
                    let m = e.metadata().ok()?;
                    let n = e.file_name().to_string_lossy().to_string();
                    Some((m.is_file(), if m.is_dir() { format!("[folder] {n}") } else { format!("{n} ({} KB)", m.len().div_ceil(1024)) }))
                })
                .collect();
            l.sort();
            let more = l.len().saturating_sub(200);
            let t = l.into_iter().take(200).map(|x| x.1).collect::<Vec<_>>().join("\n");
            if more > 0 { format!("{t}\n[{more} more]") } else if t.is_empty() { "The folder is empty.".into() } else { t }
        }
        "find_recent_files" => {
            let days = a["days"].as_i64().unwrap_or(7).clamp(1, 60) as u64;
            let roots = knowledge::folders(&st)?;
            blocking(move || {
                let since = std::time::SystemTime::now() - std::time::Duration::from_secs(days * 86_400);
                let at = |m: &std::fs::Metadata| m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
                Ok(gather(roots, |m| m.modified().is_ok_and(|t| t >= since), at))
            })
            .await?
        }
        "find_large_files" => {
            let roots = knowledge::folders(&st)?;
            blocking(move || Ok(gather(roots, |m| m.len() > 5_000_000, |m| m.len()))).await?
        }
        "open_folder" => {
            let p = app.path();
            let d = match s("folder").to_lowercase().as_str() {
                "documents" => p.document_dir()?,
                "downloads" => p.download_dir()?,
                "pictures" => p.picture_dir()?,
                "music" => p.audio_dir()?,
                "videos" => p.video_dir()?,
                "desktop" => p.desktop_dir()?,
                "nexus" => p.document_dir()?.join("NEXUS"),
                _ => folder(&st, &s("folder"))?,
            };
            if !d.is_dir() {
                return Err(Error::NotFound("That folder does not exist yet.".into()));
            }
            tools::shell_open(&d.to_string_lossy())?;
            format!("Opened {}", d.display())
        }
        "create_folder" => {
            let d = folder(&st, &s("parent"))?.join(plain_name(&s("name"))?);
            std::fs::create_dir(&d).map_err(|e| if e.kind() == std::io::ErrorKind::AlreadyExists { Error::invalid("That folder already exists.") } else { e.into() })?;
            format!("Created {}", d.display())
        }
        "copy_file" | "move_file" => {
            let src = PathBuf::from(s("path"));
            let n = src.file_name().map(|n| n.to_string_lossy().to_string()).ok_or_else(|| Error::invalid("Give the full path of a file."))?;
            place(&st, &s("path"), &folder(&st, &s("folder"))?, &n, name == "move_file")?
        }
        "rename_file" => {
            let src = knowledge::authorize(&st, &s("path"))?;
            let old = src.extension().map(|e| e.to_string_lossy().to_string()).unwrap_or_default();
            let mut n = plain_name(&s("name"))?;
            // A new ending could turn a document into a program.
            if !old.is_empty() && !n.to_lowercase().ends_with(&format!(".{}", old.to_lowercase())) {
                n = format!("{n}.{old}");
            } else if old.is_empty() && n.contains('.') {
                return Err(Error::invalid("The file type cannot be changed."));
            }
            place(&st, &s("path"), src.parent().unwrap_or(&src), &n, true)?;
            format!("Renamed to {n}")
        }
        "list_notes" => {
            let q = s("query").to_lowercase();
            let l = automation::items(&st, "notes")?;
            let l: Vec<String> = l.iter().filter(|n| q.is_empty() || format!("{} {}", n.title, n.body).to_lowercase().contains(&q)).take(60).map(|n| format!("{}: {}", n.id, n.title)).collect();
            if l.is_empty() { "No notes match.".into() } else { l.join("\n") }
        }
        "read_note" => {
            let n = note(&st, int(a, "id"))?;
            format!("{}\n\n{}", n.title, clip_long(&n.body))
        }
        "add_to_note" => {
            let n = note(&st, int(a, "id"))?;
            let body = if n.body.is_empty() { s("text") } else { format!("{}\n{}", n.body.trim_end(), s("text")) };
            automation::save_item(&st, "notes", &Item { body, ..n })?;
            changed("notes")?;
            "Added to the note.".into()
        }
        "delete_note" => {
            let n = note(&st, int(a, "id"))?;
            automation::delete_item(&st, "notes", n.id)?;
            changed("notes")?;
            format!("Deleted the note “{}”.", n.title)
        }
        "reopen_task" => format!("Reopened: {}", automation::update_task(app, int(a, "id"), "pending")?.title),
        "delete_task" => {
            let id = int(a, "id");
            let t = automation::tasks(&st, None, None)?.into_iter().find(|t| t.id == id).ok_or_else(|| Error::NotFound("That task no longer exists.".into()))?;
            automation::delete_item(&st, "tasks", id)?;
            changed("tasks")?;
            format!("Deleted the task “{}”.", t.title)
        }
        "list_reminders" => {
            let at = |t: i64| chrono::DateTime::from_timestamp_millis(t).map(|d| d.with_timezone(&chrono::Local).format("%Y-%m-%d %H:%M").to_string()).unwrap_or_default();
            let l: Vec<String> = automation::reminders(&st)?.iter().filter(|r| !r.done).take(50).map(|r| format!("{}: {} at {}{}", r.id, r.text, at(r.due_at), if r.repeat == "none" { String::new() } else { format!(", {}", r.repeat) })).collect();
            if l.is_empty() { "There are no reminders.".into() } else { l.join("\n") }
        }
        "delete_reminder" => {
            let id = int(a, "id");
            if !automation::reminders(&st)?.iter().any(|r| r.id == id) {
                return Err(Error::NotFound("That reminder no longer exists.".into()));
            }
            automation::delete_item(&st, "reminders", id)?;
            changed("reminders")?;
            "The reminder was deleted.".into()
        }
        "start_timer" => {
            let m = int(a, "minutes");
            if !(1..=1440).contains(&m) {
                return Err(Error::invalid("A timer runs between 1 and 1440 minutes."));
            }
            let l = Some(s("label")).filter(|l| !l.is_empty()).unwrap_or_else(|| "Time is up".into());
            automation::add_reminder(&st, &l, crate::db::now() + m * 60_000, "none")?;
            changed("reminders")?;
            format!("The timer rings in {m} minutes.")
        }
        "start_focus_session" => {
            start_focus(app, int(a, "minutes").clamp(5, 180), &s("label"))?;
            "The focus session has started.".into()
        }
        "get_briefing" => {
            let p = st.cfg().weather_place;
            let w = if p.is_empty() { None } else { web::weather(&st, &p).await.ok() };
            daily::briefing(&st, w)?.words()
        }
        "remember_fact" => {
            automation::save_item(&st, "memories", &Item { title: s("fact"), ..Default::default() })?;
            changed("memories")?;
            "I will remember that.".into()
        }
        "forget_fact" => {
            let w = s("words").to_lowercase();
            let hits: Vec<Item> = automation::items(&st, "memories")?.into_iter().filter(|m| m.title.to_lowercase().contains(&w)).collect();
            match hits.as_slice() {
                [] => return Err(Error::NotFound("Nothing remembered contains those words.".into())),
                [one] => {
                    automation::delete_item(&st, "memories", one.id)?;
                    changed("memories")?;
                    format!("Forgotten: {}", one.title)
                }
                many => return Err(Error::invalid(format!("Several facts match. Be more precise: {}", many.iter().map(|m| m.title.as_str()).collect::<Vec<_>>().join("; ")))),
            }
        }
        "search_conversations" => {
            let q = s("query");
            let mut out = vec![];
            for c in conversations::list(&st, Some(&q))?.into_iter().filter(|c| !c.temporary).take(5) {
                let hit = conversations::messages(&st, c.id, None, 200)?.into_iter().rev().find(|m| m.content.to_lowercase().contains(&q.to_lowercase()));
                out.push(format!("{}{}", c.title, hit.map_or(String::new(), |m| format!("\n  {}: {}", m.role, clip(&m.content, 400)))));
            }
            if out.is_empty() { "No earlier conversation matches.".into() } else { out.join("\n\n") }
        }
        "list_workflows" => {
            let w = automation::workflows(&st)?;
            if w.is_empty() { "There are no saved workflows.".into() } else { w.iter().map(|w| format!("{} ({} steps) {}", w.name, w.steps.len(), w.description)).collect::<Vec<_>>().join("\n") }
        }
        "open_nexus_screen" => {
            app.emit_to("main", "navigate", s("screen"))?;
            "The screen is open.".into()
        }
        "change_appearance" => {
            let c = st.cfg();
            let pick = |k: &str, old: &str| Some(s(k)).filter(|v| !v.is_empty()).unwrap_or_else(|| old.to_string());
            let new = Settings { theme: pick("theme", &c.theme), accent: pick("accent", &c.accent), ..c.clone() };
            crate::apply_settings(app, new)?;
            "The appearance has changed.".into()
        }
        "show_notification" => {
            crate::notify(app, "NEXUS", &s("text"));
            "The notification was sent.".into()
        }
        "speak_aloud" => {
            crate::say_in_one(app, s("text"))?;
            "Speaking.".into()
        }
        "calculate" => format!("{} = {}", s("expression"), calc::eval(&s("expression"))?),
        "convert_units" => {
            let v = a["value"].as_f64().unwrap_or(0.0);
            let r = convert(v, &s("from"), &s("to"))?;
            format!("{v} {} = {} {}", s("from"), format!("{r:.8e}").parse::<f64>().unwrap_or(r), s("to"))
        }
        "date_difference" => days_between(a["from"].as_str(), &s("to"))?,
        _ => return crate::extra::run(app, name, a).await,
    })
}

pub fn note(st: &AppState, id: i64) -> Result<Item> {
    automation::items(st, "notes")?.into_iter().find(|n| n.id == id).ok_or_else(|| Error::NotFound("That note no longer exists.".into()))
}
pub fn clip_long(s: &str) -> String {
    s.chars().take(30_000).collect()
}
/// Spaces must be %20 here. Mail applications show the + of ordinary form encoding literally.
fn mailto(to: &str, subject: &str, body: &str) -> Result<String> {
    if !to.is_empty() && (to.len() > 300 || !to.contains('@') || to.chars().any(|c| c.is_whitespace() || c.is_control() || "?&#%<>\"".contains(c))) {
        return Err(Error::invalid("That is not a valid email address."));
    }
    let enc = |s: &str| s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect::<String>();
    Ok(format!("mailto:{to}?subject={}&body={}", enc(&clip(subject, 200)), enc(&body.replace("\r\n", "\n").replace('\n', "\r\n").chars().take(1500).collect::<String>())))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Db;
    fn state() -> (tempfile::TempDir, AppState) {
        let d = tempfile::tempdir().unwrap();
        let st = AppState::new(Db::open(&d.path().join("t.db")).unwrap().0, d.path().into());
        (d, st)
    }
    #[test]
    fn units() {
        let near = |a: Result<f64>, b: f64| assert!((a.unwrap() - b).abs() < 1e-6 * b.abs().max(1.0));
        near(convert(10.0, "km", "miles"), 6.213_711_922);
        near(convert(100.0, "°C", "fahrenheit"), 212.0);
        near(convert(5.0, "km/h", "m/s"), 1.388_888_889);
        near(convert(1.0, "GiB", "MB"), 1_073.741_824);
        assert!(convert(1.0, "kg", "km").is_err() && convert(1.0, "parsec", "km").is_err() && convert(1.0, "c", "kg").is_err());
    }
    #[test]
    fn dates() {
        assert!(days_between(Some("2026-12-24"), "2027-01-01").unwrap().starts_with("8 days (1 weeks and 1 days)"));
        assert!(days_between(None, "tomorrow").is_err());
    }
    #[test]
    fn passwords_are_strong_and_different() {
        let (a, b) = (password(20).unwrap(), password(20).unwrap());
        assert!(a.len() == 20 && a != b && a.chars().any(|c| c.is_ascii_digit()) && !a.contains(['O', '0', 'l', '1', 'I']));
    }
    #[test]
    fn mail_addresses_cannot_carry_extra_fields() {
        assert_eq!(mailto("a@b.c", "Hi you", "é\nx").unwrap(), "mailto:a@b.c?subject=Hi%20you&body=%C3%A9%0D%0Ax");
        assert!(mailto("a@b.c?bcc=x@y.z", "", "").is_err() && mailto("nobody", "", "").is_err());
        assert!(mailto("", "a&bcc=x", "").unwrap().contains("a%26bcc%3Dx"));
    }
    #[test]
    fn files_stay_inside_and_are_never_overwritten() {
        let (_d, st) = state();
        let root = tempfile::tempdir().unwrap();
        let out = tempfile::tempdir().unwrap();
        knowledge::add(&st, root.path()).unwrap();
        let p = |n: &str| root.path().join(n).to_string_lossy().to_string();
        std::fs::create_dir(p("sub")).unwrap();
        std::fs::write(p("a.txt"), "one").unwrap();
        std::fs::write(out.path().join("secret.txt"), "no").unwrap();
        let sub = folder(&st, &p("sub")).unwrap();
        assert!(place(&st, &p("a.txt"), &sub, "a.txt", false).is_ok());
        assert!(place(&st, &p("a.txt"), &sub, "a.txt", true).is_err() && root.path().join("a.txt").exists());
        assert!(place(&st, &p("a.txt"), &sub, "b.txt", true).is_ok() && !root.path().join("a.txt").exists());
        assert!(folder(&st, &out.path().to_string_lossy()).is_err());
        assert_eq!(place(&st, &out.path().join("secret.txt").to_string_lossy(), &sub, "s.txt", false).unwrap_err().code(), "denied");
        assert_eq!(place(&st, &p("sub\\..\\..\\x"), &sub, "s", false).unwrap_err().code(), "not_found");
        for bad in ["..", "a/b", "a\\b", "nul", "COM1.txt", "a:b", ""] {
            assert!(plain_name(bad).is_err(), "{bad}");
        }
    }
    #[test]
    fn settings_pages_match_the_schema() {
        let d = tools::def("open_windows_settings").unwrap();
        for p in tools::schema(d)["properties"]["page"]["enum"].as_array().unwrap() {
            assert!(PAGES.iter().any(|x| x.0 == p));
        }
    }
}
