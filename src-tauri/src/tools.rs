//! The only actions a model can request. Model output never reaches a shell: it selects an entry from this registry,
//! its arguments are checked against the entry's schema, and the user's permission decides whether it runs.
use crate::{
    activity,
    automation::{self, Item},
    documents,
    error::{Error, Result},
    knowledge,
    monitor,
    providers::ToolSpec,
    state::AppState,
};
use serde::Serialize;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Emitter, Manager};
use tokio_util::sync::CancellationToken;
use windows::{
    core::{Interface, HSTRING, PCWSTR},
    Win32::{
        System::Com::{CoInitializeEx, CoTaskMemFree, CoUninitialize, COINIT_APARTMENTTHREADED},
        UI::{
            Shell::{
                BHID_EnumItems, IEnumShellItems, IShellItem, SHCreateItemFromParsingName, SHFileOperationW, ShellExecuteW, FOF_ALLOWUNDO,
                FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT, FO_DELETE, SHFILEOPSTRUCTW, SIGDN, SIGDN_NORMALDISPLAY, SIGDN_PARENTRELATIVEPARSING,
            },
            WindowsAndMessaging::SW_SHOWNORMAL,
        },
    },
};

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Risk {
    /// Reads information that is not personal.
    Read,
    /// Reads the user's own files. Asks when the answer would travel to an online provider.
    Private,
    /// Stays inside NEXUS or is undone in a moment, such as the volume.
    Create,
    /// Acts outside NEXUS.
    Act,
    /// Cannot be set to run without asking.
    Danger,
}

pub struct Def {
    pub name: &'static str,
    pub title: &'static str,
    pub description: &'static str,
    pub risk: Risk,
    pub group: &'static str,
    /// Further words, in English and French, by which a request for this action is recognised.
    pub words: &'static str,
    pub props: &'static str,
    pub required: &'static [&'static str],
}

const TOOLS: &[Def] = &[
    Def { name: "get_system_status", title: "Read system status", risk: Risk::Read, group: "computer", words: "cpu memory ram battery status slow temperature uptime état", required: &[], props: "{}",
        description: "Current CPU, memory, disk, battery, network and uptime readings of this computer. Use it for any question about how the computer is doing." },
    Def { name: "list_processes", title: "List running programs", risk: Risk::Read, group: "computer", words: "running programs processes memory cpu using processus", required: &[], props: "{}",
        description: "Running programs with their CPU and memory use, largest memory first." },
    Def { name: "open_application", title: "Open an application", risk: Risk::Act, group: "programs", words: "open launch start run app program ouvrir lancer", required: &["name"],
        props: r#"{"name":{"type":"string","description":"Application name as shown in the Start menu, for example Notepad"}}"#,
        description: "Opens an installed application from the Start menu." },
    Def { name: "open_url", title: "Open a web page", risk: Risk::Act, group: "web", words: "open website link url http site ouvrir", required: &["url"],
        props: r#"{"url":{"type":"string","description":"Full http or https address"}}"#, description: "Opens a web page in the default browser." },
    Def { name: "open_calendar", title: "Open the calendar", risk: Risk::Create, group: "tasks", words: "calendar agenda calendrier", required: &[], props: "{}", description: "Shows the NEXUS calendar with tasks and reminders." },
    Def { name: "find_files", title: "Find files", risk: Risk::Private, group: "files", words: "find file where fichier trouver", required: &["query"],
        props: r#"{"query":{"type":"string","description":"Part of a file name"}}"#, description: "Finds files by name inside the folders the user has authorised." },
    Def { name: "search_documents", title: "Search documents", risk: Risk::Private, group: "files", words: "document search inside pdf word chercher", required: &["query"],
        props: r#"{"query":{"type":"string","description":"Words to look for"}}"#, description: "Searches the text of documents in the folders the user has authorised. Returns matching excerpts." },
    Def { name: "read_file", title: "Read a file", risk: Risk::Private, group: "files", words: "read file document summarise lire", required: &["path"],
        props: r#"{"path":{"type":"string","description":"Full path, as returned by find_files or search_documents"}}"#,
        description: "Reads a text, code, PDF or Word file inside an authorised folder." },
    Def { name: "open_file", title: "Open a file", risk: Risk::Act, group: "files", words: "open file document ouvrir", required: &["path"],
        props: r#"{"path":{"type":"string","description":"Full path inside an authorised folder"}}"#, description: "Opens a file in its default application. Programs and scripts are refused." },
    Def { name: "create_note", title: "Create a note", risk: Risk::Create, group: "notes", words: "note write down save noter", required: &["title"],
        props: r#"{"title":{"type":"string"},"body":{"type":"string"}}"#, description: "Saves a note in NEXUS." },
    Def { name: "create_task", title: "Create a task", risk: Risk::Create, group: "tasks", words: "task todo add plan tâche", required: &["title"],
        props: r#"{"title":{"type":"string"},"detail":{"type":"string"},"due":{"type":"string","description":"Optional local date and time, YYYY-MM-DDTHH:MM"}}"#,
        description: "Adds a task to the mission timeline." },
    Def { name: "list_tasks", title: "List tasks", risk: Risk::Read, group: "tasks", words: "tasks todo list tâches", required: &[], props: "{}", description: "Lists the user's tasks with their ids and status." },
    Def { name: "complete_task", title: "Complete a task", risk: Risk::Create, group: "tasks", words: "task done finished complete terminée", required: &["id"],
        props: r#"{"id":{"type":"integer","description":"Task id from list_tasks"}}"#, description: "Marks a task as completed." },
    Def { name: "create_reminder", title: "Create a reminder", risk: Risk::Create, group: "tasks", words: "remind reminder tomorrow later rappelle rappel", required: &["text", "when"],
        props: r#"{"text":{"type":"string"},"when":{"type":"string","description":"Local date and time, YYYY-MM-DDTHH:MM"},"repeat":{"type":"string","enum":["none","daily","weekly"]}}"#,
        description: "Creates a reminder that shows a Windows notification at the given time." },
    Def { name: "write_document", title: "Write a document", risk: Risk::Act, group: "files", words: "write document file report save letter csv rédiger", required: &["name", "content"],
        props: r#"{"name":{"type":"string","description":"File name ending in .md, .txt, .html or .csv"},"content":{"type":"string"}}"#,
        description: "Creates a new document in the NEXUS folder inside Documents. Existing files are never overwritten." },
    Def { name: "run_workflow", title: "Run a workflow", risk: Risk::Act, group: "nexus", words: "workflow run automation routine", required: &["name"],
        props: r#"{"name":{"type":"string"}}"#, description: "Runs one of the user's saved workflows by name." },
    Def { name: "delete_file", title: "Delete a file", risk: Risk::Danger, group: "files", words: "delete remove file supprimer", required: &["path"],
        props: r#"{"path":{"type":"string","description":"Full path inside an authorised folder"}}"#, description: "Moves a file to the Recycle Bin." },
];

pub fn schema(d: &Def) -> Value {
    json!({"type":"object","properties": serde_json::from_str::<Value>(d.props).unwrap_or_default(), "required": d.required, "additionalProperties": false})
}
pub fn def(name: &str) -> Option<&'static Def> {
    all().find(|d| d.name == name)
}
pub fn all() -> impl Iterator<Item = &'static Def> {
    TOOLS.iter().chain(crate::actions::MORE).chain(crate::extra::EXTRA).chain(crate::more::MORE2).chain(crate::calendar::TOOLS).chain(crate::plugins::defs())
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Permission {
    Allow,
    Ask,
    Deny,
}

pub fn permission(d: &Def, chosen: Option<&str>, cloud: bool) -> Permission {
    let p = match (chosen, d.risk) {
        (Some("deny"), _) => return Permission::Deny,
        (_, Risk::Danger) => return Permission::Ask,
        (Some("allow"), _) => Permission::Allow,
        (Some("ask"), _) => Permission::Ask,
        (_, Risk::Act) => Permission::Ask,
        _ => Permission::Allow,
    };
    // An explicit "allow" is honoured. The default is not enough to send personal files to a provider.
    if d.risk == Risk::Private && cloud && chosen != Some("allow") { Permission::Ask } else { p }
}

/// Actions a small model is always told about.
const CORE: &[&str] = &["get_system_status", "open_application", "create_task", "create_reminder", "create_note", "calculate"];
const STEPS: &[&str] = &["read_window", "click_control", "fill_field", "type_text", "press_keys", "scroll_window"];
const LOCAL_MAX: usize = 16;
const EXTRA_MAX: usize = 4;
/// Online models read quickly, but every description is sent with every message. Some services also refuse more than 128.
const CLOUD_MAX: usize = 44;
/// Two helpers with which an online model reaches every other action. They are resolved in `chat` and never run themselves.
pub const FIND: &str = "find_actions";
pub const USE: &str = "use_action";

/// How well an action fits what the user wrote. Whole words count, and so do their beginnings.
pub fn relevance(d: &Def, topic: &[String]) -> usize {
    let own: Vec<String> = split(&format!("{} {} {}", d.name.replace('_', " "), d.title, d.words));
    topic.iter().map(|t| if own.contains(t) { 3 } else { usize::from(t.len() >= 5 && own.iter().any(|o| o.len() >= 4 && (o.starts_with(t.as_str()) || t.starts_with(o.as_str())))) }).sum()
}
pub fn split(s: &str) -> Vec<String> {
    // Words that stand in every sentence say nothing about what is wanted.
    const COMMON: &[&str] = &[
        "the", "and", "for", "you", "can", "with", "this", "that", "what", "how", "please", "are", "from", "of", "is", "in", "on", "to", "an", "or", "it", "its", "me", "my", "do", "does", "be", "by", "if", "as", "at", "so", "we", "was", "which", "who", "why",
        "there", "about", "tell", "your", "not", "but", "has", "have", "would", "could", "should", "one", "short", "answer", "question", "sentence", "une", "un", "des", "les", "le", "la", "de", "du", "est", "que", "qui", "pour", "dans", "sur", "et", "en", "ce", "cette", "mon", "ma",
    ];
    let mut v: Vec<String> = s.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| w.chars().count() > 1 && !COMMON.contains(w)).map(str::to_string).collect();
    v.sort();
    v.dedup();
    v
}

/// Which actions can be used at all right now. Denied ones are not even mentioned to a model.
pub fn usable(st: &AppState) -> impl Fn(&Def) -> bool {
    let c = st.cfg();
    let has_folders = knowledge::folders(st).is_ok_and(|f| !f.is_empty()) || !st.picked.lock().unwrap_or_else(|p| p.into_inner()).is_empty();
    move |d: &Def| {
        permission(d, c.tool_permissions.get(d.name).map(String::as_str), false) != Permission::Deny
            && (has_folders || d.group != "files" || matches!(d.name, "write_document" | "open_folder" | "add_to_document") || crate::more::FREE.contains(&d.name))
            && !(c.local_only && (crate::extra::ONLINE.contains(&d.name) || crate::plugins::online(d.name)))
    }
}
/// Tools offered to the model: those that fit the topic. An online model can look up all others by itself. A small
/// local model would only be confused by that, and describing everything would fill its context and slow every reply.
pub fn offered(st: &AppState, topic: &str, cloud: bool) -> Vec<ToolSpec> {
    if !st.cfg().tools_enabled {
        return vec![];
    }
    let words = split(topic);
    let mut rank: Vec<(usize, &Def)> = all().filter(|d| usable(st)(d)).map(|d| (relevance(d, &words) * 10 + usize::from(CORE.contains(&d.name)) * 5, d)).filter(|x| x.0 > 0).collect();
    rank.sort_by_key(|x| std::cmp::Reverse(x.0));
    // Working in another program is a chain of steps. Whoever is told about one of them needs the others as well.
    // “Write a poem” is not such a wish, so for a small model those two words alone do not count,
    // nor does a part of a word, such as “drag” in “dragon”.
    let plain: Vec<String> = words.iter().filter(|w| cloud || !matches!(w.as_str(), "write" | "read")).cloned().collect();
    let top = rank.first().map_or(0, |x| x.0);
    if rank.iter().enumerate().filter(|(i, x)| *i < 6 || x.0 >= top).any(|(_, x)| x.1.group == crate::more::TOGETHER && relevance(x.1, &plain) >= if cloud { 1 } else { 3 }) {
        let steps: Vec<_> = STEPS.iter().filter_map(|n| def(n)).filter(|d| usable(st)(d)).map(|d| (usize::MAX, d)).collect();
        rank.retain(|x| !STEPS.contains(&x.1.name));
        rank.splice(0..0, steps);
    }
    if cloud {
        rank.truncate(CLOUD_MAX);
    } else {
        // The usual ones are always there. Of the others only those that fit well, because a small model reaches for
        // whatever it is shown.
        let best = rank.first().map_or(0, |x| x.0.min(1000));
        let (mut usual, mut more): (Vec<_>, Vec<_>) = rank.into_iter().partition(|x| CORE.contains(&x.1.name));
        more.retain(|x| x.0 >= best / 3);
        // Every further description costs seconds of reading. A chain of steps in another program needs all of them.
        more.truncate(if more.first().is_some_and(|x| x.0 == usize::MAX) { LOCAL_MAX - usual.len() } else { EXTRA_MAX });
        usual.extend(more);
        rank = usual;
        // Always in the same order, the usual ones first: what a local model has read before, it need not read again.
        rank.sort_by_key(|x| (CORE.iter().position(|c| *c == x.1.name).unwrap_or(CORE.len()), x.1.name));
    }
    let mut v: Vec<ToolSpec> = rank.into_iter().map(|x| ToolSpec { name: x.1.name, description: x.1.description, schema: schema(x.1) }).collect();
    if cloud {
        v.push(ToolSpec { name: FIND, description: "Looks up further actions on this computer. There are more than 300, for reading and operating other programs, windows, sound, files, text, dates, money, the internet, notes, tasks and NEXUS itself. Use it before you say that something is not possible.", schema: json!({"type":"object","properties":{"words":{"type":"string","description":"What should be done, in a few English words"}},"required":["words"],"additionalProperties":false}) });
        v.push(ToolSpec { name: USE, description: "Runs an action that find_actions returned.", schema: json!({"type":"object","properties":{"action":{"type":"string"},"arguments":{"type":"string","description":"The arguments of the action as a JSON object, for example {\"name\":\"Notepad\"}"}},"required":["action"],"additionalProperties":false}) });
    }
    v
}

/// Actions whose own words appear in a wish, the best first, and whether a plugin of the user is meant.
pub fn fitting(st: &AppState, wish: &str) -> (Vec<&'static str>, bool) {
    let words: Vec<String> = split(wish);
    let score = |d: &Def| {
        let (name, more) = (split(&format!("{} {}", d.name.replace('_', " "), d.title)), split(d.words));
        words.iter().map(|w| if name.contains(w) { 3 } else { usize::from(more.contains(w)) * 2 }).sum::<usize>()
    };
    let mut v: Vec<(usize, &Def)> = all().filter(|d| usable(st)(d)).map(|d| (score(d), d)).filter(|x| x.0 > 0).collect();
    v.sort_by_key(|x| std::cmp::Reverse(x.0));
    let plugin = v.iter().any(|x| x.1.group == "plugins");
    v.retain(|x| !plugin || x.1.group == "plugins");
    let best = v.first().map_or(0, |x| x.0);
    (v.into_iter().filter(|x| x.0 * 2 > best).take(5).map(|x| x.1.name).collect(), plugin)
}
/// Descriptions for a small model, which is shown only what a wish needs.
pub fn chosen(st: &AppState, names: &[String]) -> Vec<ToolSpec> {
    if !st.cfg().tools_enabled {
        return vec![];
    }
    names.iter().filter_map(|n| def(n)).filter(|d| usable(st)(d)).take(8).map(|d| ToolSpec { name: d.name, description: d.description, schema: schema(d) }).collect()
}

pub fn validate(d: &Def, args: &Value) -> Result<()> {
    let o = args.as_object().ok_or_else(|| Error::invalid("Arguments must be an object."))?;
    let props = serde_json::from_str::<Value>(d.props)?;
    for r in d.required {
        if o.get(*r).is_none_or(|v| v.is_null() || v.as_str().is_some_and(|s| s.trim().is_empty())) {
            return Err(Error::invalid(format!("Missing argument: {r}.")));
        }
    }
    for (k, v) in o {
        let p = props.get(k).ok_or_else(|| Error::invalid(format!("Unknown argument: {k}.")))?;
        let ok = v.is_null()
            || match p["type"].as_str() {
                Some("string") => v.as_str().is_some_and(|s| s.len() <= 500_000 && !s.contains('\0')),
                Some("integer") => v.is_i64(),
                Some("number") => v.is_number(),
                Some("boolean") => v.is_boolean(),
                // Plugins may ask for lists and objects, or leave the type open. They check the content themselves.
                Some("array") => d.group == "plugins" && v.is_array(),
                Some("object") => d.group == "plugins" && v.is_object(),
                _ => d.group == "plugins",
            };
        if !ok {
            return Err(Error::invalid(format!("Argument {k} has the wrong type.")));
        }
        if let (Some(e), Some(s)) = (p["enum"].as_array(), v.as_str()) {
            if !e.iter().any(|x| x == s) {
                return Err(Error::invalid(format!("Argument {k} must be one of {}.", p["enum"])));
            }
        }
    }
    Ok(())
}

/// What the user sees before deciding.
pub fn preview(name: &str, a: &Value) -> String {
    let s = |k: &str| a[k].as_str().unwrap_or("").to_string();
    match name {
        "open_application" => s("name"),
        "open_url" => s("url"),
        "find_files" | "search_documents" => format!("“{}”", s("query")),
        "read_file" | "open_file" | "delete_file" => s("path"),
        "create_note" | "create_task" => s("title"),
        "complete_task" => format!("Task {}", a["id"]),
        "create_reminder" => format!("{} at {}", s("text"), s("when").replace('T', " ")),
        "write_document" => format!("Documents\\NEXUS\\{}\n\n{}", s("name"), activity::clip(&s("content"), 600)),
        "run_workflow" => s("name"),
        "copy_file" | "move_file" => format!("{}\n→ {}", s("path"), s("folder")),
        "rename_file" => format!("{}\n→ {}", s("path"), s("name")),
        "create_folder" => format!("{}\\{}", s("parent"), s("name")),
        "compose_email" => format!("{}\n{}\n\n{}", s("to"), s("subject"), activity::clip(&s("body"), 600)),
        // Everything else is shown as it was asked for, so nothing runs without the user seeing its values.
        _ => a.as_object().map(|o| o.iter().map(|(k, v)| match v { Value::String(t) => activity::clip(t, 400), v => format!("{k}: {v}") }).collect::<Vec<_>>().join("\n")).unwrap_or_default(),
    }
}

/// Operating a program takes many small steps, so they are allowed together. Everything else is allowed by itself.
pub fn grant_name(d: &Def) -> String {
    if d.group == crate::more::TOGETHER { d.group } else { d.name }.into()
}
/// Emits a request to the interface and waits. No answer within five minutes counts as no.
pub async fn ask_user(app: &AppHandle, conversation: i64, d: &Def, args: &Value, reason: &str, once: bool, cancel: &CancellationToken) -> Result<bool> {
    let st = app.state::<AppState>();
    let id = st.id();
    let (tx, rx) = tokio::sync::oneshot::channel();
    let grant = (!once && d.risk != Risk::Danger).then(|| (conversation, grant_name(d)));
    let whole = grant.as_ref().map(|g| g.1 == crate::more::TOGETHER);
    st.approvals.lock().unwrap_or_else(|p| p.into_inner()).insert(id, (tx, grant));
    app.emit(
        "approval",
        json!({"id": id, "conversationId": conversation, "tool": d.name, "title": d.title, "risk": d.risk, "preview": preview(d.name, args), "reason": reason, "remember": whole.map(|w| if w { "group" } else { "action" })}),
    )?;
    let r = tokio::select! {
        r = rx => r.unwrap_or(false),
        _ = tokio::time::sleep(std::time::Duration::from_secs(300)) => false,
        _ = cancel.cancelled() => { finish(app, id); return Err(Error::Cancelled) }
    };
    finish(app, id);
    Ok(r)
}
fn finish(app: &AppHandle, id: u64) {
    app.state::<AppState>().approvals.lock().unwrap_or_else(|p| p.into_inner()).remove(&id);
    let _ = app.emit("approval-closed", id);
}

pub fn status_text(st: &AppState) -> String {
    let Some(s) = st.snap() else { return "Readings are not available yet.".into() };
    let gb = |b: u64| format!("{:.1} GB", b as f64 / 1_073_741_824.0);
    let mb = |b: f64| format!("{:.2} MB/s", b / 1_048_576.0);
    let opt = |v: Option<String>| v.unwrap_or_else(|| "not available on this computer".into());
    let up = s.uptime;
    [
        format!("- **CPU:** {:.0}%", s.cpu),
        format!("- **Memory:** {:.0}% ({} of {})", s.mem, gb(s.mem_used), gb(s.mem_total)),
        format!("- **Storage:** {:.0}% ({} of {})", s.disk, gb(s.disk_used), gb(s.disk_total)),
        format!("- **Battery:** {}", s.battery.as_ref().map_or("no battery".into(), |b| format!("{:.0}% ({})", b.percent, monitor::battery_label(b)))),
        format!("- **GPU load:** {}", opt(s.gpu.map(|g| format!("{g:.0}%")))),
        format!("- **Temperature:** {}", opt(s.temp.map(|t| format!("{t:.0} °C (system thermal zone)")))),
        format!("- **Network:** {} down, {} up", mb(s.net_down), mb(s.net_up)),
        format!("- **Uptime:** {}d {}h {}m", up / 86400, up % 86400 / 3600, up % 3600 / 60),
    ]
    .join("\n")
}

pub fn check_url(u: &str) -> Result<reqwest::Url> {
    let p = reqwest::Url::parse(u.trim()).map_err(|_| Error::invalid("That is not a valid web address."))?;
    if !matches!(p.scheme(), "http" | "https") || p.host_str().is_none() || !p.username().is_empty() {
        return Err(Error::invalid("Only ordinary http and https addresses can be opened."));
    }
    Ok(p)
}
pub fn open_url(app: &AppHandle, u: &str) -> Result<String> {
    use tauri_plugin_opener::OpenerExt;
    let p = check_url(u)?;
    app.opener().open_url(p.as_str(), None::<&str>).map_err(|e| Error::Other(e.to_string()))?;
    Ok(format!("Opened {p}"))
}

pub fn shell_open(target: &str) -> Result<()> {
    let r = unsafe { ShellExecuteW(None, PCWSTR::null(), &HSTRING::from(target), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL) };
    if r.0 as usize > 32 { Ok(()) } else { Err(Error::Other("Windows could not open that item.".into())) }
}

/// Everything in the Start menu: (display name, application id).
pub fn installed_apps() -> Vec<(String, String)> {
    std::thread::spawn(|| unsafe {
        let com = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let list = || -> windows::core::Result<Vec<(String, String)>> {
            let folder: IShellItem = SHCreateItemFromParsingName(&HSTRING::from("shell:AppsFolder"), None)?;
            let items: IEnumShellItems = folder.BindToHandler(None, &BHID_EnumItems)?;
            let mut out = vec![];
            loop {
                let mut one = [None];
                if items.Next(&mut one, None).is_err() {
                    break;
                }
                let Some(i) = one[0].take() else { break };
                let i: IShellItem = i.cast()?;
                let text = |k: SIGDN| -> Option<String> {
                    let p = i.GetDisplayName(k).ok()?;
                    let s = p.to_string().ok();
                    CoTaskMemFree(Some(p.0 as *const _));
                    s
                };
                if let (Some(n), Some(id)) = (text(SIGDN_NORMALDISPLAY), text(SIGDN_PARENTRELATIVEPARSING)) {
                    out.push((n, id));
                }
            }
            Ok(out)
        }();
        if com.is_ok() {
            CoUninitialize();
        }
        list.unwrap_or_default()
    })
    .join()
    .unwrap_or_default()
}

pub fn match_app<'a>(apps: &'a [(String, String)], want: &str) -> Option<&'a (String, String)> {
    let norm = |s: &str| s.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect::<String>();
    let w = norm(want);
    if w.len() < 2 {
        return None;
    }
    let usable = |a: &&(String, String)| !a.0.to_lowercase().contains("uninstall");
    apps.iter()
        .filter(usable)
        .find(|a| a.0.trim().eq_ignore_ascii_case(want.trim()))
        .or_else(|| apps.iter().filter(usable).find(|a| norm(&a.0) == w))
        .or_else(|| apps.iter().filter(usable).filter(|a| norm(&a.0).starts_with(&w)).min_by_key(|a| a.0.len()))
        .or_else(|| apps.iter().filter(usable).filter(|a| w.len() >= 4 && norm(&a.0).contains(&w)).min_by_key(|a| a.0.len()))
}

pub fn open_app(name: &str) -> Result<String> {
    let apps = installed_apps();
    let (n, id) = match_app(&apps, name).ok_or_else(|| Error::NotFound(format!("No installed application matches “{name}”.")))?;
    shell_open(&format!("shell:AppsFolder\\{id}"))?;
    Ok(format!("Opened {n}"))
}

pub const RUNNABLE: &[&str] = &[
    "exe", "msi", "msix", "appx", "bat", "cmd", "com", "scr", "ps1", "vbs", "vbe", "js", "jse", "wsf", "wsh", "hta", "lnk", "url", "reg", "cpl", "msc", "jar",
    "py", "pyw", "pif", "scf", "inf", "gadget", "application", "chm", "iso", "img", "vhd", "vhdx", "settingcontent-ms", "library-ms", "search-ms",
];

pub fn open_file(st: &AppState, path: &str) -> Result<String> {
    open_known(&knowledge::authorize(st, path)?)
}
/// Opens a file the user has chosen before, in the program Windows uses for it.
pub fn open_known(p: &Path) -> Result<String> {
    if RUNNABLE.contains(&documents::ext(p).as_str()) || p.extension().is_none() {
        return Err(Error::Denied("NEXUS does not open programs or scripts through this tool.".into()));
    }
    shell_open(&p.to_string_lossy())?;
    Ok(format!("Opened {}", p.display()))
}

fn recycle(p: &Path) -> Result<()> {
    let mut from: Vec<u16> = p.to_string_lossy().encode_utf16().collect();
    from.extend([0, 0]);
    let mut op = SHFILEOPSTRUCTW {
        wFunc: FO_DELETE,
        pFrom: PCWSTR(from.as_ptr()),
        fFlags: (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_NOERRORUI | FOF_SILENT).0 as u16,
        ..Default::default()
    };
    let r = unsafe { SHFileOperationW(&mut op) };
    if r == 0 && !op.fAnyOperationsAborted.as_bool() && !p.exists() { Ok(()) } else { Err(Error::Other("Windows could not move that file to the Recycle Bin.".into())) }
}

pub fn safe_name(name: &str) -> Result<String> {
    let n: String = name.trim().chars().map(|c| if c.is_control() || r#"<>:"/\|?*"#.contains(c) { '-' } else { c }).take(120).collect();
    let n = n.trim_matches(['.', ' ']).to_string();
    let stem = n.split('.').next().unwrap_or("").to_uppercase();
    let reserved = ["CON", "PRN", "AUX", "NUL"].contains(&stem.as_str())
        || (stem.len() == 4 && (stem.starts_with("COM") || stem.starts_with("LPT")) && stem.ends_with(|c: char| c.is_ascii_digit()));
    if n.is_empty() || reserved {
        return Err(Error::invalid("That file name cannot be used on Windows."));
    }
    let e = documents::ext(Path::new(&n));
    match e.as_str() {
        "md" | "txt" | "html" | "csv" => Ok(n),
        "" => Ok(format!("{n}.md")),
        _ => Err(Error::invalid("Documents can be .md, .txt, .html or .csv.")),
    }
}

fn write_document(dir: &Path, name: &str, content: &str) -> Result<PathBuf> {
    use std::io::Write;
    let name = safe_name(name)?;
    std::fs::create_dir_all(dir)?;
    let (stem, e) = name.rsplit_once('.').unwrap_or((&name, "md"));
    for i in 1..500 {
        let p = dir.join(if i == 1 { name.clone() } else { format!("{stem} ({i}).{e}") });
        // create_new fails if the file exists, so nothing can be overwritten between a check and the write
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&p) {
            Ok(mut f) => {
                f.write_all(content.as_bytes())?;
                return Ok(p);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.into()),
        }
    }
    Err(Error::Other("Too many files with that name.".into()))
}

pub fn parse_when(s: &str) -> Result<i64> {
    use chrono::{Local, NaiveDateTime, TimeZone};
    let t = s.trim();
    let n = ["%Y-%m-%dT%H:%M", "%Y-%m-%dT%H:%M:%S", "%Y-%m-%d %H:%M", "%Y-%m-%d %H:%M:%S"]
        .iter()
        .find_map(|f| NaiveDateTime::parse_from_str(t, f).ok())
        .ok_or_else(|| Error::invalid("Use a date and time like 2026-01-31T09:30."))?;
    Local.from_local_datetime(&n).earliest().map(|d| d.timestamp_millis()).ok_or_else(|| Error::invalid("That time does not exist in your time zone."))
}

pub async fn execute(app: &AppHandle, name: &str, a: &Value) -> Result<String> {
    if let Some(r) = crate::plugins::run(app, name, a).await {
        return r;
    }
    if let Some(r) = crate::calendar::run(app, name, a) {
        return r;
    }
    let st = app.state::<AppState>();
    let s = |k: &str| a[k].as_str().unwrap_or("").to_string();
    Ok(match name {
        "get_system_status" => status_text(&st),
        "list_processes" => {
            let p = tauri::async_runtime::spawn_blocking(monitor::processes).await??;
            p.iter().take(25).map(|p| format!("{} ×{}: CPU {:.1}%, memory {} MB", p.name, p.count, p.cpu, p.mem / 1_048_576)).collect::<Vec<_>>().join("\n")
        }
        "open_application" => {
            let n = s("name");
            tauri::async_runtime::spawn_blocking(move || open_app(&n)).await??
        }
        "open_url" => open_url(app, &s("url"))?,
        "open_calendar" => {
            app.emit_to("main", "navigate", "calendar")?;
            "The calendar is open.".into()
        }
        "find_files" => {
            let q = s("query").to_lowercase();
            let roots = knowledge::folders(&st)?;
            tauri::async_runtime::spawn_blocking(move || {
                let mut out = vec![];
                for r in roots {
                    knowledge::walk(Path::new(&r.path), &CancellationToken::new(), |p, m| {
                        if p.file_name().is_some_and(|n| n.to_string_lossy().to_lowercase().contains(&q)) {
                            out.push(format!("{} ({} KB)", p.display(), m.len().div_ceil(1024)));
                        }
                        out.len() < 40
                    });
                }
                if out.is_empty() { "No matching files in the authorised folders.".into() } else { out.join("\n") }
            })
            .await?
        }
        "search_documents" => {
            let h = knowledge::search(&st, &s("query"), 8)?;
            if h.is_empty() { "No matching documents.".into() } else { h.iter().map(|h| format!("{}\n{}", h.path, h.snippet)).collect::<Vec<_>>().join("\n\n") }
        }
        "read_file" => {
            let p = knowledge::authorize(&st, &s("path"))?;
            let mut t = tauri::async_runtime::spawn_blocking(move || documents::extract_text(&p)).await??;
            if t.len() > 40_000 {
                t.truncate(crate::settings::floor_char(&t, 40_000));
                t += "\n[The file continues. Only the first part is shown.]";
            }
            t
        }
        "open_file" => open_file(&st, &s("path"))?,
        "create_note" => {
            automation::save_item(&st, "notes", &Item { title: s("title"), body: s("body"), ..Default::default() })?;
            app.emit("changed", "notes")?;
            "Note saved.".into()
        }
        "create_task" => {
            let due = a["due"].as_str().filter(|d| !d.trim().is_empty()).map(parse_when).transpose()?;
            let t = automation::add_task(&st, &s("title"), &s("detail"), "ai", due, "pending")?;
            app.emit("changed", "tasks")?;
            format!("Task {} created.", t.id)
        }
        "list_tasks" => {
            let t = automation::tasks(&st, None, None)?;
            if t.is_empty() { "There are no tasks.".into() } else { t.iter().take(50).map(|t| format!("{}: {} [{}]", t.id, t.title, t.status)).collect::<Vec<_>>().join("\n") }
        }
        "complete_task" => format!("Completed: {}", automation::update_task(app, a["id"].as_i64().unwrap_or(0), "completed")?.title),
        "create_reminder" => {
            automation::add_reminder(&st, &s("text"), parse_when(&s("when"))?, a["repeat"].as_str().unwrap_or("none"))?;
            app.emit("changed", "reminders")?;
            format!("Reminder set for {}.", s("when").replace('T', " "))
        }
        "write_document" => {
            let dir = app.path().document_dir()?.join("NEXUS");
            format!("Created {}", write_document(&dir, &s("name"), &s("content"))?.display())
        }
        "run_workflow" => {
            let n = s("name").to_lowercase();
            let w = automation::workflows(&st)?.into_iter().find(|w| w.name.to_lowercase() == n).ok_or_else(|| Error::NotFound("No workflow has that name.".into()))?;
            let app = app.clone();
            tauri::async_runtime::spawn(async move {
                let _ = automation::run_workflow(app, w.id).await;
            });
            "The workflow has started.".into()
        }
        "delete_file" => {
            let p = knowledge::authorize(&st, &s("path"))?;
            if !p.is_file() {
                return Err(Error::invalid("Only single files can be deleted."));
            }
            recycle(&p)?;
            format!("Moved {} to the Recycle Bin.", p.display())
        }
        _ => return crate::actions::run(app, name, a).await,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_tool_is_well_formed() {
        let mut names = std::collections::HashSet::new();
        for d in all() {
            assert!(names.insert(d.name) && !d.group.is_empty(), "{}", d.name);
            serde_json::from_str::<Value>(d.props).unwrap_or_else(|e| panic!("{}: {e}", d.name));
            let s = schema(d);
            for r in d.required {
                assert!(s["properties"][r].is_object(), "{} {r}", d.name);
            }
        }
    }
    #[test]
    fn local_models_hear_only_of_what_fits() {
        let d = tempfile::tempdir().unwrap();
        let st = AppState::new(crate::db::Db::open(&d.path().join("t.db")).unwrap().0, d.path().into());
        let names = |t: &str| offered(&st, t, false).into_iter().map(|t| t.name).collect::<Vec<_>>();
        for (ask, want) in [("Make it a bit louder please, the sound is low", "set_volume"), ("What's the weather in Lisbon?", "get_weather"), ("convert 10 km to miles", "convert_units"), ("Mets le thème clair", "change_appearance"), ("turn on bluetooth", "open_windows_settings")] {
            let n = names(ask);
            assert!(n.contains(&want) && n.len() <= LOCAL_MAX, "{ask}: {n:?}");
        }
        assert_eq!(names("hello").len(), CORE.len());
        // An ordinary question brings hardly anything beside the usual ones, and those always come first in the same order.
        for q in ["Write a poem about the sea", "Wite umusozi muremure mu Rwanda?", "How do I cook rice?", "Tell me a story about a dragon"] {
            let n = names(q);
            assert!(n[..CORE.len()] == *CORE && n.len() <= CORE.len() + 4, "{q}: {n:?}");
        }
        let (a, b) = (names("type hello into the window"), names("Write a poem about the sea"));
        assert!(a.contains(&"type_text") && !b.contains(&"click_control"), "{a:?} {b:?}");
        let n = names("click on the save button in Notepad");
        assert!(STEPS.iter().all(|s| n.contains(s)) && n.len() <= LOCAL_MAX, "{n:?}");
        let cloud = offered(&st, "read page about the weather, move the file, sound louder window task note", true);
        assert!(cloud.len() > 20 && cloud.len() <= CLOUD_MAX + 2 && cloud.iter().any(|t| t.name == FIND) && cloud.iter().any(|t| t.name == USE));
        assert!(!cloud.iter().any(|t| t.name == "move_file") && !crate::extra::find("move file", |d| usable(&st)(d)).contains("move_file"), "file actions need an authorised folder");
        st.settings.write().unwrap().local_only = true;
        assert!(!offered(&st, "read web page url", true).iter().any(|t| t.name == "read_web_page"));
    }
    #[test]
    fn permissions() {
        let g = |n: &str| def(n).unwrap();
        assert_eq!(permission(g("get_system_status"), None, true), Permission::Allow);
        assert_eq!(permission(g("open_application"), None, false), Permission::Ask);
        // deletion always asks, whatever the stored setting says
        assert_eq!(permission(g("delete_file"), Some("allow"), false), Permission::Ask);
        assert_eq!(permission(g("delete_file"), Some("deny"), false), Permission::Deny);
        // files stay local unless the user says otherwise
        assert_eq!(permission(g("read_file"), None, false), Permission::Allow);
        assert_eq!(permission(g("read_file"), None, true), Permission::Ask);
        assert_eq!(permission(g("read_file"), Some("allow"), true), Permission::Allow);
    }
    #[test]
    fn arguments_are_checked() {
        let d = def("create_reminder").unwrap();
        assert!(validate(d, &json!({"text":"a","when":"2030-01-01T10:00","repeat":"daily"})).is_ok());
        for bad in [json!({}), json!([]), json!({"text":"a","when":3}), json!({"text":"a","when":"x","repeat":"hourly"}), json!({"text":" ","when":"x"}), json!({"text":"a","when":"x","cmd":"rm"})] {
            assert!(validate(d, &bad).is_err(), "{bad}");
        }
    }
    #[test]
    fn urls_and_names() {
        assert!(check_url("https://example.com/a?b=c").is_ok());
        for u in ["file:///c:/windows/system32/calc.exe", "javascript:alert(1)", "ms-settings:", "https://a:b@example.com", "calc"] {
            assert!(check_url(u).is_err(), "{u}");
        }
        assert_eq!(safe_name("..\\..\\evil.txt").unwrap(), "-..-evil.txt");
        assert_eq!(safe_name("Plan").unwrap(), "Plan.md");
        assert!(safe_name("a.exe").is_err() && safe_name("CON.txt").is_err() && safe_name("...").is_err());
    }
    #[test]
    fn documents_are_never_overwritten() {
        let d = tempfile::tempdir().unwrap();
        let a = write_document(d.path(), "a.txt", "one").unwrap();
        let b = write_document(d.path(), "a.txt", "two").unwrap();
        assert_eq!(std::fs::read_to_string(a).unwrap(), "one");
        assert!(b.ends_with("a (2).txt"));
    }
    #[test]
    fn finds_apps_without_guessing_wildly() {
        let apps: Vec<_> = ["Uninstall Notepad", "Notepad++", "Notepad", "Visual Studio Code"].iter().map(|n| (n.to_string(), n.to_string())).collect();
        assert_eq!(match_app(&apps, "notepad").unwrap().0, "Notepad");
        assert_eq!(match_app(&apps, "studio code").unwrap().0, "Visual Studio Code");
        assert!(match_app(&apps, "a").is_none() && match_app(&apps, "photoshop").is_none());
        assert!(installed_apps().len() > 3);
    }
    #[test]
    fn times() {
        assert!(parse_when("2030-06-01T09:30").is_ok() && parse_when("2030-06-01 09:30").is_ok());
        assert!(parse_when("tomorrow").is_err());
    }
    #[test]
    fn delete_goes_to_recycle_bin() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("nexus-test-recycle.txt");
        std::fs::write(&p, "x").unwrap();
        recycle(&p).unwrap();
        assert!(!p.exists());
    }
}
