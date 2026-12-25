use crate::{
    activity::{clip, like},
    db::now,
    error::{Error, Result},
    providers::Image,
    state::AppState,
};
use rusqlite::{params, OptionalExtension, Row};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Conversation {
    pub id: i64,
    pub title: String,
    pub folder: String,
    pub pinned: bool,
    pub provider: Option<String>,
    pub model: Option<String>,
    pub parent_id: Option<i64>,
    pub created_at: i64,
    pub updated_at: i64,
    pub messages: i64,
    /// Deleted as soon as NEXUS closes.
    pub temporary: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Attachment {
    pub name: String,
    pub kind: String,
    pub size: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image: Option<Image>,
    /// Where the file lies, so that the preview can show it in its own form. It never leaves this computer.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    pub truncated: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ToolRecord {
    pub id: String,
    pub name: String,
    pub title: String,
    pub detail: String,
    /// running, waiting, ok, error, denied
    pub status: String,
    pub result: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Message {
    pub id: i64,
    pub conversation_id: i64,
    pub role: String,
    pub content: String,
    pub reasoning: String,
    pub status: String,
    pub error: Option<String>,
    pub provider: Option<String>,
    pub model: Option<String>,
    pub tokens_in: Option<i64>,
    pub tokens_out: Option<i64>,
    pub latency_ms: Option<i64>,
    pub first_token_ms: Option<i64>,
    pub attachments: Vec<Attachment>,
    pub tools: Vec<ToolRecord>,
    pub created_at: i64,
    pub starred: bool,
}

const MSG: &str = "id,conversation_id,role,content,reasoning,status,error,provider,model,tokens_in,tokens_out,latency_ms,first_token_ms,attachments,tools,created_at,starred";

fn message(r: &Row) -> rusqlite::Result<Message> {
    Ok(Message {
        id: r.get(0)?,
        conversation_id: r.get(1)?,
        role: r.get(2)?,
        content: r.get(3)?,
        reasoning: r.get(4)?,
        status: r.get(5)?,
        error: r.get(6)?,
        provider: r.get(7)?,
        model: r.get(8)?,
        tokens_in: r.get(9)?,
        tokens_out: r.get(10)?,
        latency_ms: r.get(11)?,
        first_token_ms: r.get(12)?,
        attachments: serde_json::from_str(&r.get::<_, String>(13)?).unwrap_or_default(),
        tools: serde_json::from_str(&r.get::<_, String>(14)?).unwrap_or_default(),
        created_at: r.get(15)?,
        starred: r.get(16)?,
    })
}

const CONV: &str = "c.id,c.title,c.folder,c.pinned,c.provider,c.model,c.parent_id,c.created_at,c.updated_at,(SELECT count(*) FROM messages m WHERE m.conversation_id=c.id),c.temporary";
fn conversation(r: &Row) -> rusqlite::Result<Conversation> {
    Ok(Conversation {
        id: r.get(0)?,
        title: r.get(1)?,
        folder: r.get(2)?,
        pinned: r.get(3)?,
        provider: r.get(4)?,
        model: r.get(5)?,
        parent_id: r.get(6)?,
        created_at: r.get(7)?,
        updated_at: r.get(8)?,
        messages: r.get(9)?,
        temporary: r.get(10)?,
    })
}

pub fn list(st: &AppState, search: Option<&str>) -> Result<Vec<Conversation>> {
    let c = st.db.lock();
    let s = search.map(str::trim).filter(|s| !s.is_empty()).map(like);
    let mut q = c.prepare(&format!(
        "SELECT {CONV} FROM conversations c WHERE ?1 IS NULL OR c.title LIKE ?1 ESCAPE '\\' OR c.folder LIKE ?1 ESCAPE '\\'
         OR EXISTS(SELECT 1 FROM messages m WHERE m.conversation_id=c.id AND m.content LIKE ?1 ESCAPE '\\')
         ORDER BY c.pinned DESC, c.updated_at DESC LIMIT 1000"
    ))?;
    let r = q.query_map([s], conversation)?.collect::<rusqlite::Result<_>>()?;
    Ok(r)
}

pub fn get(st: &AppState, id: i64) -> Result<Conversation> {
    st.db
        .lock()
        .query_row(&format!("SELECT {CONV} FROM conversations c WHERE c.id=?1"), [id], conversation)
        .optional()?
        .ok_or_else(|| Error::NotFound("That conversation no longer exists.".into()))
}

pub fn create(st: &AppState, title: &str, private: bool) -> Result<i64> {
    let t = now();
    let temp = private || !st.cfg().save_conversations;
    let c = st.db.lock();
    c.execute("INSERT INTO conversations(title,temporary,created_at,updated_at) VALUES(?1,?2,?3,?3)", params![title_from(title), temp, t])?;
    Ok(c.last_insert_rowid())
}

/// First words of the first message, cut at a word boundary.
pub fn title_from(text: &str) -> String {
    let one = clip(text, 400);
    let one = one.trim_start_matches(['/', '#', '*', ' ']);
    if one.chars().count() <= 42 {
        return if one.is_empty() { "New conversation".into() } else { one.to_string() };
    }
    let mut out = String::new();
    for w in one.split(' ') {
        if out.chars().count() + w.chars().count() > 40 {
            break;
        }
        if !out.is_empty() {
            out.push(' ');
        }
        out += w;
    }
    if out.is_empty() {
        out = one.chars().take(40).collect();
    }
    out.trim_end_matches([',', '.', ':', ';']).to_string() + "…"
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Patch {
    pub title: Option<String>,
    pub pinned: Option<bool>,
    pub folder: Option<String>,
}

pub fn update(st: &AppState, id: i64, p: &Patch) -> Result<Conversation> {
    {
        let c = st.db.lock();
        if let Some(t) = &p.title {
            let t: String = t.trim().chars().take(120).collect();
            if t.is_empty() {
                return Err(Error::invalid("A conversation needs a title."));
            }
            c.execute("UPDATE conversations SET title=?2 WHERE id=?1", params![id, t])?;
        }
        if let Some(v) = p.pinned {
            c.execute("UPDATE conversations SET pinned=?2 WHERE id=?1", params![id, v])?;
        }
        if let Some(v) = &p.folder {
            let v: String = v.trim().chars().take(60).collect();
            c.execute("UPDATE conversations SET folder=?2 WHERE id=?1", params![id, v])?;
        }
    }
    get(st, id)
}

pub fn delete(st: &AppState, id: i64) -> Result<()> {
    st.db.lock().execute("DELETE FROM conversations WHERE id=?1", [id])?;
    Ok(())
}

pub fn clear(st: &AppState, id: i64) -> Result<()> {
    st.db.lock().execute("DELETE FROM messages WHERE conversation_id=?1", [id])?;
    Ok(())
}

pub fn messages(st: &AppState, conv: i64, before: Option<i64>, limit: u32) -> Result<Vec<Message>> {
    let c = st.db.lock();
    let mut q = c.prepare_cached(&format!(
        "SELECT * FROM (SELECT {MSG} FROM messages WHERE conversation_id=?1 AND id < ?2 ORDER BY id DESC LIMIT ?3) ORDER BY id"
    ))?;
    let r = q.query_map(params![conv, before.unwrap_or(i64::MAX), limit], message)?.collect::<rusqlite::Result<_>>()?;
    Ok(r)
}

pub fn message_by_id(st: &AppState, id: i64) -> Result<Message> {
    st.db
        .lock()
        .query_row(&format!("SELECT {MSG} FROM messages WHERE id=?1"), [id], message)
        .optional()?
        .ok_or_else(|| Error::NotFound("That message no longer exists.".into()))
}

pub struct NewMessage<'a> {
    pub role: &'a str,
    pub content: &'a str,
    pub status: &'a str,
    pub provider: Option<&'a str>,
    pub model: Option<&'a str>,
    pub attachments: &'a [Attachment],
}

pub fn add_message(st: &AppState, conv: i64, m: NewMessage) -> Result<Message> {
    let t = now();
    let id = {
        let mut c = st.db.lock();
        let tx = c.transaction()?;
        tx.execute(
            "INSERT INTO messages(conversation_id,role,content,status,provider,model,attachments,created_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",
            params![conv, m.role, m.content, m.status, m.provider, m.model, serde_json::to_string(m.attachments)?, t],
        )?;
        let id = tx.last_insert_rowid();
        tx.execute(
            "UPDATE conversations SET updated_at=?2, provider=coalesce(?3,provider), model=coalesce(?4,model) WHERE id=?1",
            params![conv, t, m.provider, m.model],
        )?;
        tx.commit()?;
        id
    };
    message_by_id(st, id)
}

pub fn save_message(st: &AppState, m: &Message) -> Result<()> {
    st.db.lock().execute(
        "UPDATE messages SET content=?2,reasoning=?3,status=?4,error=?5,tokens_in=?6,tokens_out=?7,latency_ms=?8,first_token_ms=?9,tools=?10,provider=?11,model=?12 WHERE id=?1",
        params![m.id, m.content, m.reasoning, m.status, m.error, m.tokens_in, m.tokens_out, m.latency_ms, m.first_token_ms, serde_json::to_string(&m.tools)?, m.provider, m.model],
    )?;
    Ok(())
}

/// Removes a message and everything after it.
pub fn truncate_from(st: &AppState, conv: i64, id: i64) -> Result<()> {
    st.db.lock().execute("DELETE FROM messages WHERE conversation_id=?1 AND id>=?2", [conv, id])?;
    Ok(())
}

/// Copies a conversation up to and including `upto` into a new one.
pub fn branch(st: &AppState, upto: i64) -> Result<Conversation> {
    let m = message_by_id(st, upto)?;
    let src = get(st, m.conversation_id)?;
    let t = now();
    let id = {
        let mut c = st.db.lock();
        let tx = c.transaction()?;
        tx.execute(
            "INSERT INTO conversations(title,folder,provider,model,parent_id,temporary,created_at,updated_at)
             SELECT ?2,folder,provider,model,id,temporary,?3,?3 FROM conversations WHERE id=?1",
            params![src.id, format!("{} (branch)", src.title.trim_end_matches(" (branch)")), t],
        )?;
        let id = tx.last_insert_rowid();
        tx.execute(
            "INSERT INTO messages(conversation_id,role,content,reasoning,status,error,provider,model,tokens_in,tokens_out,latency_ms,first_token_ms,attachments,tools,created_at)
             SELECT ?1,role,content,reasoning,status,error,provider,model,tokens_in,tokens_out,latency_ms,first_token_ms,attachments,tools,created_at
             FROM messages WHERE conversation_id=?2 AND id<=?3 ORDER BY id",
            params![id, src.id, upto],
        )?;
        tx.commit()?;
        id
    };
    get(st, id)
}

pub fn markdown(st: &AppState, id: i64) -> Result<String> {
    let c = get(st, id)?;
    let mut out = format!("# {}\n", c.title);
    for m in messages(st, id, None, 100_000)? {
        let when = chrono::DateTime::from_timestamp_millis(m.created_at).map(|d| d.with_timezone(&chrono::Local).format("%Y-%m-%d %H:%M").to_string());
        out += &format!("\n## {} · {}\n\n{}\n", if m.role == "user" { "You" } else { "NEXUS" }, when.unwrap_or_default(), m.content.trim());
        for a in &m.attachments {
            out += &format!("\n*Attached: {}*\n", a.name);
        }
    }
    Ok(out)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Stats {
    pub conversations: i64,
    pub messages: i64,
    pub responses: i64,
    pub avg_response_ms: Option<f64>,
    pub success_rate: Option<f64>,
    pub tokens_out: i64,
    pub tokens_per_second: Option<f64>,
    pub uptime: Option<f64>,
    /// One value per day, oldest first, seven days.
    pub trend: Vec<Day>,
    pub uptime_trend: Vec<Option<f64>>,
}
#[derive(Debug, Default, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Day {
    pub conversations: i64,
    pub messages: i64,
    pub avg_ms: Option<f64>,
    pub success: Option<f64>,
}

pub fn stats(st: &AppState, provider: Option<&str>) -> Result<Stats> {
    let c = st.db.lock();
    let one = |q: &str| c.query_row(q, [], |r| r.get::<_, i64>(0));
    let opt = |q: &str| c.query_row(q, [], |r| r.get::<_, Option<f64>>(0));
    const AI: &str = "role='assistant' AND status IN ('ok','error') AND provider<>'nexus'";
    let day = 86_400_000i64;
    let start = {
        use chrono::TimeZone;
        let d = chrono::Local::now().date_naive().and_hms_opt(0, 0, 0).unwrap_or_default();
        chrono::Local.from_local_datetime(&d).earliest().map_or_else(now, |d| d.timestamp_millis())
    };
    let mut trend = vec![];
    for i in (0..7).rev() {
        let (a, b) = (start - i * day, start - (i - 1) * day);
        trend.push(Day {
            conversations: c.query_row("SELECT count(*) FROM conversations WHERE created_at>=?1 AND created_at<?2", [a, b], |r| r.get(0))?,
            messages: c.query_row("SELECT count(*) FROM messages WHERE created_at>=?1 AND created_at<?2", [a, b], |r| r.get(0))?,
            avg_ms: c.query_row(&format!("SELECT avg(latency_ms) FROM messages WHERE {AI} AND status='ok' AND created_at>=?1 AND created_at<?2"), [a, b], |r| r.get(0))?,
            success: c.query_row(&format!("SELECT avg(status='ok')*100.0 FROM messages WHERE {AI} AND created_at>=?1 AND created_at<?2"), [a, b], |r| r.get(0))?,
        });
    }
    let since = now() - day;
    let p = provider.unwrap_or("");
    let uptime = c.query_row("SELECT avg(ok)*100.0 FROM health WHERE provider=?1 AND ts>=?2", params![p, since], |r| r.get(0))?;
    let mut uptime_trend = vec![];
    for i in 0..12 {
        let a = since + i * day / 12;
        uptime_trend.push(c.query_row("SELECT avg(ok)*100.0 FROM health WHERE provider=?1 AND ts>=?2 AND ts<?3", params![p, a, a + day / 12], |r| r.get(0))?);
    }
    Ok(Stats {
        conversations: one("SELECT count(*) FROM conversations")?,
        messages: one("SELECT count(*) FROM messages")?,
        responses: one("SELECT count(*) FROM messages WHERE role='assistant' AND status='ok'")?,
        avg_response_ms: opt(&format!("SELECT avg(latency_ms) FROM messages WHERE {AI} AND status='ok'"))?,
        success_rate: opt(&format!("SELECT avg(status='ok')*100.0 FROM messages WHERE {AI}"))?,
        tokens_out: one("SELECT coalesce(sum(tokens_out),0) FROM messages")?,
        tokens_per_second: opt("SELECT sum(tokens_out)*1000.0/nullif(sum(latency_ms-coalesce(first_token_ms,0)),0) FROM messages WHERE status='ok' AND tokens_out>0 AND latency_ms>0")?,
        uptime,
        trend,
        uptime_trend,
    })
}

pub fn star(st: &AppState, id: i64, on: bool) -> Result<()> {
    st.db.lock().execute("UPDATE messages SET starred=?2 WHERE id=?1", params![id, on])?;
    Ok(())
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Starred {
    pub id: i64,
    pub conversation_id: i64,
    pub conversation: String,
    pub role: String,
    pub excerpt: String,
    pub created_at: i64,
}
pub fn starred(st: &AppState) -> Result<Vec<Starred>> {
    let c = st.db.lock();
    let mut q = c.prepare("SELECT m.id,m.conversation_id,c.title,m.role,m.content,m.created_at FROM messages m JOIN conversations c ON c.id=m.conversation_id WHERE m.starred=1 ORDER BY m.id DESC LIMIT 300")?;
    let r = q
        .query_map([], |r| Ok(Starred { id: r.get(0)?, conversation_id: r.get(1)?, conversation: r.get(2)?, role: r.get(3)?, excerpt: clip(&r.get::<_, String>(4)?, 260), created_at: r.get(5)? }))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(r)
}

/// How NEXUS has been used. Counted from the local database whenever it is asked for, and stored nowhere else.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Insights {
    /// Messages the user wrote per day, oldest first, ending today.
    pub days: Vec<i64>,
    pub hours: Vec<i64>,
    pub models: Vec<(String, i64)>,
    pub actions: Vec<(String, i64)>,
    pub streak: i64,
    pub words: i64,
    pub tasks_done: i64,
    pub focus_minutes: i64,
    pub starred: i64,
}
pub fn insights(st: &AppState) -> Result<Insights> {
    const SPAN: i64 = 84;
    let c = st.db.lock();
    let pairs = |sql: &str| -> rusqlite::Result<Vec<(i64, i64)>> { c.prepare(sql)?.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect() };
    let one = |sql: &str| c.query_row(sql, [], |r| r.get::<_, i64>(0));
    let mut days = vec![0; SPAN as usize];
    for (ago, n) in pairs(
        "SELECT CAST(julianday(date('now','localtime'))-julianday(date(created_at/1000,'unixepoch','localtime')) AS INTEGER) d, count(*)
         FROM messages WHERE role='user' GROUP BY d",
    )? {
        if (0..SPAN).contains(&ago) {
            days[(SPAN - 1 - ago) as usize] = n;
        }
    }
    let mut hours = vec![0; 24];
    for (h, n) in pairs("SELECT CAST(strftime('%H',created_at/1000,'unixepoch','localtime') AS INTEGER) h, count(*) FROM messages WHERE role='user' GROUP BY h")? {
        if let Some(x) = hours.get_mut(h as usize) {
            *x = n;
        }
    }
    let models = c
        .prepare("SELECT model,count(*) n FROM messages WHERE role='assistant' AND model IS NOT NULL AND provider<>'nexus' GROUP BY model ORDER BY n DESC LIMIT 5")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let actions = c
        .prepare("SELECT json_extract(j.value,'$.title') t,count(*) n FROM messages m, json_each(m.tools) j WHERE m.tools<>'[]' AND json_extract(j.value,'$.status')='ok' AND json_extract(j.value,'$.name')<>'switch_model' GROUP BY t ORDER BY n DESC LIMIT 5")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    // A day that has only just begun does not break a streak.
    let back = days.iter().rev().skip(usize::from(days.last() == Some(&0)));
    Ok(Insights {
        streak: back.take_while(|n| **n > 0).count() as i64,
        words: one("SELECT coalesce(sum(length(trim(content))-length(replace(trim(content),' ',''))+1),0) FROM messages WHERE role='user' AND content<>''")?,
        tasks_done: one("SELECT count(*) FROM tasks WHERE status='completed'")?,
        focus_minutes: one("SELECT coalesce(sum(minutes),0) FROM focus")?,
        starred: one("SELECT count(*) FROM messages WHERE starred=1")?,
        days,
        hours,
        models,
        actions,
    })
}

/// Retention and temporary conversations.
pub fn purge(st: &AppState) -> Result<usize> {
    let days = st.cfg().retention_days;
    let c = st.db.lock();
    let mut n = c.execute("DELETE FROM conversations WHERE temporary=1", [])?;
    if days > 0 {
        let cut = now() - i64::from(days) * 86_400_000;
        n += c.execute("DELETE FROM conversations WHERE pinned=0 AND updated_at<?1", [cut])?;
        c.execute("DELETE FROM activity WHERE ts<?1", [cut])?;
    }
    c.execute("DELETE FROM activity WHERE id <= (SELECT max(id) FROM activity) - 50000", [])?;
    c.execute("DELETE FROM health WHERE ts<?1", [now() - 7 * 86_400_000])?;
    Ok(n)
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
    fn msg(st: &AppState, c: i64, role: &str, text: &str) -> Message {
        add_message(st, c, NewMessage { role, content: text, status: "ok", provider: None, model: None, attachments: &[] }).unwrap()
    }
    #[test]
    fn titles() {
        assert_eq!(title_from("  "), "New conversation");
        assert_eq!(title_from("Hello there"), "Hello there");
        let t = title_from("Can you help me plan a Python project for a personal finance tracker?");
        assert!(t.ends_with('…') && t.chars().count() <= 42, "{t}");
        assert!(title_from(&"字".repeat(100)).chars().count() <= 42);
    }
    #[test]
    fn lifecycle_search_branch_and_cascade() {
        let (_d, s) = state();
        let c = create(&s, "Plan", false).unwrap();
        msg(&s, c, "user", "about budgets");
        let a = msg(&s, c, "assistant", "reply one");
        msg(&s, c, "user", "second");
        assert_eq!(list(&s, Some("budgets")).unwrap().len(), 1);
        assert!(list(&s, Some("100%")).unwrap().is_empty());
        let b = branch(&s, a.id).unwrap();
        assert_eq!((b.messages, b.parent_id), (2, Some(c)));
        update(&s, c, &Patch { pinned: Some(true), title: Some("New".into()), ..Default::default() }).unwrap();
        assert_eq!(list(&s, None).unwrap()[0].title, "New");
        assert!(update(&s, c, &Patch { title: Some("  ".into()), ..Default::default() }).is_err());
        delete(&s, c).unwrap();
        assert!(messages(&s, c, None, 10).unwrap().is_empty());
        assert_eq!(get(&s, b.id).unwrap().messages, 2);
    }
    #[test]
    fn stats_count_only_real_replies() {
        let (_d, s) = state();
        let st0 = stats(&s, None).unwrap();
        assert_eq!((st0.avg_response_ms, st0.success_rate, st0.uptime), (None, None, None));
        let c = create(&s, "x", false).unwrap();
        for (status, ms) in [("ok", 1000), ("ok", 3000), ("error", 50)] {
            let mut m = add_message(&s, c, NewMessage { role: "assistant", content: "x", status, provider: Some("p"), model: None, attachments: &[] }).unwrap();
            m.latency_ms = Some(ms);
            save_message(&s, &m).unwrap();
        }
        let r = stats(&s, None).unwrap();
        assert_eq!(r.avg_response_ms, Some(2000.0));
        assert!((r.success_rate.unwrap() - 66.67).abs() < 0.1);
        assert_eq!((r.trend.len(), r.trend[6].messages), (7, 3));
    }
    #[test]
    fn unsaved_and_expired_conversations_are_purged_but_pins_stay() {
        let (_d, s) = state();
        let old = create(&s, "old", false).unwrap();
        let pin = create(&s, "pin", false).unwrap();
        s.db.lock().execute("UPDATE conversations SET updated_at=0, pinned=(id=?1)", [pin]).unwrap();
        s.settings.write().unwrap().save_conversations = false;
        create(&s, "temp", false).unwrap();
        purge(&s).unwrap();
        assert_eq!(list(&s, None).unwrap().len(), 2);
        s.settings.write().unwrap().retention_days = 30;
        purge(&s).unwrap();
        assert!(get(&s, old).is_err() && get(&s, pin).is_ok());
    }
    #[test]
    fn long_conversations_page() {
        let (_d, s) = state();
        let c = create(&s, "x", false).unwrap();
        for i in 0..120 {
            msg(&s, c, "user", &i.to_string());
        }
        let last = messages(&s, c, None, 50).unwrap();
        assert_eq!((last.len(), last[49].content.as_str()), (50, "119"));
        assert_eq!(messages(&s, c, Some(last[0].id), 50).unwrap()[49].content, "69");
    }
    #[test]
    fn stars_private_chats_and_insights() {
        let (_d, s) = state();
        let c = create(&s, "Kept", false).unwrap();
        let m = msg(&s, c, "user", "one two three");
        star(&s, m.id, true).unwrap();
        assert_eq!((starred(&s).unwrap()[0].conversation.as_str(), message_by_id(&s, m.id).unwrap().starred), ("Kept", true));
        let p = create(&s, "Private", true).unwrap();
        assert!(get(&s, p).unwrap().temporary && !get(&s, c).unwrap().temporary);
        let i = insights(&s).unwrap();
        assert_eq!((i.days.len(), i.days[83], i.hours.iter().sum::<i64>(), i.streak, i.words, i.starred), (84, 1, 1, 1, 3, 1));
        purge(&s).unwrap();
        assert_eq!(list(&s, None).unwrap().len(), 1);
    }
}
