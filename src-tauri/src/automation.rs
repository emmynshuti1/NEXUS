//! Tasks, reminders, notes, saved prompts, memories and workflows.
use crate::{
    activity,
    db::now,
    error::{Error, Result},
    state::AppState,
};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Task {
    pub id: i64,
    pub title: String,
    pub detail: String,
    pub status: String,
    pub source: String,
    pub due_at: Option<i64>,
    pub created_at: i64,
    pub finished_at: Option<i64>,
}
const TASK: &str = "id,title,detail,status,source,due_at,created_at,finished_at";
fn task(r: &rusqlite::Row) -> rusqlite::Result<Task> {
    Ok(Task { id: r.get(0)?, title: r.get(1)?, detail: r.get(2)?, status: r.get(3)?, source: r.get(4)?, due_at: r.get(5)?, created_at: r.get(6)?, finished_at: r.get(7)? })
}

fn text(s: &str, max: usize, what: &str) -> Result<String> {
    let t: String = s.trim().chars().take(max).collect();
    if t.is_empty() { Err(Error::invalid(format!("{what} cannot be empty."))) } else { Ok(t) }
}

pub fn tasks(st: &AppState, from: Option<i64>, to: Option<i64>) -> Result<Vec<Task>> {
    let c = st.db.lock();
    let mut q = c.prepare(&format!("SELECT {TASK} FROM tasks WHERE coalesce(finished_at,created_at)>=?1 AND created_at<?2 ORDER BY created_at DESC LIMIT 500"))?;
    let r = q.query_map([from.unwrap_or(0), to.unwrap_or(i64::MAX)], task)?.collect::<rusqlite::Result<_>>()?;
    Ok(r)
}
pub fn add_task(st: &AppState, title: &str, detail: &str, source: &str, due: Option<i64>, status: &str) -> Result<Task> {
    let title = text(title, 200, "A task title")?;
    let c = st.db.lock();
    c.execute(
        "INSERT INTO tasks(title,detail,source,due_at,status,created_at) VALUES(?1,?2,?3,?4,?5,?6)",
        params![title, detail.trim().chars().take(4000).collect::<String>(), source, due, status, now()],
    )?;
    let id = c.last_insert_rowid();
    Ok(c.query_row(&format!("SELECT {TASK} FROM tasks WHERE id=?1"), [id], task)?)
}
pub fn set_task(st: &AppState, id: i64, status: &str) -> Result<Task> {
    if !["pending", "running", "completed", "failed", "cancelled"].contains(&status) {
        return Err(Error::invalid("Unknown task status."));
    }
    let done = matches!(status, "completed" | "failed" | "cancelled").then(now);
    let c = st.db.lock();
    c.execute("UPDATE tasks SET status=?2, finished_at=?3 WHERE id=?1", params![id, status, done])?;
    c.query_row(&format!("SELECT {TASK} FROM tasks WHERE id=?1"), [id], task).optional()?.ok_or_else(|| Error::NotFound("That task no longer exists.".into()))
}
/// Changes the title, the time, or both. `Some(None)` removes the time.
pub fn change_task(st: &AppState, id: i64, title: Option<String>, due: Option<Option<i64>>) -> Result<Task> {
    let c = st.db.lock();
    if let Some(t) = title {
        c.execute("UPDATE tasks SET title=?2 WHERE id=?1", params![id, text(&t, 200, "A task title")?])?;
    }
    if let Some(d) = due {
        c.execute("UPDATE tasks SET due_at=?2 WHERE id=?1", params![id, d])?;
    }
    c.query_row(&format!("SELECT {TASK} FROM tasks WHERE id=?1"), [id], task).optional()?.ok_or_else(|| Error::NotFound("That task no longer exists.".into()))
}
pub fn update_task(app: &AppHandle, id: i64, status: &str) -> Result<Task> {
    let t = set_task(&app.state::<AppState>(), id, status)?;
    if status == "completed" {
        activity::info(app, "nexus", "task", "check", "Task completed", t.title.clone());
    } else if status == "failed" {
        activity::error(app, "nexus", "task", "Task failed", t.title.clone());
    }
    let _ = app.emit("changed", "tasks");
    Ok(t)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Reminder {
    pub id: i64,
    pub text: String,
    pub due_at: i64,
    pub repeat: String,
    pub done: bool,
}
pub fn reminders(st: &AppState) -> Result<Vec<Reminder>> {
    let c = st.db.lock();
    let mut q = c.prepare("SELECT id,text,due_at,repeat,done FROM reminders ORDER BY done, due_at LIMIT 500")?;
    let r = q
        .query_map([], |r| Ok(Reminder { id: r.get(0)?, text: r.get(1)?, due_at: r.get(2)?, repeat: r.get(3)?, done: r.get(4)? }))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(r)
}
pub fn add_reminder(st: &AppState, what: &str, due: i64, repeat: &str) -> Result<i64> {
    let what = text(what, 500, "A reminder")?;
    if due < now() - 60_000 {
        return Err(Error::invalid("Choose a time in the future."));
    }
    let repeat = if ["none", "daily", "weekly"].contains(&repeat) { repeat } else { "none" };
    let c = st.db.lock();
    c.execute("INSERT INTO reminders(text,due_at,repeat,created_at) VALUES(?1,?2,?3,?4)", params![what, due, repeat, now()])?;
    Ok(c.last_insert_rowid())
}

/// The next future occurrence, keeping the local clock time across daylight-saving changes.
fn next_due(due: i64, repeat: &str, now: i64) -> Option<i64> {
    use chrono::{Duration, Local, TimeZone};
    let step = match repeat {
        "daily" => 1,
        "weekly" => 7,
        _ => return None,
    };
    let start = Local.timestamp_millis_opt(due).single()?;
    let mut day = start.date_naive();
    for _ in 0..4000 {
        day += Duration::days(step);
        if let Some(t) = Local.from_local_datetime(&day.and_time(start.time())).earliest() {
            if t.timestamp_millis() > now {
                return Some(t.timestamp_millis());
            }
        }
    }
    None
}

pub fn take_due(st: &AppState) -> Result<Vec<Reminder>> {
    let t = now();
    let due: Vec<Reminder> = reminders(st)?.into_iter().filter(|r| !r.done && r.due_at <= t).collect();
    let c = st.db.lock();
    for r in &due {
        match next_due(r.due_at, &r.repeat, t) {
            Some(n) => c.execute("UPDATE reminders SET due_at=?2 WHERE id=?1", [r.id, n])?,
            None => c.execute("UPDATE reminders SET done=1 WHERE id=?1", [r.id])?,
        };
    }
    Ok(due)
}

pub fn start_clock(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        loop {
            tokio::time::sleep(std::time::Duration::from_secs(5)).await;
            match take_due(&app.state::<AppState>()) {
                Ok(d) => {
                    for r in d {
                        crate::notify(&app, "Reminder", &r.text);
                        activity::info(&app, "nexus", "task", "bell", "Reminder", r.text.clone());
                        let _ = app.emit("reminder", &r);
                        let _ = app.emit("changed", "reminders");
                    }
                }
                Err(e) => tracing::warn!("reminder check failed: {}", e.code()),
            }
        }
    });
}

/// Small text records that share one shape.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
#[derive(Default)]
pub struct Item {
    pub id: i64,
    pub title: String,
    pub body: String,
    pub updated_at: i64,
}
pub fn items(st: &AppState, kind: &str) -> Result<Vec<Item>> {
    let sql = match kind {
        "notes" => "SELECT id,title,body,updated_at FROM notes ORDER BY updated_at DESC",
        "prompts" => "SELECT id,title,body,created_at FROM prompts ORDER BY title COLLATE NOCASE",
        "memories" => "SELECT id,text,'',created_at FROM memories ORDER BY id DESC",
        _ => return Err(Error::invalid("Unknown list.")),
    };
    let c = st.db.lock();
    let mut q = c.prepare(sql)?;
    let r = q.query_map([], |r| Ok(Item { id: r.get(0)?, title: r.get(1)?, body: r.get(2)?, updated_at: r.get(3)? }))?.collect::<rusqlite::Result<_>>()?;
    Ok(r)
}
pub fn save_item(st: &AppState, kind: &str, i: &Item) -> Result<i64> {
    let title = text(&i.title, if kind == "memories" { 500 } else { 200 }, "The title")?;
    let body: String = i.body.chars().take(100_000).collect();
    let t = now();
    let c = st.db.lock();
    let new = i.id == 0;
    match kind {
        "notes" if new => c.execute("INSERT INTO notes(title,body,created_at,updated_at) VALUES(?1,?2,?3,?3)", params![title, body, t])?,
        "notes" => c.execute("UPDATE notes SET title=?2,body=?3,updated_at=?4 WHERE id=?1", params![i.id, title, body, t])?,
        "prompts" if new => c.execute("INSERT INTO prompts(title,body,created_at) VALUES(?1,?2,?3)", params![title, body, t])?,
        "prompts" => c.execute("UPDATE prompts SET title=?2,body=?3 WHERE id=?1", params![i.id, title, body])?,
        "memories" if new => c.execute("INSERT INTO memories(text,created_at) VALUES(?1,?2)", params![title, t])?,
        "memories" => c.execute("UPDATE memories SET text=?2 WHERE id=?1", params![i.id, title])?,
        _ => return Err(Error::invalid("Unknown list.")),
    };
    Ok(if new { c.last_insert_rowid() } else { i.id })
}
pub fn delete_item(st: &AppState, kind: &str, id: i64) -> Result<()> {
    let table = match kind {
        "notes" | "prompts" | "memories" | "tasks" | "reminders" | "workflows" => kind,
        _ => return Err(Error::invalid("Unknown list.")),
    };
    st.db.lock().execute(&format!("DELETE FROM {table} WHERE id=?1"), [id])?;
    Ok(())
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Step {
    SystemCheck,
    OpenApp { value: String },
    OpenUrl { value: String },
    Notify { value: String },
    Note { value: String },
    Task { value: String },
    Wait { seconds: u32 },
    /// Runs a prompt with the active model. `{{previous}}` is replaced by the previous step's result.
    Ask { value: String },
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Workflow {
    pub id: i64,
    pub name: String,
    pub description: String,
    pub steps: Vec<Step>,
    pub last_run: Option<i64>,
}
pub fn workflows(st: &AppState) -> Result<Vec<Workflow>> {
    let c = st.db.lock();
    let mut q = c.prepare("SELECT id,name,description,steps,last_run FROM workflows ORDER BY name COLLATE NOCASE")?;
    let r = q
        .query_map([], |r| {
            Ok(Workflow { id: r.get(0)?, name: r.get(1)?, description: r.get(2)?, steps: serde_json::from_str(&r.get::<_, String>(3)?).unwrap_or_default(), last_run: r.get(4)? })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(r)
}
pub fn save_workflow(st: &AppState, w: &Workflow) -> Result<i64> {
    let name = text(&w.name, 80, "A workflow name")?;
    if w.steps.is_empty() || w.steps.len() > 30 {
        return Err(Error::invalid("A workflow needs between 1 and 30 steps."));
    }
    for s in &w.steps {
        match s {
            Step::OpenUrl { value } => {
                crate::tools::check_url(value)?;
            }
            Step::OpenApp { value } | Step::Notify { value } | Step::Note { value } | Step::Task { value } | Step::Ask { value } => {
                text(value, 4000, "Every step")?;
            }
            Step::Wait { seconds } if *seconds > 3600 => return Err(Error::invalid("A wait can be at most one hour.")),
            _ => {}
        }
    }
    let steps = serde_json::to_string(&w.steps)?;
    let c = st.db.lock();
    if w.id == 0 {
        c.execute("INSERT INTO workflows(name,description,steps,created_at) VALUES(?1,?2,?3,?4)", params![name, w.description.trim(), steps, now()])?;
        Ok(c.last_insert_rowid())
    } else {
        c.execute("UPDATE workflows SET name=?2,description=?3,steps=?4 WHERE id=?1", params![w.id, name, w.description.trim(), steps])?;
        Ok(w.id)
    }
}

/// Runs a workflow the user started. The steps were written by the user, so they do not ask again.
pub async fn run_workflow(app: AppHandle, id: i64) -> Result<String> {
    let st = app.state::<AppState>();
    let w = workflows(&st)?.into_iter().find(|w| w.id == id).ok_or_else(|| Error::NotFound("That workflow no longer exists.".into()))?;
    let job = format!("workflow-{id}");
    if st.jobs.lock().unwrap_or_else(|p| p.into_inner()).contains_key(&job) {
        return Err(Error::invalid("That workflow is already running."));
    }
    let cancel = st.begin_job(&job);
    let t = add_task(&st, &w.name, &format!("Workflow with {} steps", w.steps.len()), "workflow", None, "running")?;
    let _ = app.emit("changed", "tasks");
    activity::info(&app, "nexus", "workflow", "bolt", "Workflow started", w.name.clone());
    let r = steps(&app, &w, &cancel).await;
    st.end_job(&job);
    st.db.lock().execute("UPDATE workflows SET last_run=?2 WHERE id=?1", [id, now()])?;
    let _ = app.emit("changed", "workflows");
    match r {
        Ok(out) => {
            set_task(&st, t.id, "completed")?;
            let _ = app.emit("changed", "tasks");
            activity::info(&app, "nexus", "workflow", "check", "Workflow completed", w.name.clone());
            crate::notify(&app, "Workflow completed", &w.name);
            Ok(out)
        }
        Err(e) => {
            set_task(&st, t.id, if matches!(e, Error::Cancelled) { "cancelled" } else { "failed" })?;
            let _ = app.emit("changed", "tasks");
            activity::error(&app, "nexus", "workflow", "Workflow stopped", format!("{}: {e}", w.name));
            Err(e)
        }
    }
}

async fn steps(app: &AppHandle, w: &Workflow, cancel: &tokio_util::sync::CancellationToken) -> Result<String> {
    let st = app.state::<AppState>();
    let mut prev = String::new();
    for (i, s) in w.steps.iter().enumerate() {
        if cancel.is_cancelled() {
            return Err(Error::Cancelled);
        }
        let _ = app.emit("workflow-step", serde_json::json!({"id": w.id, "step": i, "total": w.steps.len()}));
        let fill = |v: &str| v.replace("{{previous}}", &prev);
        prev = match s {
            Step::SystemCheck => {
                crate::monitor::system_check(app, "nexus");
                crate::tools::status_text(&st)
            }
            Step::OpenApp { value } => crate::tools::open_app(value)?,
            Step::OpenUrl { value } => crate::tools::open_url(app, value)?,
            Step::Notify { value } => {
                let m = fill(value);
                crate::notify(app, &w.name, &m);
                m
            }
            Step::Note { value } => {
                let body = fill(value);
                save_item(&st, "notes", &Item { title: activity::clip(&body, 80), body: body.clone(), ..Default::default() })?;
                let _ = app.emit("changed", "notes");
                body
            }
            Step::Task { value } => {
                add_task(&st, &fill(value), "", "workflow", None, "pending")?;
                let _ = app.emit("changed", "tasks");
                String::new()
            }
            Step::Wait { seconds } => {
                tokio::select! {
                    _ = tokio::time::sleep(std::time::Duration::from_secs(u64::from(*seconds))) => {}
                    _ = cancel.cancelled() => return Err(Error::Cancelled),
                }
                std::mem::take(&mut prev)
            }
            Step::Ask { value } => crate::chat::ask_once(app, &fill(value), cancel).await?,
        };
    }
    Ok(prev)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Db;
    fn state() -> (tempfile::TempDir, AppState) {
        let d = tempfile::tempdir().unwrap();
        let (db, _) = Db::open(&d.path().join("t.db")).unwrap();
        let s = AppState::new(db, d.path().into());
        (d, s)
    }
    #[test]
    fn reminders_fire_once_or_repeat() {
        let (_d, s) = state();
        assert!(add_reminder(&s, "late", 5, "none").is_err());
        let a = add_reminder(&s, "once", now() - 100, "none").unwrap();
        let b = add_reminder(&s, "daily", now() - 100, "daily").unwrap();
        assert_eq!(take_due(&s).unwrap().len(), 2);
        assert!(take_due(&s).unwrap().is_empty());
        let r = reminders(&s).unwrap();
        assert!(r.iter().find(|r| r.id == a).unwrap().done);
        let d = r.iter().find(|r| r.id == b).unwrap();
        assert!(!d.done && d.due_at > now() + 20 * 3_600_000);
    }
    #[test]
    fn a_month_asleep_yields_one_future_occurrence() {
        let t = now();
        let n = next_due(t - 30 * 86_400_000, "weekly", t).unwrap();
        assert!(n > t && n <= t + 8 * 86_400_000);
    }
    #[test]
    fn tasks_and_items_validate() {
        let (_d, s) = state();
        assert!(add_task(&s, "  ", "", "user", None, "pending").is_err());
        let t = add_task(&s, "x", "", "user", None, "pending").unwrap();
        assert!(set_task(&s, t.id, "root").is_err());
        assert!(set_task(&s, t.id, "completed").unwrap().finished_at.is_some());
        assert!(items(&s, "settings").is_err() && delete_item(&s, "conversations", 1).is_err());
        let id = save_item(&s, "notes", &Item { title: "a".into(), ..Default::default() }).unwrap();
        save_item(&s, "notes", &Item { id, title: "b".into(), ..Default::default() }).unwrap();
        assert_eq!(items(&s, "notes").unwrap()[0].title, "b");
    }
    #[test]
    fn workflows_reject_unsafe_steps() {
        let (_d, s) = state();
        let wf = |steps| Workflow { name: "w".into(), steps, ..Default::default() };
        assert!(save_workflow(&s, &wf(vec![])).is_err());
        assert!(save_workflow(&s, &wf(vec![Step::OpenUrl { value: "file:///c:/x.exe".into() }])).is_err());
        assert!(save_workflow(&s, &wf(vec![Step::Wait { seconds: 99999 }])).is_err());
        let id = save_workflow(&s, &wf(vec![Step::SystemCheck, Step::Wait { seconds: 1 }])).unwrap();
        assert_eq!(workflows(&s).unwrap().iter().find(|w| w.id == id).unwrap().steps.len(), 2);
    }
}
