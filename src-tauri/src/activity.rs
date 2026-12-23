use crate::{db::now, error::Result, settings::floor_char, state::AppState};
use rusqlite::{params_from_iter, types::Value};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};

#[derive(Debug, Clone, Serialize)]
pub struct Event {
    pub id: i64,
    pub ts: i64,
    pub source: String,
    pub category: String,
    pub level: String,
    pub icon: String,
    pub title: String,
    pub detail: String,
}

/// `source` is who (nexus, monitor, user, system), `category` the badge (system, monitor, command, ai, info, task,
/// workflow, model, update, warning, error).
pub struct New<'a> {
    pub source: &'a str,
    pub category: &'a str,
    pub level: &'a str,
    pub icon: &'a str,
    pub title: String,
    pub detail: String,
}

pub fn clip(s: &str, max: usize) -> String {
    let one: String = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if one.len() <= max {
        return one;
    }
    format!("{}…", one[..floor_char(&one, max)].trim_end())
}

pub fn insert(st: &AppState, n: New) -> Result<Event> {
    let e = Event {
        id: 0,
        ts: now(),
        source: n.source.into(),
        category: n.category.into(),
        level: n.level.into(),
        icon: n.icon.into(),
        title: clip(&n.title, 200),
        detail: clip(&n.detail, 600),
    };
    let c = st.db.lock();
    c.execute(
        "INSERT INTO activity(ts,source,category,level,icon,title,detail) VALUES(?1,?2,?3,?4,?5,?6,?7)",
        (e.ts, &e.source, &e.category, &e.level, &e.icon, &e.title, &e.detail),
    )?;
    Ok(Event { id: c.last_insert_rowid(), ..e })
}

pub fn log(app: &AppHandle, n: New) {
    match insert(&app.state::<AppState>(), n) {
        Ok(e) => {
            let _ = app.emit("activity", e);
        }
        Err(e) => tracing::warn!("could not record activity: {}", e.code()),
    }
}

pub fn info(app: &AppHandle, source: &str, category: &str, icon: &str, title: impl Into<String>, detail: impl Into<String>) {
    log(app, New { source, category, level: "info", icon, title: title.into(), detail: detail.into() });
}
pub fn warn(app: &AppHandle, source: &str, category: &str, icon: &str, title: impl Into<String>, detail: impl Into<String>) {
    log(app, New { source, category, level: "warning", icon, title: title.into(), detail: detail.into() });
}
pub fn error(app: &AppHandle, source: &str, category: &str, title: impl Into<String>, detail: impl Into<String>) {
    log(app, New { source, category, level: "error", icon: "alert", title: title.into(), detail: detail.into() });
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Query {
    pub before_id: Option<i64>,
    pub category: Option<String>,
    pub text: Option<String>,
    pub from: Option<i64>,
    pub to: Option<i64>,
    pub limit: Option<u32>,
}

pub fn list(st: &AppState, q: &Query) -> Result<Vec<Event>> {
    let mut sql = String::from("SELECT id,ts,source,category,level,icon,title,detail FROM activity WHERE 1=1");
    let mut p: Vec<Value> = vec![];
    if let Some(v) = q.before_id {
        sql += " AND id < ?";
        p.push(v.into());
    }
    if let Some(v) = q.category.as_deref().filter(|c| !c.is_empty()) {
        if v == "warning" || v == "error" {
            sql += " AND level = ?";
        } else {
            sql += " AND category = ?";
        }
        p.push(v.to_string().into());
    }
    if let Some(v) = q.text.as_deref().map(str::trim).filter(|c| !c.is_empty()) {
        sql += " AND (title LIKE ? ESCAPE '\\' OR detail LIKE ? ESCAPE '\\' OR source LIKE ? ESCAPE '\\')";
        let like = like(v);
        p.extend([like.clone().into(), like.clone().into(), like.into()]);
    }
    if let Some(v) = q.from {
        sql += " AND ts >= ?";
        p.push(v.into());
    }
    if let Some(v) = q.to {
        sql += " AND ts < ?";
        p.push(v.into());
    }
    sql += " ORDER BY id DESC LIMIT ?";
    p.push(i64::from(q.limit.unwrap_or(100).min(5000)).into());
    let c = st.db.lock();
    let mut s = c.prepare(&sql)?;
    let rows = s.query_map(params_from_iter(p), |r| {
        Ok(Event {
            id: r.get(0)?,
            ts: r.get(1)?,
            source: r.get(2)?,
            category: r.get(3)?,
            level: r.get(4)?,
            icon: r.get(5)?,
            title: r.get(6)?,
            detail: r.get(7)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub fn like(s: &str) -> String {
    format!("%{}%", s.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_"))
}

pub fn to_csv(events: &[Event]) -> String {
    // A leading = + - @ would be run as a formula by spreadsheet software.
    let cell = |s: &str| {
        let s = if s.starts_with(['=', '+', '-', '@']) { format!("'{s}") } else { s.to_string() };
        format!("\"{}\"", s.replace('"', "\"\""))
    };
    let mut out = String::from("time,source,category,level,title,detail\r\n");
    for e in events {
        let t = chrono::DateTime::from_timestamp_millis(e.ts).map(|d| d.to_rfc3339()).unwrap_or_default();
        out += &[t.as_str(), &e.source, &e.category, &e.level, &e.title, &e.detail].map(cell).join(",");
        out += "\r\n";
    }
    out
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
    fn add(s: &AppState, cat: &str, level: &str, title: &str) -> i64 {
        insert(s, New { source: "nexus", category: cat, level, icon: "", title: title.into(), detail: String::new() }).unwrap().id
    }

    #[test]
    fn filters_and_pages() {
        let (_d, s) = state();
        for i in 0..30 {
            add(&s, if i % 2 == 0 { "ai" } else { "system" }, "info", &format!("event {i}"));
        }
        add(&s, "system", "error", "50% done_now");
        let page = list(&s, &Query { limit: Some(10), ..Default::default() }).unwrap();
        assert_eq!(page.len(), 10);
        let next = list(&s, &Query { limit: Some(10), before_id: Some(page[9].id), ..Default::default() }).unwrap();
        assert!(next[0].id < page[9].id);
        assert_eq!(list(&s, &Query { category: Some("ai".into()), ..Default::default() }).unwrap().len(), 15);
        assert_eq!(list(&s, &Query { category: Some("error".into()), ..Default::default() }).unwrap().len(), 1);
        // wildcard characters are literal
        assert_eq!(list(&s, &Query { text: Some("50%".into()), ..Default::default() }).unwrap().len(), 1);
        assert_eq!(list(&s, &Query { text: Some("%".into()), ..Default::default() }).unwrap().len(), 1);
    }

    #[test]
    fn csv_is_escaped_and_cannot_carry_formulas() {
        let e = Event { id: 1, ts: 0, source: "a".into(), category: "b".into(), level: "info".into(), icon: "".into(), title: "=cmd()".into(), detail: "say \"hi\"".into() };
        let csv = to_csv(&[e]);
        assert!(csv.contains("\"'=cmd()\"") && csv.contains("\"say \"\"hi\"\"\""));
    }

    #[test]
    fn clip_respects_unicode() {
        assert_eq!(clip("a  b\n c", 50), "a b c");
        assert!(clip(&"é".repeat(300), 201).chars().all(|c| c == 'é' || c == '…'));
    }
}
