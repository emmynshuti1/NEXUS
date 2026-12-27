//! Reading and writing iCalendar files (RFC 5545), the format in which Google, Outlook, Apple and most other calendars
//! give away their events. Written for files from the real world: folded lines, missing ends, the time zone names of
//! Windows, time zones a program has made up, and text in old encodings.
use chrono::{DateTime, Datelike, NaiveDate, NaiveDateTime, Offset, TimeZone, Utc};
use chrono_tz::Tz;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub const MAX_BYTES: usize = 20 * 1024 * 1024;
const MAX_EVENTS: usize = 30_000;

/// One entry as it stands in the file. The time of a whole day is the date at midnight UTC, because such a day belongs
/// to the calendar on the wall and not to a time zone.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Entry {
    pub uid: String,
    pub title: String,
    pub place: String,
    pub note: String,
    pub url: String,
    pub start: i64,
    pub end: i64,
    pub all_day: bool,
    /// IANA name of the zone in which a repeated event keeps its clock time.
    pub zone: String,
    /// The text after `RRULE:`, or empty.
    pub rule: String,
    /// Starts that are left out of the repetition.
    pub skip: Vec<i64>,
    /// Further starts.
    pub also: Vec<i64>,
    /// This entry replaces the repetition that would begin at this time.
    pub instead: Option<i64>,
    pub cancelled: bool,
    /// Minutes before the start.
    pub alarm: Option<i64>,
}
#[derive(Debug, Default)]
pub struct Parsed {
    pub name: String,
    pub entries: Vec<Entry>,
}

const WINDOWS: &[(&str, &str)] = &[
    ("Afghanistan Standard Time", "Asia/Kabul"), ("Alaskan Standard Time", "America/Anchorage"), ("Alberta Standard Time", "America/Edmonton"), ("Aleutian Standard Time", "America/Adak"), ("Altai Standard Time", "Asia/Barnaul"),
    ("Arab Standard Time", "Asia/Riyadh"), ("Arabian Standard Time", "Asia/Dubai"), ("Arabic Standard Time", "Asia/Baghdad"), ("Argentina Standard Time", "America/Buenos_Aires"), ("Astrakhan Standard Time", "Europe/Astrakhan"),
    ("Atlantic Standard Time", "America/Halifax"), ("AUS Central Standard Time", "Australia/Darwin"), ("Aus Central W. Standard Time", "Australia/Eucla"), ("AUS Eastern Standard Time", "Australia/Sydney"), ("Azerbaijan Standard Time", "Asia/Baku"),
    ("Azores Standard Time", "Atlantic/Azores"), ("Bahia Standard Time", "America/Bahia"), ("Bangladesh Standard Time", "Asia/Dhaka"), ("Belarus Standard Time", "Europe/Minsk"), ("Bougainville Standard Time", "Pacific/Bougainville"),
    ("British Columbia Standard Time", "America/Vancouver"), ("Canada Central Standard Time", "America/Regina"), ("Cape Verde Standard Time", "Atlantic/Cape_Verde"), ("Caucasus Standard Time", "Asia/Yerevan"), ("Cen. Australia Standard Time", "Australia/Adelaide"),
    ("Central America Standard Time", "America/Guatemala"), ("Central Asia Standard Time", "Asia/Bishkek"), ("Central Brazilian Standard Time", "America/Cuiaba"), ("Central Europe Standard Time", "Europe/Budapest"), ("Central European Standard Time", "Europe/Warsaw"),
    ("Central Pacific Standard Time", "Pacific/Guadalcanal"), ("Central Standard Time", "America/Chicago"), ("Central Standard Time (Mexico)", "America/Mexico_City"), ("Chatham Islands Standard Time", "Pacific/Chatham"), ("China Standard Time", "Asia/Shanghai"),
    ("Cuba Standard Time", "America/Havana"), ("Dateline Standard Time", "Etc/GMT+12"), ("E. Africa Standard Time", "Africa/Nairobi"), ("E. Australia Standard Time", "Australia/Brisbane"), ("E. Europe Standard Time", "Europe/Chisinau"),
    ("E. South America Standard Time", "America/Sao_Paulo"), ("Easter Island Standard Time", "Pacific/Easter"), ("Eastern Standard Time", "America/New_York"), ("Eastern Standard Time (Mexico)", "America/Cancun"), ("Egypt Standard Time", "Africa/Cairo"),
    ("Ekaterinburg Standard Time", "Asia/Yekaterinburg"), ("Fiji Standard Time", "Pacific/Fiji"), ("FLE Standard Time", "Europe/Kiev"), ("Georgian Standard Time", "Asia/Tbilisi"), ("GMT Standard Time", "Europe/London"),
    ("Greenland Standard Time", "America/Godthab"), ("Greenwich Standard Time", "Atlantic/Reykjavik"), ("GTB Standard Time", "Europe/Bucharest"), ("Haiti Standard Time", "America/Port-au-Prince"), ("Hawaiian Standard Time", "Pacific/Honolulu"),
    ("India Standard Time", "Asia/Calcutta"), ("Iran Standard Time", "Asia/Tehran"), ("Israel Standard Time", "Asia/Jerusalem"), ("Jordan Standard Time", "Asia/Amman"), ("Kaliningrad Standard Time", "Europe/Kaliningrad"),
    ("Korea Standard Time", "Asia/Seoul"), ("Libya Standard Time", "Africa/Tripoli"), ("Line Islands Standard Time", "Pacific/Kiritimati"), ("Lord Howe Standard Time", "Australia/Lord_Howe"), ("Magadan Standard Time", "Asia/Magadan"),
    ("Magallanes Standard Time", "America/Punta_Arenas"), ("Manitoba Standard Time", "America/Winnipeg"), ("Marquesas Standard Time", "Pacific/Marquesas"), ("Mauritius Standard Time", "Indian/Mauritius"), ("Middle East Standard Time", "Asia/Beirut"),
    ("Montevideo Standard Time", "America/Montevideo"), ("Morocco Standard Time", "Africa/Casablanca"), ("Mountain Standard Time", "America/Denver"), ("Mountain Standard Time (Mexico)", "America/Mazatlan"), ("Myanmar Standard Time", "Asia/Rangoon"),
    ("N. Central Asia Standard Time", "Asia/Novosibirsk"), ("Namibia Standard Time", "Africa/Windhoek"), ("Nepal Standard Time", "Asia/Katmandu"), ("New Zealand Standard Time", "Pacific/Auckland"), ("Newfoundland Standard Time", "America/St_Johns"),
    ("Norfolk Standard Time", "Pacific/Norfolk"), ("North Asia East Standard Time", "Asia/Irkutsk"), ("North Asia Standard Time", "Asia/Krasnoyarsk"), ("North Korea Standard Time", "Asia/Pyongyang"), ("Omsk Standard Time", "Asia/Omsk"),
    ("Pacific SA Standard Time", "America/Santiago"), ("Pacific Standard Time", "America/Los_Angeles"), ("Pacific Standard Time (Mexico)", "America/Tijuana"), ("Pakistan Standard Time", "Asia/Karachi"), ("Paraguay Standard Time", "America/Asuncion"),
    ("Qyzylorda Standard Time", "Asia/Qyzylorda"), ("Romance Standard Time", "Europe/Paris"), ("Russia Time Zone 3", "Europe/Samara"), ("Russia Time Zone 10", "Asia/Srednekolymsk"), ("Russia Time Zone 11", "Asia/Kamchatka"),
    ("Russian Standard Time", "Europe/Moscow"), ("SA Eastern Standard Time", "America/Cayenne"), ("SA Pacific Standard Time", "America/Bogota"), ("SA Western Standard Time", "America/La_Paz"), ("Saint Pierre Standard Time", "America/Miquelon"),
    ("Sakhalin Standard Time", "Asia/Sakhalin"), ("Samoa Standard Time", "Pacific/Apia"), ("Sao Tome Standard Time", "Africa/Sao_Tome"), ("Saratov Standard Time", "Europe/Saratov"), ("SE Asia Standard Time", "Asia/Bangkok"),
    ("Singapore Standard Time", "Asia/Singapore"), ("South Africa Standard Time", "Africa/Johannesburg"), ("South Sudan Standard Time", "Africa/Juba"), ("Sri Lanka Standard Time", "Asia/Colombo"), ("Sudan Standard Time", "Africa/Khartoum"),
    ("Syria Standard Time", "Asia/Damascus"), ("Taipei Standard Time", "Asia/Taipei"), ("Tasmania Standard Time", "Australia/Hobart"), ("Tocantins Standard Time", "America/Araguaina"), ("Tokyo Standard Time", "Asia/Tokyo"),
    ("Tomsk Standard Time", "Asia/Tomsk"), ("Tonga Standard Time", "Pacific/Tongatapu"), ("Transbaikal Standard Time", "Asia/Chita"), ("Turkey Standard Time", "Europe/Istanbul"), ("Turks And Caicos Standard Time", "America/Grand_Turk"),
    ("Ulaanbaatar Standard Time", "Asia/Ulaanbaatar"), ("US Eastern Standard Time", "America/Indianapolis"), ("US Mountain Standard Time", "America/Phoenix"), ("UTC", "Etc/UTC"), ("UTC-02", "Etc/GMT+2"),
    ("UTC-08", "Etc/GMT+8"), ("UTC-09", "Etc/GMT+9"), ("UTC-11", "Etc/GMT+11"), ("UTC+12", "Etc/GMT-12"), ("UTC+13", "Etc/GMT-13"),
    ("Venezuela Standard Time", "America/Caracas"), ("Vladivostok Standard Time", "Asia/Vladivostok"), ("Volgograd Standard Time", "Europe/Volgograd"), ("W. Australia Standard Time", "Australia/Perth"), ("W. Central Africa Standard Time", "Africa/Lagos"),
    ("W. Europe Standard Time", "Europe/Berlin"), ("W. Mongolia Standard Time", "Asia/Hovd"), ("West Asia Standard Time", "Asia/Tashkent"), ("West Bank Standard Time", "Asia/Hebron"), ("West Pacific Standard Time", "Pacific/Port_Moresby"),
    ("Yakutsk Standard Time", "Asia/Yakutsk"), ("Yukon Standard Time", "America/Whitehorse"),
];

pub fn decode(b: &[u8]) -> String {
    let b = b.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(b);
    match std::str::from_utf8(b) {
        Ok(s) => s.to_string(),
        Err(_) if b.starts_with(&[0xFF, 0xFE]) => encoding_rs::UTF_16LE.decode(b).0.into_owned(),
        Err(_) => encoding_rs::WINDOWS_1252.decode(b).0.into_owned(),
    }
}

/// Long lines are broken in the file and continue after a space or a tab.
fn unfold(s: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for l in s.split('\n').map(|l| l.trim_end_matches('\r')) {
        match (l.chars().next(), out.last_mut()) {
            (Some(' ' | '\t'), Some(p)) => p.push_str(&l[1..]),
            (None, _) => {}
            _ => out.push(l.to_string()),
        }
    }
    out
}
struct Line {
    name: String,
    params: Vec<(String, String)>,
    value: String,
}
impl Line {
    fn param(&self, k: &str) -> Option<&str> {
        self.params.iter().find(|p| p.0 == k).map(|p| p.1.as_str())
    }
}
/// `NAME;PARAM="a:b";X=y:value`. Colons and semicolons between quotation marks belong to the parameter.
fn split(l: &str) -> Option<Line> {
    let (mut quoted, mut cuts, mut colon) = (false, vec![], None);
    for (i, c) in l.char_indices() {
        match c {
            '"' => quoted = !quoted,
            ';' if !quoted => cuts.push(i),
            ':' if !quoted => {
                colon = Some(i);
                break;
            }
            _ => {}
        }
    }
    let colon = colon?;
    let head = &l[..colon];
    cuts.push(colon);
    let name = head[..cuts[0]].trim().to_ascii_uppercase();
    let params = cuts.windows(2).filter_map(|w| l[w[0] + 1..w[1]].split_once('=')).map(|(k, v)| (k.trim().to_ascii_uppercase(), v.trim().trim_matches('"').to_string())).collect();
    // Old programs write a group before the name: `item1.URL`.
    Some(Line { name: name.rsplit('.').next().unwrap_or("").to_string(), params, value: l[colon + 1..].to_string() })
}
fn text(v: &str) -> String {
    let mut out = String::with_capacity(v.len());
    let mut c = v.chars();
    while let Some(x) = c.next() {
        if x != '\\' {
            out.push(x);
            continue;
        }
        match c.next() {
            Some('n' | 'N') => out.push('\n'),
            Some(y) => out.push(y),
            None => {}
        }
    }
    out.trim().to_string()
}
/// Some programs put HTML into the description.
fn plain(v: &str) -> String {
    let t = text(v);
    let low = t.to_ascii_lowercase();
    if ["<br", "<p>", "<div", "<a href", "<html", "</"].iter().any(|m| low.contains(m)) { crate::web::readable(&t) } else { t }
}

/// Winter and summer offsets of a zone a file describes itself, in seconds.
#[derive(Default, Clone, Copy)]
struct Own {
    standard: Option<i32>,
    summer: Option<i32>,
}
fn offset(v: &str) -> Option<i32> {
    let (sign, d) = match v.trim().split_at_checked(1)? {
        ("-", d) => (-1, d),
        ("+", d) => (1, d),
        _ => (1, v.trim()),
    };
    let n = |a: usize| d.get(a..a + 2).and_then(|x| x.parse::<i32>().ok());
    Some(sign * (n(0)? * 3600 + n(2)? * 60))
}
/// Places tried when a program has invented a name for its zone. The first with the same offsets is taken.
const LIKELY: &[&str] = &[
    "Europe/Paris", "Europe/London", "Europe/Athens", "America/New_York", "America/Chicago", "America/Denver", "America/Los_Angeles", "Africa/Kigali", "Africa/Lagos", "Africa/Nairobi", "Asia/Dubai", "Asia/Kolkata",
    "Asia/Karachi", "Asia/Dhaka", "Asia/Bangkok", "Asia/Shanghai", "Asia/Tokyo", "Australia/Sydney", "Australia/Adelaide", "Pacific/Auckland", "America/Sao_Paulo", "America/Santiago", "America/Halifax", "America/St_Johns", "America/Anchorage",
    "America/Phoenix", "America/Bogota", "America/Caracas", "Pacific/Honolulu", "Atlantic/Azores", "Asia/Kathmandu", "Asia/Yangon", "Asia/Tehran", "Asia/Kabul", "Asia/Jerusalem", "Asia/Beirut", "Africa/Cairo", "Europe/Moscow", "Asia/Tashkent", "Australia/Brisbane", "UTC",
];
fn zone(id: &str, own: &HashMap<String, Own>) -> Option<Tz> {
    let id = id.trim().trim_matches('"');
    if let Ok(z) = id.parse::<Tz>() {
        return Some(z);
    }
    if let Some(z) = WINDOWS.iter().find(|w| w.0.eq_ignore_ascii_case(id)) {
        return z.1.parse().ok();
    }
    // `/mozilla.org/20050126_1/Europe/Berlin`
    let parts: Vec<&str> = id.split('/').collect();
    for n in [3, 2] {
        if let Some(z) = parts.len().checked_sub(n).and_then(|i| parts[i..].join("/").parse::<Tz>().ok()) {
            return Some(z);
        }
    }
    let o = own.get(id)?;
    let standard = o.standard.or(o.summer)?;
    let summer = o.summer.unwrap_or(standard);
    let year = Utc::now().year();
    LIKELY.iter().filter_map(|n| n.parse::<Tz>().ok()).find(|z| {
        let at = |m: u32| z.with_ymd_and_hms(year, m, 15, 12, 0, 0).earliest().map(|d| d.offset().fix().local_minus_utc());
        let (a, b) = (at(1), at(7));
        (a == Some(standard) && b == Some(summer)) || (a == Some(summer) && b == Some(standard))
    })
}
/// The zone of this computer, by its IANA name.
pub fn here() -> Tz {
    iana_time_zone::get_timezone().ok().and_then(|z| z.parse().ok()).unwrap_or(Tz::UTC)
}
/// Clock time in a zone as milliseconds. A time that a change to summer time leaves out moves to the next one that exists.
pub fn at(z: Tz, n: NaiveDateTime) -> i64 {
    (0..4).find_map(|h| z.from_local_datetime(&(n + chrono::Duration::hours(h))).earliest()).map_or_else(|| n.and_utc().timestamp_millis(), |d| d.timestamp_millis())
}
fn date(v: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(v.get(..8)?, "%Y%m%d").ok().or_else(|| NaiveDate::parse_from_str(v.get(..10)?, "%Y-%m-%d").ok())
}
/// Milliseconds, whether it is a whole day, and the zone.
fn moment(l: &Line, v: &str, home: Tz, own: &HashMap<String, Own>) -> Option<(i64, bool, Tz)> {
    let v = v.trim();
    if l.param("VALUE") == Some("DATE") || (v.len() == 8 && !v.contains('T')) {
        return Some((date(v)?.and_hms_opt(0, 0, 0)?.and_utc().timestamp_millis(), true, home));
    }
    let clean = v.replace(['-', ':'], "");
    let (d, t) = clean.split_once('T')?;
    let secs = t.trim_end_matches('Z');
    let n = |a: usize| secs.get(a..a + 2).map_or(Some(0), |x| x.parse::<u32>().ok());
    // A leap second or 24:00 is no time chrono knows.
    let n = date(d)?.and_hms_opt(n(0)?.min(23), n(2)?.min(59), n(4)?.min(59))?;
    if t.ends_with('Z') {
        return Some((n.and_utc().timestamp_millis(), false, Tz::UTC));
    }
    let z = l.param("TZID").and_then(|id| zone(id, own)).unwrap_or(home);
    Some((at(z, n), false, z))
}
/// `P1DT2H30M`, `-PT15M`, `P2W` in seconds.
fn span(v: &str) -> Option<i64> {
    let v = v.trim();
    let (sign, v) = v.strip_prefix('-').map_or((1, v.trim_start_matches('+')), |r| (-1, r));
    let (mut n, mut sum) = (String::new(), 0i64);
    for c in v.strip_prefix('P')?.chars() {
        match c {
            '0'..='9' => n.push(c),
            'T' => {}
            _ => {
                let k = match c { 'W' => 604_800, 'D' => 86_400, 'H' => 3600, 'M' => 60, 'S' => 1, _ => return None };
                sum = sum.checked_add(n.parse::<i64>().ok()?.checked_mul(k)?)?;
                n.clear();
            }
        }
    }
    Some(sign * sum)
}

pub fn parse(s: &str) -> Parsed {
    let lines: Vec<Line> = unfold(s).iter().filter_map(|l| split(l)).collect();
    let mut out = Parsed::default();
    // Zones first, because a file may describe them after their use.
    let mut own: HashMap<String, Own> = HashMap::new();
    let (mut id, mut o, mut summer) = (String::new(), Own::default(), false);
    let mut home = here();
    for l in &lines {
        match (l.name.as_str(), l.value.trim().to_ascii_uppercase().as_str()) {
            ("BEGIN", "VTIMEZONE") => (id, o) = (String::new(), Own::default()),
            ("BEGIN", "DAYLIGHT") => summer = true,
            ("BEGIN", "STANDARD") => summer = false,
            ("TZID", _) => id = l.value.trim().into(),
            ("TZOFFSETTO", _) => if summer { o.summer = offset(&l.value) } else { o.standard = offset(&l.value) },
            ("END", "VTIMEZONE") => {
                own.insert(std::mem::take(&mut id), o);
            }
            // Times without a zone mean the zone of the calendar, if it names one. Google names UTC for its holidays, which have no times.
            ("X-WR-TIMEZONE", _) => home = zone(&l.value, &own).filter(|z| *z != Tz::UTC).unwrap_or(home),
            ("X-WR-CALNAME", _) => out.name = text(&l.value),
            _ => {}
        }
    }
    let mut inside: Vec<String> = vec![];
    let mut cur: Option<(Entry, Option<i64>)> = None;
    for l in &lines {
        let v = l.value.trim();
        if l.name == "BEGIN" {
            inside.push(v.to_ascii_uppercase());
            if v.eq_ignore_ascii_case("VEVENT") {
                cur = Some(Default::default());
            }
            continue;
        }
        if l.name == "END" {
            if v.eq_ignore_ascii_case("VEVENT") {
                if let Some((mut e, length)) = cur.take().filter(|c| c.0.start != i64::MIN && !(c.0.start == 0 && c.0.zone.is_empty())) {
                    let day = 86_400_000;
                    if let Some(s) = length {
                        e.end = e.start + s.max(0) * 1000;
                    } else if e.end == 0 {
                        e.end = e.start + if e.all_day { day } else { 0 };
                    }
                    // A day ends with the day after it. Some files give the same day twice.
                    e.end = e.end.max(if e.all_day { e.start + day } else { e.start });
                    if e.uid.is_empty() {
                        e.uid = format!("{}-{}@nexus", e.start, crate::plugins::hash(&e.title));
                    }
                    out.entries.push(e);
                }
                if out.entries.len() >= MAX_EVENTS {
                    break;
                }
            }
            inside.pop();
            continue;
        }
        let Some((e, length)) = &mut cur else { continue };
        if inside.last().is_some_and(|x| x == "VALARM") {
            // The earliest reminder of an event counts. Times counted from the end are rare and left out.
            if l.name == "TRIGGER" && l.param("RELATED") != Some("END") {
                if let Some(s) = span(v).filter(|s| *s <= 0) {
                    e.alarm = Some(e.alarm.unwrap_or(0).max(-s / 60));
                }
            }
            continue;
        }
        if inside.last().is_none_or(|x| x != "VEVENT") {
            continue;
        }
        match l.name.as_str() {
            "UID" => e.uid = v.chars().take(400).collect(),
            "SUMMARY" => e.title = text(v).replace('\n', " ").chars().take(500).collect(),
            "LOCATION" => e.place = text(v).replace('\n', ", ").chars().take(1000).collect(),
            "DESCRIPTION" => e.note = plain(v).chars().take(20_000).collect(),
            "URL" => e.url = text(v).chars().take(2000).collect(),
            "DTSTART" => match moment(l, v, home, &own) {
                Some((t, d, z)) => {
                    (e.start, e.all_day) = (t, d);
                    e.zone = z.name().into();
                }
                None => e.start = i64::MIN,
            },
            "DTEND" => e.end = moment(l, v, home, &own).map_or(0, |m| m.0),
            "DURATION" => *length = span(v),
            "RRULE" => e.rule = v.to_ascii_uppercase().chars().take(500).collect(),
            "EXDATE" => e.skip.extend(v.split(',').filter_map(|d| moment(l, d, home, &own)).map(|m| m.0)),
            "RDATE" => e.also.extend(v.split(',').filter_map(|d| moment(l, d.split('/').next()?, home, &own)).map(|m| m.0)),
            "RECURRENCE-ID" => e.instead = moment(l, v, home, &own).map(|m| m.0),
            "STATUS" => e.cancelled = v.eq_ignore_ascii_case("CANCELLED"),
            _ => {}
        }
    }
    out
}

/// All starts of an entry that touch the time from `a` to `b`.
pub fn starts(e: &Entry, a: i64, b: i64) -> Vec<i64> {
    // Dates outside the years 1800 to 2500 cannot be counted, and nobody plans there.
    let (a, b) = (a.max(-5_364_662_400_000), b.min(16_725_225_600_000));
    let length = (e.end - e.start).max(0);
    let touches = |s: i64| s < b && (s + length > a || (length == 0 && s >= a));
    if e.rule.is_empty() && e.also.is_empty() {
        return if touches(e.start) { vec![e.start] } else { vec![] };
    }
    let mut v: Vec<i64> = e.also.iter().copied().chain([e.start]).collect();
    if !e.rule.is_empty() && e.start < b {
        v.extend(repeat(e, a - length, b));
    }
    v.retain(|s| touches(*s) && !e.skip.contains(s));
    v.sort_unstable();
    v.dedup();
    v
}
fn repeat(e: &Entry, a: i64, b: i64) -> Vec<i64> {
    // Whole days are counted in UTC, where every day has 24 hours.
    let z: Tz = if e.all_day { Tz::UTC } else { e.zone.parse().unwrap_or(Tz::UTC) };
    let zone = rrule::Tz::Tz(z);
    let time = |ms: i64| DateTime::<Utc>::from_timestamp_millis(ms).map(|d| d.with_timezone(&zone));
    let (Some(start), Some(from), Some(to)) = (time(e.start), time(a.max(e.start)), time(b)) else { return vec![] };
    // Events that repeat within minutes are nonsense in a calendar and would take forever to count.
    if ["SECONDLY", "MINUTELY"].iter().any(|f| e.rule.contains(f)) {
        return vec![];
    }
    let Ok(r) = rule(&e.rule, z).parse::<rrule::RRule<rrule::Unvalidated>>() else { return vec![] };
    let Ok(set) = r.build(start) else { return vec![] };
    set.after(from).before(to).all(1000).dates.into_iter().map(|d| d.timestamp_millis()).collect()
}
/// The last day of a repetition must be in the same form as the start. Many programs do not care, the library does.
fn rule(r: &str, z: Tz) -> String {
    r.split(';')
        .filter(|p| !p.is_empty())
        .map(|p| {
            let Some(u) = p.strip_prefix("UNTIL=") else { return p.to_string() };
            if u.ends_with('Z') {
                return p.to_string();
            }
            let Some(d) = date(u) else { return p.to_string() };
            let t = u.split_once('T').and_then(|x| Some((x.1.get(..2)?.parse().ok()?, x.1.get(2..4)?.parse().ok()?))).unwrap_or((23, 59));
            let ms = d.and_hms_opt(t.0, t.1, 59).map_or(0, |n| at(z, n));
            DateTime::<Utc>::from_timestamp_millis(ms).map_or_else(|| p.to_string(), |d| format!("UNTIL={}", d.format("%Y%m%dT%H%M%SZ")))
        })
        .collect::<Vec<_>>()
        .join(";")
}
/// Whether a rule can be understood, for events the user or a model writes.
pub fn valid_rule(r: &str) -> bool {
    r.is_empty() || (r.len() <= 200 && !["SECONDLY", "MINUTELY", "HOURLY"].iter().any(|f| r.contains(f)) && rule(r, Tz::UTC).parse::<rrule::RRule<rrule::Unvalidated>>().is_ok_and(|x| x.build(Utc::now().with_timezone(&rrule::Tz::UTC)).is_ok()))
}

fn escape(s: &str) -> String {
    s.replace('\\', "\\\\").replace(';', "\\;").replace(',', "\\,").replace("\r\n", "\\n").replace(['\n', '\r'], "\\n")
}
fn push(out: &mut String, l: &str) {
    // At most 75 bytes in a line, never cut inside a letter.
    let mut n = 0;
    for c in l.chars() {
        if n + c.len_utf8() > 73 {
            out.push_str("\r\n ");
            n = 1;
        }
        out.push(c);
        n += c.len_utf8();
    }
    out.push_str("\r\n");
}
pub fn write(name: &str, entries: &[Entry]) -> String {
    let mut o = String::from("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//NEXUS//Calendar//EN\r\nCALSCALE:GREGORIAN\r\n");
    push(&mut o, &format!("X-WR-CALNAME:{}", escape(name)));
    let utc = |ms: i64| DateTime::<Utc>::from_timestamp_millis(ms).unwrap_or_default();
    let stamp = Utc::now().format("%Y%m%dT%H%M%SZ").to_string();
    for e in entries {
        // Repeated events need their zone, so that they keep their clock time through summer and winter.
        let z: Option<Tz> = if e.rule.is_empty() || e.all_day { None } else { e.zone.parse().ok().filter(|z| *z != Tz::UTC) };
        let when = |k: &str, ms: i64| match (e.all_day, z) {
            (true, _) => format!("{k};VALUE=DATE:{}", utc(ms).format("%Y%m%d")),
            (_, Some(z)) => format!("{k};TZID={}:{}", z.name(), utc(ms).with_timezone(&z).format("%Y%m%dT%H%M%S")),
            _ => format!("{k}:{}", utc(ms).format("%Y%m%dT%H%M%SZ")),
        };
        o.push_str("BEGIN:VEVENT\r\n");
        push(&mut o, &format!("UID:{}", e.uid.replace(['\r', '\n'], "")));
        push(&mut o, &format!("DTSTAMP:{stamp}"));
        push(&mut o, &when("DTSTART", e.start));
        push(&mut o, &when("DTEND", e.end));
        push(&mut o, &format!("SUMMARY:{}", escape(&e.title)));
        for (k, v) in [("LOCATION", &e.place), ("DESCRIPTION", &e.note)] {
            if !v.is_empty() {
                push(&mut o, &format!("{k}:{}", escape(v)));
            }
        }
        if !e.url.is_empty() {
            push(&mut o, &format!("URL:{}", e.url.replace(['\r', '\n'], "")));
        }
        if !e.rule.is_empty() {
            push(&mut o, &format!("RRULE:{}", e.rule));
        }
        for s in &e.skip {
            push(&mut o, &when("EXDATE", *s));
        }
        for s in &e.also {
            push(&mut o, &when("RDATE", *s));
        }
        if let Some(i) = e.instead {
            push(&mut o, &when("RECURRENCE-ID", i));
        }
        if let Some(m) = e.alarm {
            o.push_str("BEGIN:VALARM\r\nACTION:DISPLAY\r\n");
            push(&mut o, &format!("DESCRIPTION:{}", escape(&e.title)));
            push(&mut o, &format!("TRIGGER:-PT{m}M"));
            o.push_str("END:VALARM\r\n");
        }
        o.push_str("END:VEVENT\r\n");
    }
    o + "END:VCALENDAR\r\n"
}

#[cfg(test)]
mod tests {
    use super::*;
    fn ms(s: &str) -> i64 {
        DateTime::parse_from_rfc3339(s).unwrap().timestamp_millis()
    }
    fn cal(body: &str) -> Parsed {
        parse(&format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\n{body}END:VCALENDAR\r\n").replace("\r\n", "\n").replace('\n', "\r\n"))
    }
    #[test]
    fn reads_what_google_writes() {
        let p = cal("X-WR-CALNAME:Work\\, private\nBEGIN:VEVENT\nDTSTART;TZID=Africa/Kigali:20260105T090000\nDTEND;TZID=Africa/Kigali:20260105T103000\nRRULE:FREQ=WEEKLY;UNTIL=20260131T215959Z;BYDAY=MO\nEXDATE;TZID=Africa/Kigali:20260112T090000\nUID:a@google.com\nSUMMARY:Inama y'itsinda: \\\"plan\\\"\nLOCATION:Room 4\\, Kigali\nDESCRIPTION:<p>Bring <b>numbers</b></p><br>Thanks &amp; see you\nBEGIN:VALARM\nACTION:DISPLAY\nDESCRIPTION:x\nTRIGGER:-P0DT0H30M0S\nEND:VALARM\nEND:VEVENT\nBEGIN:VEVENT\nDTSTART;TZID=Africa/Kigali:20260120T140000\nDTEND;TZID=Africa/Kigali:20260120T150000\nUID:a@google.com\nRECURRENCE-ID;TZID=Africa/Kigali:20260119T090000\nSUMMARY:Moved\nEND:VEVENT\n");
        assert_eq!((p.name.as_str(), p.entries.len()), ("Work, private", 2));
        let e = &p.entries[0];
        assert_eq!((e.title.as_str(), e.place.as_str(), e.alarm, e.start), ("Inama y'itsinda: \"plan\"", "Room 4, Kigali", Some(30), ms("2026-01-05T07:00:00Z")));
        assert!(e.note.contains("Bring numbers") && e.note.contains("Thanks & see you") && !e.note.contains('<'), "{}", e.note);
        assert_eq!(starts(e, ms("2026-01-01T00:00:00Z"), ms("2026-03-01T00:00:00Z")), [ms("2026-01-05T07:00:00Z"), ms("2026-01-19T07:00:00Z"), ms("2026-01-26T07:00:00Z")]);
        assert_eq!(p.entries[1].instead, Some(ms("2026-01-19T07:00:00Z")));
    }
    #[test]
    fn repeated_events_keep_their_clock_time_through_summer() {
        let p = cal("BEGIN:VEVENT\nDTSTART;TZID=W. Europe Standard Time:20260323T090000\nDURATION:PT1H\nRRULE:FREQ=WEEKLY;COUNT=3\nUID:b\nSUMMARY:x\nEND:VEVENT\n");
        // Windows calls Berlin so. The clocks change on 29 March 2026.
        assert_eq!(starts(&p.entries[0], 0, i64::MAX / 4), [ms("2026-03-23T08:00:00Z"), ms("2026-03-30T07:00:00Z"), ms("2026-04-06T07:00:00Z")]);
        assert_eq!(p.entries[0].end - p.entries[0].start, 3_600_000);
    }
    #[test]
    fn invented_zones_are_understood_by_their_offsets() {
        let p = cal("BEGIN:VEVENT\nDTSTART;TZID=\"Customized Time Zone: 1\":20260710T120000\nUID:c\nSUMMARY:x\nEND:VEVENT\nBEGIN:VTIMEZONE\nTZID:Customized Time Zone: 1\nBEGIN:STANDARD\nTZOFFSETFROM:-0400\nTZOFFSETTO:-0500\nEND:STANDARD\nBEGIN:DAYLIGHT\nTZOFFSETFROM:-0500\nTZOFFSETTO:-0400\nEND:DAYLIGHT\nEND:VTIMEZONE\n");
        assert_eq!((p.entries[0].start, p.entries[0].zone.as_str()), (ms("2026-07-10T16:00:00Z"), "America/New_York"));
        let p = cal("BEGIN:VEVENT\nDTSTART;TZID=/mozilla.org/20050126_1/Asia/Tokyo:20260710T120000\nUID:c\nSUMMARY:x\nEND:VEVENT\n");
        assert_eq!(p.entries[0].start, ms("2026-07-10T03:00:00Z"));
    }
    #[test]
    fn whole_days_stay_on_their_day() {
        let p = cal("BEGIN:VEVENT\nDTSTART;VALUE=DATE:20260704\nDTEND;VALUE=DATE:20260706\nRRULE:FREQ=YEARLY\nSUMMARY:Umunsi wo\n  kwibohora\nUID:d\nEND:VEVENT\nBEGIN:VEVENT\nDTSTART:20260704\nSUMMARY:one day\nUID:e\nEND:VEVENT\n");
        let e = &p.entries[0];
        assert!(e.all_day && e.title == "Umunsi wo kwibohora");
        assert_eq!((e.end - e.start) / 86_400_000, 2);
        assert_eq!(starts(e, ms("2028-07-05T00:00:00Z"), ms("2028-07-05T12:00:00Z")), [ms("2028-07-04T00:00:00Z")]);
        assert_eq!(p.entries[1].end - p.entries[1].start, 86_400_000);
    }
    #[test]
    fn broken_files_do_no_harm() {
        for s in ["", "hello", "BEGIN:VEVENT\nEND:VEVENT", "BEGIN:VCALENDAR\nBEGIN:VEVENT\nDTSTART:99999999T999999\nSUMMARY:x\nEND:VEVENT", "BEGIN:VEVENT\nDTSTART:2026é", "BEGIN:VEVENT\nDTSTART;TZID=:20260101T000000\nRRULE:FREQ=SOMETIMES\nEND:VEVENT", "END:VEVENT\nEND:X\nBEGIN", "BEGIN:VEVENT\nDTSTART:20260101T10\nDURATION:P99999999999999W\nEND:VEVENT"] {
            for e in parse(s).entries {
                let _ = starts(&e, 0, i64::MAX / 4);
            }
        }
        // Endless and dense rules come to an end.
        let e = Entry { start: 0, end: 60_000, zone: "UTC".into(), rule: "FREQ=SECONDLY".into(), ..Default::default() };
        assert_eq!(starts(&e, 0, i64::MAX / 4).len(), 1);
        let e = Entry { rule: "FREQ=DAILY".into(), ..e };
        assert!(starts(&e, ms("2026-01-01T00:00:00Z"), ms("2026-02-01T00:00:00Z")).len() == 31);
    }
    #[test]
    fn what_is_written_can_be_read_again() {
        let e = Entry { uid: "u1".into(), title: "Té, café; \\ 日本語 ".repeat(8).trim().into(), place: "A, B".into(), note: "one\ntwo".into(), start: ms("2026-03-28T08:00:00Z"), end: ms("2026-03-28T09:00:00Z"), zone: "Europe/Paris".into(), rule: "FREQ=DAILY;COUNT=5".into(), skip: vec![ms("2026-03-29T07:00:00Z")], alarm: Some(15), ..Default::default() };
        let d = Entry { uid: "u2".into(), title: "Day".into(), start: ms("2026-05-01T00:00:00Z"), end: ms("2026-05-02T00:00:00Z"), all_day: true, zone: here().name().into(), ..Default::default() };
        let s = write("My, calendar", &[e.clone(), d.clone()]);
        assert!(s.lines().all(|l| l.len() <= 76));
        let p = parse(&s);
        assert_eq!((p.name.as_str(), &p.entries), ("My, calendar", &vec![e.clone(), d]));
        assert_eq!(starts(&e, 0, i64::MAX / 4).len(), 4);
        assert!(valid_rule("FREQ=WEEKLY;BYDAY=MO,WE") && valid_rule("") && !valid_rule("FREQ=MINUTELY") && !valid_rule("nonsense"));
    }
    #[test]
    fn every_windows_zone_exists() {
        assert!(WINDOWS.iter().all(|w| w.1.parse::<Tz>().is_ok()) && WINDOWS.len() > 130);
        assert!(LIKELY.iter().all(|z| z.parse::<Tz>().is_ok()));
    }
}
