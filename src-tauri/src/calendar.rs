//! Calendars: the user's own, files from other programs, addresses that are read again by themselves, and public
//! holidays. The secret address of a subscribed calendar lies in Windows Credential Manager and never in the database.
use crate::{
    activity,
    actions::defs,
    credentials,
    db::now,
    error::{Error, Result},
    ics::{self, Entry},
    state::AppState,
    tools::{self, Def, Risk},
};
use chrono::{DateTime, Duration, Local, NaiveDate, NaiveTime, TimeZone, Utc};
use futures_util::StreamExt;
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    sync::Mutex,
};
use tauri::{AppHandle, Emitter, Manager};

const DAY: i64 = 86_400_000;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Calendar {
    pub id: i64,
    pub name: String,
    /// Colour as an angle on the colour wheel, so that it fits every theme.
    pub hue: i64,
    /// own, file, web, holidays
    pub kind: String,
    pub host: String,
    pub visible: bool,
    /// Minutes before every event at which NEXUS speaks up. -1: only when the event asks for it. -2: never.
    pub alert: i64,
    pub synced_at: Option<i64>,
    pub error: String,
    pub events: i64,
}
fn calendar(r: &rusqlite::Row) -> rusqlite::Result<Calendar> {
    Ok(Calendar { id: r.get(0)?, name: r.get(1)?, hue: r.get(2)?, kind: r.get(3)?, host: r.get(4)?, visible: r.get(5)?, alert: r.get(6)?, synced_at: r.get(7)?, error: r.get(8)?, events: r.get(9)? })
}
const CALENDAR: &str = "SELECT id,name,hue,kind,host,visible,alert,synced_at,error,(SELECT count(*) FROM events WHERE calendar_id=calendars.id) FROM calendars";
pub fn list(st: &AppState) -> Result<Vec<Calendar>> {
    let c = st.db.lock();
    let mut q = c.prepare(&format!("{CALENDAR} ORDER BY kind<>'own', name COLLATE NOCASE"))?;
    let r = q.query_map([], calendar)?.collect::<rusqlite::Result<_>>()?;
    Ok(r)
}
pub fn get(st: &AppState, id: i64) -> Result<Calendar> {
    st.db.lock().query_row(&format!("{CALENDAR} WHERE id=?1"), [id], calendar).optional()?.ok_or_else(|| Error::NotFound("That calendar no longer exists.".into()))
}
fn name_of(s: &str) -> Result<String> {
    let t: String = s.trim().chars().take(100).collect();
    if t.is_empty() { Err(Error::invalid("Give the calendar a name.")) } else { Ok(t) }
}
fn create(st: &AppState, name: &str, kind: &str, host: &str) -> Result<i64> {
    let name = name_of(name)?;
    let c = st.db.lock();
    // The next colour that is far from those in use.
    let n: i64 = c.query_row("SELECT count(*) FROM calendars", [], |r| r.get(0))?;
    c.execute("INSERT INTO calendars(name,hue,kind,host,created_at) VALUES(?1,?2,?3,?4,?5)", params![name, (205 + n * 137) % 360, kind, host, now()])?;
    Ok(c.last_insert_rowid())
}
pub fn new(st: &AppState, name: &str) -> Result<i64> {
    create(st, name, "own", "")
}
/// The calendar for events that are written in NEXUS. It appears with the first of them.
fn own(st: &AppState) -> Result<i64> {
    let id = st.db.lock().query_row("SELECT id FROM calendars WHERE kind='own' ORDER BY id LIMIT 1", [], |r| r.get(0)).optional()?;
    match id {
        Some(i) => Ok(i),
        None => create(st, "My calendar", "own", ""),
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Change {
    name: Option<String>,
    hue: Option<i64>,
    visible: Option<bool>,
    alert: Option<i64>,
}
pub fn change(st: &AppState, id: i64, p: &Change) -> Result<()> {
    let old = get(st, id)?;
    let name = p.name.as_deref().map_or(Ok(old.name), name_of)?;
    st.db.lock().execute("UPDATE calendars SET name=?2,hue=?3,visible=?4,alert=?5 WHERE id=?1", params![id, name, p.hue.unwrap_or(old.hue).rem_euclid(360), p.visible.unwrap_or(old.visible), p.alert.unwrap_or(old.alert).clamp(-2, 10_080)])?;
    Ok(())
}
fn secret(id: i64) -> String {
    format!("calendar-{id}")
}
pub fn remove(st: &AppState, id: i64) -> Result<()> {
    credentials::delete(&secret(id))?;
    st.db.lock().execute("DELETE FROM calendars WHERE id=?1", [id])?;
    Ok(())
}

fn put(c: &rusqlite::Connection, calendar: i64, e: &Entry) -> Result<i64> {
    c.execute(
        "INSERT INTO events(calendar_id,uid,title,place,note,url,start_at,end_at,all_day,zone,rule,skip,also,instead,cancelled,alarm,updated_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17)",
        params![calendar, e.uid, e.title, e.place, e.note, e.url, e.start, e.end, e.all_day, e.zone, e.rule, serde_json::to_string(&e.skip)?, serde_json::to_string(&e.also)?, e.instead, e.cancelled, e.alarm, now()],
    )?;
    Ok(c.last_insert_rowid())
}
const EVENT: &str = "SELECT id,calendar_id,uid,title,place,note,url,start_at,end_at,all_day,zone,rule,skip,also,instead,cancelled,alarm FROM events";
fn event(r: &rusqlite::Row) -> rusqlite::Result<(i64, i64, Entry)> {
    let list = |i: usize| -> rusqlite::Result<Vec<i64>> { Ok(serde_json::from_str(&r.get::<_, String>(i)?).unwrap_or_default()) };
    Ok((r.get(0)?, r.get(1)?, Entry { uid: r.get(2)?, title: r.get(3)?, place: r.get(4)?, note: r.get(5)?, url: r.get(6)?, start: r.get(7)?, end: r.get(8)?, all_day: r.get(9)?, zone: r.get(10)?, rule: r.get(11)?, skip: list(12)?, also: list(13)?, instead: r.get(14)?, cancelled: r.get(15)?, alarm: r.get(16)? }))
}
fn entries(st: &AppState, calendar: Option<i64>) -> Result<Vec<(i64, i64, Entry)>> {
    let c = st.db.lock();
    let mut q = c.prepare(&format!("{EVENT} WHERE ?1 IS NULL OR calendar_id=?1"))?;
    let r = q.query_map([calendar], event)?.collect::<rusqlite::Result<_>>()?;
    Ok(r)
}

/// One event at one time, as it is shown.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Shown {
    pub id: i64,
    pub calendar: i64,
    pub calendar_name: String,
    pub hue: i64,
    pub title: String,
    pub place: String,
    pub note: String,
    pub url: String,
    pub start: i64,
    pub end: i64,
    pub all_day: bool,
    pub rule: String,
    /// The start as it stands in the calendar, by which one repetition is named.
    pub key: i64,
    pub alarm: Option<i64>,
    pub editable: bool,
}
/// Whole days are stored at midnight UTC and shown at midnight here.
fn local_day(ms: i64) -> i64 {
    let d = DateTime::<Utc>::from_timestamp_millis(ms).unwrap_or_default().date_naive();
    midnight(d)
}
fn midnight(d: NaiveDate) -> i64 {
    (0..4).find_map(|h| Local.from_local_datetime(&(d.and_time(NaiveTime::MIN) + Duration::hours(h))).earliest()).map_or(0, |d| d.timestamp_millis())
}
fn utc_day(ms: i64) -> i64 {
    Local.timestamp_millis_opt(ms).earliest().map_or(0, |d| d.date_naive().and_time(NaiveTime::MIN).and_utc().timestamp_millis())
}

pub fn between(st: &AppState, from: i64, to: i64, hidden: bool) -> Result<Vec<Shown>> {
    let cals: HashMap<i64, Calendar> = list(st)?.into_iter().filter(|c| hidden || c.visible).map(|c| (c.id, c)).collect();
    let all: Vec<_> = entries(st, None)?.into_iter().filter(|e| cals.contains_key(&e.1)).collect();
    // A changed repetition stands for the one it replaces.
    let replaced: HashSet<(i64, &str, i64)> = all.iter().filter_map(|(_, c, e)| e.instead.map(|i| (*c, e.uid.as_str(), i))).collect();
    let mut out = vec![];
    for (id, c, e) in all.iter().filter(|e| !e.2.cancelled) {
        let k = &cals[c];
        // Days here may begin up to 14 hours before or after midnight UTC.
        let wide = if e.all_day { DAY } else { 0 };
        for s in ics::starts(e, from - wide, to + wide) {
            if e.instead.is_none() && replaced.contains(&(*c, e.uid.as_str(), s)) {
                continue;
            }
            let (start, end) = if e.all_day { (local_day(s), local_day(s + (e.end - e.start))) } else { (s, s + (e.end - e.start)) };
            if start >= to || (end <= from && !(end == start && start >= from)) {
                continue;
            }
            out.push(Shown { id: *id, calendar: *c, calendar_name: k.name.clone(), hue: k.hue, title: e.title.clone(), place: e.place.clone(), note: e.note.clone(), url: e.url.clone(), start, end, all_day: e.all_day, rule: e.rule.clone(), key: s, alarm: e.alarm, editable: matches!(k.kind.as_str(), "own" | "file") });
        }
    }
    out.sort_by(|a, b| (a.start, !a.all_day, &a.title).cmp(&(b.start, !b.all_day, &b.title)));
    out.truncate(5000);
    Ok(out)
}
/// Events whose words fit, the next ones first and then the past ones.
pub fn search(st: &AppState, q: &str) -> Result<Vec<Shown>> {
    let words: Vec<String> = q.to_lowercase().split_whitespace().map(Into::into).collect();
    if words.is_empty() {
        return Ok(vec![]);
    }
    let t = now();
    let fits = |s: &Shown| { let all = format!("{} {} {} {}", s.title, s.place, s.note, s.calendar_name).to_lowercase(); words.iter().all(|w| all.contains(w)) };
    let mut seen = HashSet::new();
    let mut v: Vec<Shown> = between(st, t - 730 * DAY, t + 730 * DAY, true)?.into_iter().filter(fits).collect();
    v.sort_by_key(|s| (s.end < t, (s.start - t).abs()));
    // Of a repeated event the nearest is enough.
    v.retain(|s| s.rule.is_empty() || seen.insert(s.id));
    v.truncate(60);
    Ok(v)
}

/// What the form sends. Times are those of this computer.
#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Draft {
    pub id: i64,
    pub calendar: i64,
    /// Changes only the repetition with this key.
    pub key: Option<i64>,
    pub title: String,
    pub place: String,
    pub note: String,
    pub url: String,
    pub start: i64,
    pub end: i64,
    pub all_day: bool,
    pub rule: String,
    pub alarm: Option<i64>,
}
fn writable(st: &AppState, id: i64) -> Result<()> {
    if matches!(get(st, id)?.kind.as_str(), "own" | "file") { Ok(()) } else { Err(Error::Denied("This calendar comes from somewhere else, so its events are changed there. You can copy an event into your own calendar.".into())) }
}
fn stored(st: &AppState, id: i64) -> Result<(i64, i64, Entry)> {
    st.db.lock().query_row(&format!("{EVENT} WHERE id=?1"), [id], event).optional()?.ok_or_else(|| Error::NotFound("That event no longer exists.".into()))
}
pub fn save(st: &AppState, d: &Draft) -> Result<i64> {
    let title: String = d.title.trim().replace('\n', " ").chars().take(500).collect();
    if title.is_empty() {
        return Err(Error::invalid("An event needs a title."));
    }
    if d.end < d.start || d.start <= 0 || d.end - d.start > 366 * DAY {
        return Err(Error::invalid("The end must come after the start."));
    }
    if !ics::valid_rule(&d.rule) {
        return Err(Error::invalid("That repetition is not understood."));
    }
    if !d.url.trim().is_empty() {
        tools::check_url(&d.url)?;
    }
    let (start, end) = if d.all_day { let s = utc_day(d.start); (s, utc_day(d.end).max(s + DAY)) } else { (d.start, d.end) };
    let mut e = Entry { title, place: d.place.trim().chars().take(1000).collect(), note: d.note.trim().chars().take(20_000).collect(), url: d.url.trim().into(), start, end, all_day: d.all_day, zone: ics::here().name().into(), rule: d.rule.clone(), alarm: d.alarm.map(|a| a.clamp(0, 40_320)), ..Default::default() };
    let target = if d.calendar == 0 { own(st)? } else { d.calendar };
    writable(st, target)?;
    let fresh = || format!("{}-{}@nexus", now(), st.id());
    if d.id == 0 {
        e.uid = fresh();
        return put(&st.db.lock(), target, &e);
    }
    let (id, from, old) = stored(st, d.id)?;
    writable(st, from)?;
    if let Some(k) = d.key.filter(|_| !old.rule.is_empty()) {
        // Only this one time: the series leaves it out, and it becomes an event of its own.
        leave_out(st, id, &old, k)?;
        (e.uid, e.rule) = (fresh(), String::new());
        return put(&st.db.lock(), target, &e);
    }
    let c = st.db.lock();
    // Exceptions belong to the old times. They stay as long as the rhythm does.
    let same = old.rule == e.rule && old.start == e.start && old.all_day == e.all_day;
    let (skip, also) = if same { (old.skip, old.also) } else { (vec![], vec![]) };
    c.execute(
        "UPDATE events SET calendar_id=?2,title=?3,place=?4,note=?5,url=?6,start_at=?7,end_at=?8,all_day=?9,zone=?10,rule=?11,skip=?12,also=?13,alarm=?14,updated_at=?15 WHERE id=?1",
        params![id, target, e.title, e.place, e.note, e.url, e.start, e.end, e.all_day, if same { old.zone } else { e.zone }, e.rule, serde_json::to_string(&skip)?, serde_json::to_string(&also)?, e.alarm, now()],
    )?;
    Ok(id)
}
fn leave_out(st: &AppState, id: i64, e: &Entry, key: i64) -> Result<()> {
    let mut skip = e.skip.clone();
    skip.push(key);
    st.db.lock().execute("UPDATE events SET skip=?2,updated_at=?3 WHERE id=?1", params![id, serde_json::to_string(&skip)?, now()])?;
    Ok(())
}
pub fn delete(st: &AppState, id: i64, key: Option<i64>) -> Result<String> {
    let (id, c, e) = stored(st, id)?;
    writable(st, c)?;
    match key.filter(|_| !e.rule.is_empty()) {
        Some(k) => leave_out(st, id, &e, k)?,
        None => {
            // The changed repetitions of a series go with it.
            let db = st.db.lock();
            db.execute("DELETE FROM events WHERE id=?1", [id])?;
            if e.instead.is_none() {
                db.execute("DELETE FROM events WHERE calendar_id=?1 AND uid=?2 AND instead IS NOT NULL", params![c, e.uid])?;
            }
        }
    }
    Ok(e.title)
}
/// An event of a calendar that cannot be changed, copied into the user's own.
pub fn copy(st: &AppState, id: i64) -> Result<i64> {
    let (_, _, mut e) = stored(st, id)?;
    e.uid = format!("{}-{}@nexus", now(), st.id());
    e.instead = None;
    let to = own(st)?;
    put(&st.db.lock(), to, &e)
}

// ---- files

/// What was found in a file, shown before anything is stored.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Found {
    pub token: u64,
    pub name: String,
    pub file: String,
    pub count: usize,
    pub repeated: usize,
    pub first: Option<i64>,
    pub last: Option<i64>,
    pub samples: Vec<String>,
}
static WAITING: Mutex<Vec<(u64, Vec<Entry>)>> = Mutex::new(vec![]);
fn waiting() -> std::sync::MutexGuard<'static, Vec<(u64, Vec<Entry>)>> {
    WAITING.lock().unwrap_or_else(|p| p.into_inner())
}
pub fn is_file(p: &Path) -> bool {
    matches!(crate::documents::ext(p).as_str(), "ics" | "ical" | "ifb" | "icalendar")
}
/// Reads calendar files, also inside the archive in which Google hands out all calendars at once.
pub fn read(st: &AppState, paths: Vec<PathBuf>) -> Result<Vec<Found>> {
    use std::io::Read;
    let mut texts: Vec<(String, String)> = vec![];
    for p in paths.iter().take(30) {
        let file = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        if std::fs::metadata(p)?.len() > ics::MAX_BYTES as u64 {
            return Err(Error::invalid(format!("{file} is too large for a calendar.")));
        }
        if crate::documents::ext(p) == "zip" {
            let bad = |_| Error::invalid(format!("{file} cannot be opened."));
            let mut z = zip::ZipArchive::new(std::fs::File::open(p)?).map_err(bad)?;
            for i in 0..z.len().min(200) {
                let f = z.by_index(i).map_err(bad)?;
                let name = f.name().unwrap_or_default().rsplit('/').next().unwrap_or("").to_string();
                if name.to_lowercase().ends_with(".ics") {
                    let mut b = vec![];
                    f.take(ics::MAX_BYTES as u64).read_to_end(&mut b)?;
                    texts.push((name, ics::decode(&b)));
                }
            }
        } else {
            texts.push((file, ics::decode(&std::fs::read(p)?)));
        }
    }
    let mut out = vec![];
    for (file, t) in texts {
        let p = ics::parse(&t);
        if p.entries.is_empty() {
            continue;
        }
        let stem = file.rsplit_once('.').map_or(file.as_str(), |x| x.0).to_string();
        let token = st.id();
        let mut titles: Vec<&Entry> = p.entries.iter().collect();
        titles.sort_by_key(|e| (e.start - now()).abs());
        let mut samples: Vec<String> = vec![];
        for e in titles {
            if !e.title.is_empty() && !samples.contains(&e.title) {
                samples.push(activity::clip(&e.title, 80));
            }
            if samples.len() == 5 {
                break;
            }
        }
        out.push(Found { token, name: if p.name.is_empty() { stem } else { p.name }, file, count: p.entries.len(), repeated: p.entries.iter().filter(|e| !e.rule.is_empty()).count(), first: p.entries.iter().map(|e| e.start).min(), last: p.entries.iter().map(|e| e.start).max(), samples });
        let mut w = waiting();
        w.push((token, p.entries));
        let n = w.len();
        if n > 40 {
            w.drain(..n - 40);
        }
    }
    if out.is_empty() { Err(Error::invalid("There are no events in that file. NEXUS reads calendar files that end in .ics, and the .zip archive of Google Calendar.")) } else { Ok(out) }
}
/// Stores what was found. Events that are there already are renewed and not doubled.
pub fn import(st: &AppState, token: u64, name: &str, target: Option<i64>) -> Result<(i64, usize, usize)> {
    let list = { let w = waiting(); w.iter().find(|x| x.0 == token).map(|x| x.1.clone()) }.ok_or_else(|| Error::NotFound("Choose the file again.".into()))?;
    let id = match target {
        Some(t) => { writable(st, t)?; t }
        None => create(st, name, "file", "")?,
    };
    let (new, renewed) = store(st, id, &list, false)?;
    waiting().retain(|x| x.0 != token);
    Ok((id, new, renewed))
}
fn store(st: &AppState, id: i64, list: &[Entry], replace: bool) -> Result<(usize, usize)> {
    let mut c = st.db.lock();
    let t = c.transaction()?;
    let mut renewed = 0;
    if replace {
        t.execute("DELETE FROM events WHERE calendar_id=?1", [id])?;
    }
    for e in list {
        if !replace {
            renewed += t.execute("DELETE FROM events WHERE calendar_id=?1 AND uid=?2 AND instead IS ?3", params![id, e.uid, e.instead])?;
        }
        put(&t, id, e)?;
    }
    t.commit()?;
    Ok((list.len().saturating_sub(renewed), renewed))
}
pub fn export(st: &AppState, id: i64) -> Result<(String, String)> {
    let c = get(st, id)?;
    let e: Vec<Entry> = entries(st, Some(id))?.into_iter().map(|x| x.2).collect();
    Ok((c.name.clone(), ics::write(&c.name, &e)))
}

// ---- addresses

/// Calendar programs write `webcal:` for an ordinary web address.
fn address(url: &str) -> Result<reqwest::Url> {
    let u = url.trim();
    let low = u.to_lowercase();
    let u = if low.starts_with("webcals:") || low.starts_with("webcal:") { format!("https{}", &u[u.find(':').unwrap_or(0)..]) } else { u.to_string() };
    let u = reqwest::Url::parse(&u).map_err(|_| Error::invalid("That is not a valid web address."))?;
    let near = u.host_str().is_some_and(|h| h == "localhost" || h.ends_with(".local") || h.parse::<std::net::Ipv4Addr>().is_ok_and(|i| i.is_private() || i.is_loopback()));
    if u.host_str().is_none() || !(u.scheme() == "https" || (u.scheme() == "http" && near)) {
        return Err(Error::invalid("Use an address that begins with https:// or webcal://."));
    }
    // The page a person looks at is not the calendar behind it.
    if u.host_str() == Some("calendar.google.com") && !u.path().ends_with(".ics") {
        return Err(Error::invalid("This is the page of the calendar, not its data. In Google Calendar open the settings of the calendar and copy the “Secret address in iCal format”."));
    }
    Ok(u)
}
async fn download(st: &AppState, u: reqwest::Url) -> Result<String> {
    crate::web::online_allowed(st)?;
    let r = st.http.get(u).header("Accept", "text/calendar, text/plain;q=0.8, */*;q=0.1").timeout(std::time::Duration::from_secs(60)).send().await?;
    if !r.status().is_success() {
        return Err(Error::provider("rejected", match r.status().as_u16() {
            401 | 403 => "The calendar is not public. Use its secret address.".to_string(),
            404 | 410 => "There is no calendar at this address any more.".into(),
            c => format!("The calendar answered with error {c}."),
        }));
    }
    let (mut b, mut s) = (vec![], r.bytes_stream());
    while let Some(c) = s.next().await {
        b.extend_from_slice(&c?);
        if b.len() > ics::MAX_BYTES {
            return Err(Error::invalid("That calendar is too large."));
        }
    }
    let t = ics::decode(&b);
    if t.contains("BEGIN:VCALENDAR") { Ok(t) } else { Err(Error::invalid("There is no calendar at this address. It must lead to calendar data, normally ending in .ics.")) }
}
pub async fn subscribe(st: &AppState, url: &str, name: &str) -> Result<i64> {
    let u = address(url)?;
    let p = ics::parse(&download(st, u.clone()).await?);
    let host = u.host_str().unwrap_or("").to_string();
    let name = [name.trim(), p.name.as_str(), host.as_str()].into_iter().find(|n| !n.is_empty()).unwrap_or("").to_string();
    follow(st, u.as_str(), &name, "web", &host, &p.entries)
}
fn follow(st: &AppState, url: &str, name: &str, kind: &str, host: &str, list: &[Entry]) -> Result<i64> {
    let id = create(st, name, kind, host)?;
    let r = credentials::set(&secret(id), url).and_then(|()| store(st, id, list, true));
    if let Err(e) = r {
        remove(st, id)?;
        return Err(e);
    }
    st.db.lock().execute("UPDATE calendars SET synced_at=?2 WHERE id=?1", [id, now()])?;
    Ok(id)
}

/// Countries whose holidays Google keeps under a name instead of a code.
const NAMED: &[(&str, &str)] = &[
    ("at", "austrian"), ("au", "australian"), ("bg", "bulgarian"), ("br", "brazilian"), ("ca", "canadian"), ("cn", "china"), ("cz", "czech"), ("de", "german"), ("dk", "danish"), ("es", "spain"), ("fi", "finnish"), ("fr", "french"),
    ("gb", "uk"), ("gr", "greek"), ("hk", "hong_kong"), ("hr", "croatian"), ("hu", "hungarian"), ("id", "indonesian"), ("ie", "irish"), ("il", "jewish"), ("in", "indian"), ("it", "italian"), ("jp", "japanese"), ("kr", "south_korea"),
    ("lt", "lithuanian"), ("lv", "latvian"), ("mx", "mexican"), ("my", "malaysia"), ("nl", "dutch"), ("no", "norwegian"), ("nz", "new_zealand"), ("ph", "philippines"), ("pl", "polish"), ("pt", "portuguese"), ("ro", "romanian"),
    ("ru", "russian"), ("se", "swedish"), ("sg", "singapore"), ("si", "slovenian"), ("sk", "slovak"), ("tr", "turkish"), ("tw", "taiwan"), ("ua", "ukrainian"), ("us", "usa"), ("vn", "vietnamese"), ("za", "sa"),
];
pub const COUNTRIES: &str = "ad ae af ag ai al am ao ar at au aw az ba bb bd be bf bg bh bi bj bm bn bo br bs bt bw by bz ca cd cf cg ch ci cl cm cn co cr cu cv cw cy cz de dj dk dm do dz ec ee eg er es et fi fj fm fo fr ga gb gd ge gf gh gl gm gn gp gq gr gt gu gw gy hk hn hr ht hu id ie il in iq ir is it jm jo jp ke kg kh ki km kn kp kr kw ky kz la lb lc li lk lr ls lt lu lv ly ma mc md me mg mh mk ml mm mn mo mq mr mt mu mv mw mx my mz na nc ne ng ni nl no np nr nz om pa pe pf pg ph pk pl pr pt pw py qa re ro rs ru rw sa sb sc sd se sg si sk sl sm sn so sr ss st sv sy sz tc td tg th tj tl tm tn to tr tt tv tw tz ua ug us uy uz va vc ve vg vi vn vu ws xk ye za zm zw";
fn holidays(country: &str, lang: &str) -> Result<reqwest::Url> {
    if !COUNTRIES.split(' ').any(|c| c == country) {
        return Err(Error::invalid("There are no holidays for that country."));
    }
    let id = NAMED.iter().find(|n| n.0 == country).map_or_else(|| format!("{country}.official"), |n| n.1.into());
    let lang = Some(lang).filter(|l| (2..=6).contains(&l.len()) && l.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')).unwrap_or("en");
    reqwest::Url::parse(&format!("https://calendar.google.com/calendar/ical/{lang}.{id}%23holiday%40group.v.calendar.google.com/public/basic.ics")).map_err(|_| Error::invalid("That is not a valid web address."))
}
pub async fn add_holidays(st: &AppState, country: &str, name: &str) -> Result<i64> {
    let c = country.to_lowercase();
    let host = format!("holidays {c}");
    if list(st)?.iter().any(|x| x.host == host) {
        return Err(Error::invalid("These holidays are already in your calendar."));
    }
    let own = holidays(&c, &st.cfg().language)?;
    // Not every language is offered for every country.
    let (u, t) = match download(st, own.clone()).await {
        Ok(t) => (own, t),
        Err(e) if e.code() == "rejected" => { let u = holidays(&c, "en")?; let t = download(st, u.clone()).await?; (u, t) }
        Err(e) => return Err(e),
    };
    let p = ics::parse(&t);
    let id = follow(st, u.as_str(), if name.trim().is_empty() { &p.name } else { name }, "holidays", &host, &p.entries)?;
    change(st, id, &Change { alert: Some(-2), ..Default::default() })?;
    Ok(id)
}

/// Reads the addresses again. A calendar that cannot be reached keeps its events and says since when.
pub async fn sync(app: &AppHandle, only: Option<i64>, older_than: i64) -> Result<usize> {
    let st = app.state::<AppState>();
    if st.cfg().local_only {
        return if only.is_some() { Err(Error::Denied("Local-only mode is on, so NEXUS does not read from the internet.".into())) } else { Ok(0) };
    }
    let t = now();
    let mut n = 0;
    for c in list(&st)?.into_iter().filter(|c| matches!(c.kind.as_str(), "web" | "holidays") && only.is_none_or(|o| o == c.id)) {
        // Holidays change once a year.
        if t - c.synced_at.unwrap_or(0) < if c.kind == "holidays" { older_than * 24 } else { older_than } {
            continue;
        }
        let r = async {
            let u = credentials::get(&secret(c.id))?.ok_or_else(|| Error::NotFound("The address of this calendar is missing. Add it again.".into()))?;
            let p = ics::parse(&download(&st, address(&u)?).await?);
            store(&st, c.id, &p.entries, true)
        }
        .await;
        let (at, e) = match &r { Ok(_) => (Some(now()), String::new()), Err(e) => (c.synced_at, e.to_string()) };
        st.db.lock().execute("UPDATE calendars SET synced_at=?2,error=?3 WHERE id=?1", params![c.id, at, e])?;
        n += usize::from(r.is_ok());
        if let (Some(_), Err(e)) = (only, r) {
            let _ = app.emit("changed", "calendar");
            return Err(e);
        }
    }
    if n > 0 {
        let _ = app.emit("changed", "calendar");
    }
    Ok(n)
}

// ---- reminding

/// Events whose reminder falls between the two times.
fn due(st: &AppState, from: i64, to: i64) -> Result<Vec<(Shown, i64)>> {
    let alerts: HashMap<i64, i64> = list(st)?.into_iter().map(|c| (c.id, c.alert)).collect();
    let far = 28 * DAY;
    Ok(between(st, from, to + far, false)?
        .into_iter()
        .filter_map(|e| {
            let m = match alerts.get(&e.calendar).copied().unwrap_or(-1) {
                -2 => return None,
                -1 => e.alarm?,
                // A whole day has no hour at which it begins, so only its own reminder counts.
                _ if e.all_day => e.alarm?,
                a => e.alarm.unwrap_or(a),
            };
            let at = e.start - m * 60_000;
            (at > from && at <= to).then_some((e, m))
        })
        .collect())
}
pub fn start(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let mut last = now() - 60_000;
        let mut round = 0u32;
        loop {
            tokio::time::sleep(std::time::Duration::from_secs(20)).await;
            let t = now();
            // After sleep of the computer, reminders of the last quarter of an hour still help.
            let a = app.clone();
            let from = last.max(t - 900_000);
            let r = tauri::async_runtime::spawn_blocking(move || due(&a.state::<AppState>(), from, t)).await;
            last = t;
            for (e, m) in r.ok().and_then(|r| r.ok()).unwrap_or_default() {
                let when = Local.timestamp_millis_opt(e.start).earliest().map(|d| d.format("%H:%M").to_string()).unwrap_or_default();
                let text = [e.title.as_str(), if e.all_day { "" } else { &when }, e.place.as_str()].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(", ");
                crate::notify(&app, "Reminder", &text);
                activity::info(&app, "nexus", "task", "calendar", "Event", text.clone());
                let _ = app.emit("reminder", json!({"id": -e.id, "text": text, "dueAt": e.start - m * 60_000, "repeat": "none", "done": true}));
            }
            if round.is_multiple_of(30) {
                let _ = sync(&app, None, 3_600_000).await;
            }
            round = round.wrapping_add(1);
        }
    });
}

// ---- for the assistant

defs! { TOOLS:
    "list_events" tasks Private "Read the calendar" "The user's appointments and events between two dates, from all calendars in NEXUS. Use it for every question about what is planned, such as today, tomorrow or next week." [] r#"{"from":{"type":"string","description":"First day, YYYY-MM-DD. Empty for today"},"to":{"type":"string","description":"Last day, YYYY-MM-DD. Empty for the same day"}}"# "calendar events agenda appointment meeting schedule today tomorrow week plan calendrier rendez-vous demain kalender termin agenda reunion";
    "find_event" tasks Private "Find an event" "Searches the user's calendars for words in the title, place or note." ["words"] r#"{"words":{"type":"string"}}"# "calendar event when is find search birthday appointment calendrier";
    "find_free_time" tasks Private "Find free time" "Free hours of a day between the events in the calendar." [] r#"{"day":{"type":"string","description":"YYYY-MM-DD, empty for today"},"minutes":{"type":"integer","description":"Shortest useful length, normally 30"},"from":{"type":"string","description":"HH:MM, normally 08:00"},"to":{"type":"string","description":"HH:MM, normally 18:00"}}"# "free time available slot calendar busy when meet libre disponible";
    "create_event" tasks Create "Add an event" "Writes an event into the user's calendar in NEXUS." ["title", "start"] r#"{"title":{"type":"string"},"start":{"type":"string","description":"YYYY-MM-DDTHH:MM, or YYYY-MM-DD for a whole day"},"minutes":{"type":"integer","description":"Length, normally 60"},"place":{"type":"string"},"note":{"type":"string"},"repeat":{"type":"string","enum":["none","daily","weekdays","weekly","monthly","yearly"]},"remind_minutes":{"type":"integer","description":"Reminder this many minutes before, normally 15"}}"# "calendar event appointment meeting add create plan schedule book rendez-vous réunion ajouter";
    "delete_event" tasks Act "Delete an event" "Deletes an event from the user's own calendar. Repeated events are deleted completely." ["id"] r#"{"id":{"type":"integer","description":"Event id from list_events or find_event"}}"# "calendar event delete cancel remove appointment annuler";
}
fn day(s: &str) -> Result<NaiveDate> {
    if s.trim().is_empty() { Ok(Local::now().date_naive()) } else { NaiveDate::parse_from_str(s.trim().get(..10).unwrap_or(""), "%Y-%m-%d").map_err(|_| Error::invalid("Use a date like 2026-01-31.")) }
}
fn words(e: &Shown) -> String {
    let t = |ms: i64, f: &str| Local.timestamp_millis_opt(ms).earliest().map(|d| d.format(f).to_string()).unwrap_or_default();
    let long = e.end - e.start > DAY;
    let when = if e.all_day { if long { format!("{} to {}", t(e.start, "%a %Y-%m-%d"), t(e.end - 1, "%a %Y-%m-%d")) } else { format!("{}, whole day", t(e.start, "%a %Y-%m-%d")) } } else { format!("{}–{}", t(e.start, "%a %Y-%m-%d %H:%M"), t(e.end, if long { "%Y-%m-%d %H:%M" } else { "%H:%M" })) };
    let more: Vec<String> = [("at", &e.place), ("note:", &e.note)].into_iter().filter(|x| !x.1.is_empty()).map(|(k, v)| format!("{k} {}", activity::clip(v, 200))).collect();
    format!("{}: {when}: {}{}{} [{}]{}", e.id, e.title, if more.is_empty() { "" } else { ", " }, more.join(", "), e.calendar_name, if e.rule.is_empty() { "" } else { ", repeated" })
}
pub fn repeat_rule(s: &str) -> &'static str {
    match s {
        "daily" => "FREQ=DAILY",
        "weekdays" => "FREQ=WEEKLY;BYDAY=MO,TU,WE,TH,FR",
        "weekly" => "FREQ=WEEKLY",
        "monthly" => "FREQ=MONTHLY",
        "yearly" => "FREQ=YEARLY",
        _ => "",
    }
}
pub fn run(app: &AppHandle, name: &str, a: &Value) -> Option<Result<String>> {
    if !TOOLS.iter().any(|t| t.name == name) {
        return None;
    }
    let st = app.state::<AppState>();
    let r = act(&st, name, a);
    if r.is_ok() && matches!(name, "create_event" | "delete_event") {
        let _ = app.emit("changed", "calendar");
    }
    Some(r)
}
fn act(st: &AppState, name: &str, a: &Value) -> Result<String> {
    let s = |k: &str| a[k].as_str().unwrap_or("").to_string();
    Ok(match name {
        "list_events" => {
            let (from, to) = (day(&s("from"))?, day(if s("to").is_empty() { &a["from"] } else { &a["to"] }.as_str().unwrap_or(""))?);
            if to < from || (to - from).num_days() > 370 {
                return Err(Error::invalid("The last day must come after the first, within a year."));
            }
            let v = between(st, midnight(from), midnight(to + Duration::days(1)), false)?;
            if v.is_empty() { "Nothing is in the calendar for that time.".into() } else { v.iter().take(80).map(words).collect::<Vec<_>>().join("\n") }
        }
        "find_event" => {
            let v = search(st, &s("words"))?;
            if v.is_empty() { "No event contains these words.".into() } else { v.iter().take(20).map(words).collect::<Vec<_>>().join("\n") }
        }
        "find_free_time" => {
            let d = day(&s("day"))?;
            let clock = |k: &str, h: u32| -> Result<i64> {
                let t = if s(k).is_empty() { NaiveTime::from_hms_opt(h, 0, 0) } else { NaiveTime::parse_from_str(&s(k), "%H:%M").ok() }.ok_or_else(|| Error::invalid("Use a time like 08:30."))?;
                Ok(ics::at(ics::here(), d.and_time(t)))
            };
            let (from, to, least) = (clock("from", 8)?, clock("to", 18)?, a["minutes"].as_i64().unwrap_or(30).clamp(5, 1440) * 60_000);
            let f = free(&between(st, from, to, false)?, from, to, least);
            let t = |ms: i64| Local.timestamp_millis_opt(ms).earliest().map(|d| d.format("%H:%M").to_string()).unwrap_or_default();
            if f.is_empty() { format!("No free time of that length on {d}.") } else { format!("Free on {d}: {}", f.iter().map(|x| format!("{}–{}", t(x.0), t(x.1))).collect::<Vec<_>>().join(", ")) }
        }
        "create_event" => {
            let all_day = !s("start").contains(['T', ':']);
            let start = if all_day { midnight(day(&s("start"))?) } else { tools::parse_when(&s("start"))? };
            let end = if all_day { midnight(day(&s("start"))? + Duration::days(1)) } else { start + a["minutes"].as_i64().unwrap_or(60).clamp(0, 20_160) * 60_000 };
            let id = save(st, &Draft { title: s("title"), place: s("place"), note: s("note"), start, end, all_day, rule: repeat_rule(&s("repeat")).into(), alarm: a["remind_minutes"].as_i64().or(if all_day { None } else { Some(15) }), ..Default::default() })?;
            format!("Added to the calendar as event {id}: {} on {}.", s("title"), s("start").replace('T', " at "))
        }
        "delete_event" => format!("Deleted: {}", delete(st, a["id"].as_i64().unwrap_or(0), None)?),
        _ => return Err(Error::invalid("Unknown tool.")),
    })
}
fn free(busy: &[Shown], from: i64, to: i64, least: i64) -> Vec<(i64, i64)> {
    let (mut at, mut out) = (from, vec![]);
    for e in busy.iter().filter(|e| !e.all_day) {
        if e.start - at >= least {
            out.push((at, e.start.min(to)));
        }
        at = at.max(e.end);
    }
    if to - at >= least {
        out.push((at, to));
    }
    out
}
/// The events of today, for the daily briefing.
pub fn today(st: &AppState) -> Result<Vec<Shown>> {
    let d = Local::now().date_naive();
    between(st, midnight(d), midnight(d + Duration::days(1)), false)
}
/// The country Windows is set to, as a proposal for the holidays.
pub fn country() -> String {
    windows::Globalization::GeographicRegion::new().and_then(|r| r.CodeTwoLetter()).map(|c| c.to_string_lossy().to_lowercase()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn state(d: &Path) -> AppState {
        AppState::new(crate::db::Db::open(&d.join("t.db")).unwrap().0, d.into())
    }
    const FILE: &str = "BEGIN:VCALENDAR\r\nX-WR-CALNAME:School\r\nBEGIN:VEVENT\r\nUID:1\r\nDTSTART:20300107T080000Z\r\nDTEND:20300107T090000Z\r\nRRULE:FREQ=WEEKLY;COUNT=4\r\nSUMMARY:Maths\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nUID:1\r\nRECURRENCE-ID:20300114T080000Z\r\nDTSTART:20300115T100000Z\r\nDTEND:20300115T110000Z\r\nSUMMARY:Maths moved\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nUID:2\r\nDTSTART;VALUE=DATE:20300110\r\nSUMMARY:Holiday\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nUID:3\r\nSTATUS:CANCELLED\r\nDTSTART:20300107T120000Z\r\nSUMMARY:Gone\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
    const JAN: (i64, i64) = (1_893_456_000_000, 1_896_134_400_000);
    #[test]
    fn a_file_is_shown_first_and_never_doubled() {
        let d = tempfile::tempdir().unwrap();
        let st = state(d.path());
        let p = d.path().join("school.ics");
        std::fs::write(&p, FILE).unwrap();
        let f = read(&st, vec![p.clone()]).unwrap();
        assert_eq!((f[0].name.as_str(), f[0].count, f[0].repeated), ("School", 4, 1));
        assert!(list(&st).unwrap().is_empty());
        let (id, new, _) = import(&st, f[0].token, "School", None).unwrap();
        assert_eq!(new, 4);
        let titles = |st: &AppState| between(st, JAN.0, JAN.1, false).unwrap().into_iter().map(|e| e.title).collect::<Vec<_>>();
        assert_eq!(titles(&st), ["Maths", "Holiday", "Maths moved", "Maths", "Maths"]);
        // The same file again
        let f = read(&st, vec![p]).unwrap();
        let (_, new, renewed) = import(&st, f[0].token, "", Some(id)).unwrap();
        assert_eq!((new, renewed, titles(&st).len()), (0, 4, 5));
        assert!(import(&st, f[0].token, "", Some(id)).is_err());
        change(&st, id, &Change { visible: Some(false), ..Default::default() }).unwrap();
        assert!(titles(&st).is_empty() && !search(&st, "").unwrap().iter().any(|_| true));
        // Out and in again
        let (_, text) = export(&st, id).unwrap();
        assert_eq!(ics::parse(&text).entries.len(), 4);
        remove(&st, id).unwrap();
        assert!(entries(&st, None).unwrap().is_empty());
    }
    #[test]
    fn whole_days_are_shown_on_their_day_here() {
        let d = tempfile::tempdir().unwrap();
        let st = state(d.path());
        let day = NaiveDate::from_ymd_opt(2030, 1, 10).unwrap();
        let id = save(&st, &Draft { title: " Party ".into(), start: midnight(day) + 3_600_000 * 9, end: midnight(day) + 3_600_000 * 10, all_day: true, ..Default::default() }).unwrap();
        let v = between(&st, midnight(day), midnight(day + Duration::days(1)), false).unwrap();
        assert_eq!((v.len(), v[0].start, v[0].end, v[0].id), (1, midnight(day), midnight(day + Duration::days(1)), id));
        for n in [-1, 1] {
            assert!(between(&st, midnight(day + Duration::days(n)), midnight(day + Duration::days(n + 1)), false).unwrap().is_empty());
        }
    }
    #[test]
    fn one_time_of_a_series_can_be_changed_or_deleted() {
        let d = tempfile::tempdir().unwrap();
        let st = state(d.path());
        let s = JAN.0 + 10 * 3_600_000;
        let id = save(&st, &Draft { title: "Run".into(), start: s, end: s + 1_800_000, rule: "FREQ=DAILY;COUNT=5".into(), alarm: Some(10), ..Default::default() }).unwrap();
        let v = between(&st, JAN.0, JAN.1, false).unwrap();
        assert_eq!(v.len(), 5);
        delete(&st, id, Some(v[1].key)).unwrap();
        save(&st, &Draft { id, key: Some(v[2].key), title: "Swim".into(), start: v[2].start + 60_000, end: v[2].end, ..Default::default() }).unwrap();
        let t: Vec<String> = between(&st, JAN.0, JAN.1, false).unwrap().into_iter().map(|e| e.title).collect();
        assert_eq!(t, ["Run", "Swim", "Run", "Run"]);
        // The reminder comes once, ten minutes before
        assert_eq!(due(&st, s - 600_001, s - 600_000).unwrap().len(), 1);
        assert_eq!(due(&st, s - 600_000, s - 599_000).unwrap().len(), 0);
        delete(&st, id, None).unwrap();
        assert_eq!(between(&st, JAN.0, JAN.1, false).unwrap().len(), 1);
        for bad in [Draft { start: s, end: s, ..Default::default() }, Draft { title: "x".into(), start: s, end: s - 1, ..Default::default() }, Draft { title: "x".into(), start: s, end: s, rule: "FREQ=SECONDLY".into(), ..Default::default() }] {
            assert!(save(&st, &bad).is_err());
        }
    }
    #[test]
    fn free_hours_lie_between_the_events() {
        let d = tempfile::tempdir().unwrap();
        let st = state(d.path());
        let a = |t: &str, m: i64| act(&st, "create_event", &json!({"title": "x", "start": t, "minutes": m})).unwrap();
        a("2030-01-10T09:00", 60);
        a("2030-01-10T09:30", 90);
        a("2030-01-10T14:00", 30);
        assert_eq!(act(&st, "find_free_time", &json!({"day": "2030-01-10", "minutes": 60})).unwrap(), "Free on 2030-01-10: 08:00–09:00, 11:00–14:00, 14:30–18:00");
        let l = act(&st, "list_events", &json!({"from": "2030-01-10"})).unwrap();
        assert_eq!(l.lines().count(), 3, "{l}");
        assert!(act(&st, "list_events", &json!({"from": "tomorrow"})).is_err());
    }
    #[test]
    fn addresses_are_checked() {
        assert_eq!(address("webcal://p01.icloud.com/x.ics").unwrap().as_str(), "https://p01.icloud.com/x.ics");
        for bad in ["http://example.com/a.ics", "file:///C:/a.ics", "hello", "https://calendar.google.com/calendar/u/0/r"] {
            assert!(address(bad).is_err(), "{bad}");
        }
        assert!(address("http://192.168.1.5/cal.ics").is_ok());
        assert!(holidays("rw", "en").unwrap().as_str().contains("/en.rw.official%23holiday"));
        assert!(holidays("de", "../x").unwrap().as_str().contains("/en.german%23holiday") && holidays("zz", "en").is_err());
        assert!(COUNTRIES.split(' ').count() > 210 && NAMED.iter().all(|n| COUNTRIES.split(' ').any(|c| c == n.0)));
        let _ = country();
    }
    #[test]
    #[ignore = "reads from the internet"]
    fn real_holidays_arrive() {
        let d = tempfile::tempdir().unwrap();
        let st = state(d.path());
        tauri::async_runtime::block_on(async {
            for (c, n) in [("rw", 5), ("us", 5), ("fr", 5)] {
                let id = add_holidays(&st, c, "").await.unwrap();
                let t = now();
                assert!(between(&st, t, t + 365 * DAY, false).unwrap().iter().filter(|e| e.calendar == id).count() >= n, "{c}");
                assert!(add_holidays(&st, c, "").await.is_err());
                remove(&st, id).unwrap();
            }
        });
    }
}
