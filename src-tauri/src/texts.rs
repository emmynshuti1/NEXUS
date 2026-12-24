//! Tools for text, numbers and dates. Everything here is a plain function of its arguments.
use crate::error::{Error, Result};
use chrono::{Datelike, Local, NaiveDate, NaiveDateTime, NaiveTime, Offset, TimeZone, Timelike};
use chrono_tz::Tz;
use std::collections::HashSet;

pub fn count(t: &str) -> String {
    let words = t.split_whitespace().count();
    let sentences = t.split(['.', '!', '?', '。', '！', '？']).filter(|s| s.chars().any(char::is_alphanumeric)).count();
    format!("Words: {words}\nCharacters: {} ({} without spaces)\nSentences: {sentences}\nParagraphs: {}\nReading time: about {} min", t.chars().count(), t.chars().filter(|c| !c.is_whitespace()).count(), t.split("\n\n").filter(|p| !p.trim().is_empty()).count(), words.div_ceil(220).max(1))
}

fn parts(t: &str) -> Vec<String> {
    t.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_lowercase).collect()
}
fn capital(w: &str) -> String {
    let mut c = w.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str())
}
pub fn change_case(t: &str, style: &str) -> Result<String> {
    Ok(match style {
        "upper" => t.to_uppercase(),
        "lower" => t.to_lowercase(),
        "title" => t.split_inclusive(char::is_whitespace).map(|w| capital(&w.to_lowercase())).collect(),
        "sentence" => {
            let mut start = true;
            t.to_lowercase().chars().map(|c| {
                let out = if start && c.is_alphabetic() { start = false; c.to_uppercase().collect::<String>() } else { c.to_string() };
                if matches!(c, '.' | '!' | '?' | '\n') { start = true }
                out
            }).collect()
        }
        "snake" => parts(t).join("_"),
        "kebab" => parts(t).join("-"),
        "camel" => parts(t).iter().enumerate().map(|(i, w)| if i == 0 { w.clone() } else { capital(w) }).collect(),
        _ => return Err(Error::invalid("Unknown style.")),
    })
}
pub fn sort_lines(t: &str, down: bool) -> String {
    let mut l: Vec<&str> = t.lines().filter(|l| !l.trim().is_empty()).collect();
    // Lines that are numbers are sorted by value, so 10 comes after 9.
    let num = |s: &str| s.trim().replace(',', ".").parse::<f64>().ok();
    if l.iter().all(|x| num(x).is_some()) {
        l.sort_by(|a, b| num(a).unwrap_or(0.0).total_cmp(&num(b).unwrap_or(0.0)));
    } else {
        l.sort_by_key(|x| x.trim().to_lowercase());
    }
    if down { l.reverse() }
    l.join("\n")
}
pub fn unique_lines(t: &str) -> String {
    let mut seen = HashSet::new();
    let all = t.lines().count();
    let l: Vec<&str> = t.lines().filter(|l| l.trim().is_empty() || seen.insert(l.trim().to_lowercase())).collect();
    format!("{}\n\n[{} repeated lines removed]", l.join("\n"), all - l.len())
}
pub fn emails(t: &str) -> Vec<String> {
    pick(t, |w| {
        let (a, b) = w.split_once('@')?;
        let good = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || "._%+-".contains(c));
        (good(a) && good(b) && b.contains('.') && !b.starts_with('.') && !b.ends_with('.')).then(|| w.to_string())
    })
}
pub fn links(t: &str) -> Vec<String> {
    pick(t, |w| {
        let i = w.find("https://").or_else(|| w.find("http://"))?;
        reqwest::Url::parse(&w[i..]).ok().map(|u| u.to_string())
    })
}
fn pick(t: &str, f: impl Fn(&str) -> Option<String>) -> Vec<String> {
    let mut seen = HashSet::new();
    t.split(|c: char| c.is_whitespace() || "<>\"'()[]{},;|".contains(c)).filter_map(|w| f(w.trim_matches(|c: char| ".:!?*_`".contains(c)))).filter(|x| seen.insert(x.to_lowercase())).take(500).collect()
}
pub fn numbers(t: &str) -> Vec<f64> {
    let mut out = vec![];
    let mut cur = String::new();
    for (i, c) in t.char_indices().chain([(t.len(), ' ')]) {
        let next = t[i.min(t.len())..].chars().nth(1).is_some_and(|n| n.is_ascii_digit());
        if c.is_ascii_digit() || (c == '.' && !cur.is_empty() && !cur.contains('.') && next) || (c == '-' && cur.is_empty() && next && !t[..i].ends_with(|p: char| p.is_alphanumeric())) {
            cur.push(c);
        } else if c == ',' && !cur.is_empty() && next && t[i + 1..].chars().take_while(char::is_ascii_digit).count() == 3 {
            // a separator between thousands
        } else if !cur.is_empty() {
            out.extend(cur.parse::<f64>());
            cur.clear();
        }
    }
    out
}
pub fn clean(t: &str) -> String {
    let mut out: Vec<String> = vec![];
    for l in t.replace(['\u{a0}', '\t'], " ").replace(['\u{200b}', '\u{feff}', '\u{ad}'], "").lines() {
        let l = l.split_whitespace().collect::<Vec<_>>().join(" ");
        if !(l.is_empty() && out.last().is_none_or(String::is_empty)) { out.push(l) }
    }
    out.join("\n").trim().to_string()
}
/// Lines that were added or removed, found through the longest common part.
pub fn compare(a: &str, b: &str) -> Result<String> {
    let (x, y): (Vec<&str>, Vec<&str>) = (a.lines().collect(), b.lines().collect());
    if x.len() * y.len() > 4_000_000 { return Err(Error::invalid("These texts are too long to compare.")) }
    let mut m = vec![vec![0u32; y.len() + 1]; x.len() + 1];
    for i in (0..x.len()).rev() { for j in (0..y.len()).rev() { m[i][j] = if x[i] == y[j] { m[i + 1][j + 1] + 1 } else { m[i + 1][j].max(m[i][j + 1]) } } }
    let (mut i, mut j, mut out, mut same) = (0, 0, vec![], 0);
    while i < x.len() || j < y.len() {
        if i < x.len() && j < y.len() && x[i] == y[j] { same += 1; i += 1; j += 1 }
        else if j == y.len() || (i < x.len() && m[i + 1][j] >= m[i][j + 1]) { out.push(format!("- {}", x[i])); i += 1 }
        else { out.push(format!("+ {}", y[j])); j += 1 }
    }
    Ok(if out.is_empty() { "The texts are the same.".into() } else { format!("{same} equal lines. Removed (-) and added (+):\n{}", out.join("\n")) })
}

const MORSE: &[(char, &str)] = &[('A', ".-"), ('B', "-..."), ('C', "-.-."), ('D', "-.."), ('E', "."), ('F', "..-."), ('G', "--."), ('H', "...."), ('I', ".."), ('J', ".---"), ('K', "-.-"), ('L', ".-.."), ('M', "--"), ('N', "-."), ('O', "---"), ('P', ".--."), ('Q', "--.-"), ('R', ".-."), ('S', "..."), ('T', "-"), ('U', "..-"), ('V', "...-"), ('W', ".--"), ('X', "-..-"), ('Y', "-.--"), ('Z', "--.."), ('0', "-----"), ('1', ".----"), ('2', "..---"), ('3', "...--"), ('4', "....-"), ('5', "....."), ('6', "-...."), ('7', "--..."), ('8', "---.."), ('9', "----."), ('.', ".-.-.-"), (',', "--..--"), ('?', "..--..")];
pub fn encode(t: &str, how: &str) -> Result<String> {
    use base64::{prelude::BASE64_STANDARD, Engine};
    Ok(match how {
        "base64" => BASE64_STANDARD.encode(t),
        "url" => t.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect(),
        "hex" => t.bytes().map(|b| format!("{b:02x}")).collect(),
        "binary" => t.bytes().map(|b| format!("{b:08b}")).collect::<Vec<_>>().join(" "),
        "html" => t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;"),
        "morse" => t.to_uppercase().split_whitespace().map(|w| w.chars().filter_map(|c| MORSE.iter().find(|m| m.0 == c).map(|m| m.1)).collect::<Vec<_>>().join(" ")).collect::<Vec<_>>().join(" / "),
        _ => return Err(Error::invalid("Unknown format.")),
    })
}
pub fn decode(t: &str, how: &str) -> Result<String> {
    use base64::{prelude::BASE64_STANDARD, Engine};
    let bad = || Error::invalid("That text is not in this format.");
    let utf = |b: Vec<u8>| String::from_utf8(b).map_err(|_| bad());
    let flat: String = t.chars().filter(|c| !c.is_whitespace()).collect();
    let byte = |s: &str, r: u32| s.is_ascii().then(|| u8::from_str_radix(s, r).ok()).flatten().ok_or_else(bad);
    match how {
        "base64" => utf(BASE64_STANDARD.decode(flat).map_err(|_| bad())?),
        "url" => {
            let b = t.replace('+', " ").into_bytes();
            let (mut out, mut i) = (vec![], 0);
            while i < b.len() {
                if b[i] == b'%' {
                    out.push(byte(std::str::from_utf8(b.get(i + 1..i + 3).ok_or_else(bad)?).map_err(|_| bad())?, 16)?);
                    i += 3;
                } else { out.push(b[i]); i += 1 }
            }
            utf(out)
        }
        "hex" | "binary" => {
            let (n, r) = if how == "hex" { (2, 16) } else { (8, 2) };
            if !flat.is_ascii() || !flat.len().is_multiple_of(n) { return Err(bad()) }
            utf((0..flat.len() / n).map(|i| byte(&flat[i * n..(i + 1) * n], r)).collect::<Result<_>>()?)
        }
        "html" => Ok(t.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&#39;", "'").replace("&amp;", "&")),
        "morse" => Ok(t.split('/').map(|w| w.split_whitespace().map(|s| MORSE.iter().find(|m| m.1 == s).map_or('?', |m| m.0)).collect::<String>()).collect::<Vec<_>>().join(" ")),
        _ => Err(Error::invalid("Unknown format.")),
    }
}
pub fn hash(b: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(b).iter().map(|x| format!("{x:02x}")).collect()
}

// ---------------------------------------------------------------- numbers

fn n(v: f64) -> String {
    let r = (v * 100.0).round() / 100.0;
    if r.fract() == 0.0 { format!("{r:.0}") } else { format!("{r:.2}") }
}
pub fn percentage(kind: &str, a: f64, b: f64) -> Result<String> {
    let zero = || Error::invalid("This cannot be calculated with zero.");
    Ok(match kind {
        "of" => format!("{}% of {} is {}", n(a), n(b), n(a * b / 100.0)),
        "share" => if b == 0.0 { return Err(zero()) } else { format!("{} is {}% of {}", n(a), n(a / b * 100.0), n(b)) },
        "change" => if a == 0.0 { return Err(zero()) } else { format!("From {} to {} is a change of {:+.2}%", n(a), n(b), (b - a) / a.abs() * 100.0) },
        _ => return Err(Error::invalid("Unknown calculation.")),
    })
}
pub fn split_bill(total: f64, people: i64, tip: f64) -> Result<String> {
    if !(1..=1000).contains(&people) || total < 0.0 || !(0.0..=100.0).contains(&tip) { return Err(Error::invalid("Use a positive amount, 1 to 1000 people and a tip of 0 to 100 percent.")) }
    let all = total * (1.0 + tip / 100.0);
    Ok(format!("Total with {}% tip: {}\nEach of {people}: {}", n(tip), n(all), n(all / people as f64)))
}
pub fn loan(amount: f64, rate: f64, months: i64) -> Result<String> {
    if amount <= 0.0 || !(0.0..=200.0).contains(&rate) || !(1..=1200).contains(&months) { return Err(Error::invalid("Use a positive amount, a yearly rate of 0 to 200 percent and 1 to 1200 months.")) }
    let (r, m) = (rate / 1200.0, months as f64);
    let pay = if r == 0.0 { amount / m } else { amount * r / (1.0 - (1.0 + r).powf(-m)) };
    Ok(format!("Monthly payment: {}\nPaid in total: {}\nInterest: {}", n(pay), n(pay * m), n(pay * m - amount)))
}
pub fn savings(start: f64, monthly: f64, rate: f64, years: i64) -> Result<String> {
    if start < 0.0 || monthly < 0.0 || !(-50.0..=100.0).contains(&rate) || !(1..=100).contains(&years) { return Err(Error::invalid("Use positive amounts, a rate up to 100 percent and 1 to 100 years.")) }
    let mut v = start;
    for _ in 0..years * 12 { v = v * (1.0 + rate / 1200.0) + monthly }
    let own = start + monthly * (years * 12) as f64;
    Ok(format!("After {years} years: {}\nPaid in: {}\nInterest: {}\nThis assumes a constant rate, which real savings rarely have.", n(v), n(own), n(v - own)))
}
pub fn statistics(t: &str) -> Result<String> {
    let mut v = numbers(t);
    if v.is_empty() { return Err(Error::invalid("There are no numbers in that text.")) }
    v.sort_by(f64::total_cmp);
    let (c, sum) = (v.len(), v.iter().sum::<f64>());
    let mean = sum / c as f64;
    let median = if c % 2 == 1 { v[c / 2] } else { (v[c / 2 - 1] + v[c / 2]) / 2.0 };
    let sd = (v.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / c as f64).sqrt();
    Ok(format!("Count: {c}\nSum: {}\nMean: {}\nMedian: {}\nSmallest: {}\nLargest: {}\nStandard deviation: {}", n(sum), n(mean), n(median), n(v[0]), n(v[c - 1]), n(sd)))
}
pub fn number_base(value: &str, from: i64, to: i64) -> Result<String> {
    if !(2..=36).contains(&from) || !(2..=36).contains(&to) { return Err(Error::invalid("The base must be between 2 and 36.")) }
    let v = value.trim().to_lowercase();
    let v = v.trim_start_matches("0x").trim_start_matches("0b");
    let mut x = u128::from_str_radix(v, from as u32).map_err(|_| Error::invalid("That is not a whole number in this base."))?;
    let mut out = vec![];
    loop {
        out.push(char::from_digit((x % to as u128) as u32, to as u32).unwrap_or('0'));
        x /= to as u128;
        if x == 0 { break }
    }
    Ok(out.iter().rev().collect::<String>().to_uppercase())
}
pub fn colour(t: &str) -> Result<String> {
    let bad = || Error::invalid("Give a colour such as #1E9DFF or 30, 157, 255.");
    let v = numbers(t);
    let hex = t.trim().trim_start_matches('#');
    let [r, g, b]: [u8; 3] = if v.len() == 3 && !t.contains('#') {
        if v.iter().any(|x| !(0.0..=255.0).contains(x)) { return Err(bad()) }
        [v[0] as u8, v[1] as u8, v[2] as u8]
    } else {
        let h: String = if hex.len() == 3 { hex.chars().flat_map(|c| [c, c]).collect() } else { hex.into() };
        if h.len() != 6 || !h.is_ascii() { return Err(bad()) }
        let p = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).map_err(|_| bad());
        [p(0)?, p(2)?, p(4)?]
    };
    let f = [r, g, b].map(|x| f64::from(x) / 255.0);
    let (hi, lo) = (f[0].max(f[1]).max(f[2]), f[0].min(f[1]).min(f[2]));
    let (d, l) = (hi - lo, (hi + lo) / 2.0);
    let h = if d == 0.0 { 0.0 } else if hi == f[0] { ((f[1] - f[2]) / d).rem_euclid(6.0) } else if hi == f[1] { (f[2] - f[0]) / d + 2.0 } else { (f[0] - f[1]) / d + 4.0 } * 60.0;
    let s = if d == 0.0 { 0.0 } else { d / (1.0 - (2.0 * l - 1.0).abs()) };
    Ok(format!("Hex: #{r:02X}{g:02X}{b:02X}\nRGB: {r}, {g}, {b}\nHSL: {h:.0}°, {:.0}%, {:.0}%", s * 100.0, l * 100.0))
}

// ---------------------------------------------------------------- dates

pub fn date(s: &str) -> Result<NaiveDate> {
    if s.trim().is_empty() { return Ok(Local::now().date_naive()) }
    NaiveDate::parse_from_str(s.trim(), "%Y-%m-%d").map_err(|_| Error::invalid("Use dates like 2026-01-31."))
}
/// Towns that are not the name of a time zone themselves, and countries with a single zone.
const PLACES: &[(&str, Tz)] = &[
    ("kenya", Tz::Africa__Nairobi), ("uganda", Tz::Africa__Kampala), ("rwanda", Tz::Africa__Kigali), ("tanzania", Tz::Africa__Dar_es_Salaam), ("burundi", Tz::Africa__Bujumbura), ("ethiopia", Tz::Africa__Addis_Ababa), ("nigeria", Tz::Africa__Lagos), ("abuja", Tz::Africa__Lagos), ("ghana", Tz::Africa__Accra), ("south africa", Tz::Africa__Johannesburg), ("cape town", Tz::Africa__Johannesburg), ("pretoria", Tz::Africa__Johannesburg), ("egypt", Tz::Africa__Cairo), ("morocco", Tz::Africa__Casablanca), ("rabat", Tz::Africa__Casablanca), ("senegal", Tz::Africa__Dakar), ("cameroon", Tz::Africa__Douala), ("goma", Tz::Africa__Lubumbashi),
    ("uk", Tz::Europe__London), ("england", Tz::Europe__London), ("france", Tz::Europe__Paris), ("lyon", Tz::Europe__Paris), ("germany", Tz::Europe__Berlin), ("munich", Tz::Europe__Berlin), ("frankfurt", Tz::Europe__Berlin), ("belgium", Tz::Europe__Brussels), ("spain", Tz::Europe__Madrid), ("barcelona", Tz::Europe__Madrid), ("italy", Tz::Europe__Rome), ("milan", Tz::Europe__Rome), ("switzerland", Tz::Europe__Zurich), ("geneva", Tz::Europe__Zurich), ("netherlands", Tz::Europe__Amsterdam), ("sweden", Tz::Europe__Stockholm), ("turkey", Tz::Europe__Istanbul), ("poland", Tz::Europe__Warsaw),
    ("dubai", Tz::Asia__Dubai), ("abu dhabi", Tz::Asia__Dubai), ("saudi arabia", Tz::Asia__Riyadh), ("mecca", Tz::Asia__Riyadh), ("doha", Tz::Asia__Qatar), ("india", Tz::Asia__Kolkata), ("mumbai", Tz::Asia__Kolkata), ("delhi", Tz::Asia__Kolkata), ("new delhi", Tz::Asia__Kolkata), ("bangalore", Tz::Asia__Kolkata), ("china", Tz::Asia__Shanghai), ("beijing", Tz::Asia__Shanghai), ("shenzhen", Tz::Asia__Shanghai), ("guangzhou", Tz::Asia__Shanghai), ("japan", Tz::Asia__Tokyo), ("osaka", Tz::Asia__Tokyo), ("korea", Tz::Asia__Seoul), ("israel", Tz::Asia__Jerusalem),
    ("san francisco", Tz::America__Los_Angeles), ("seattle", Tz::America__Los_Angeles), ("california", Tz::America__Los_Angeles), ("las vegas", Tz::America__Los_Angeles), ("washington", Tz::America__New_York), ("boston", Tz::America__New_York), ("miami", Tz::America__New_York), ("atlanta", Tz::America__New_York), ("philadelphia", Tz::America__New_York), ("dallas", Tz::America__Chicago), ("houston", Tz::America__Chicago), ("texas", Tz::America__Chicago), ("montreal", Tz::America__Toronto), ("ottawa", Tz::America__Toronto), ("rio de janeiro", Tz::America__Sao_Paulo), ("argentina", Tz::America__Argentina__Buenos_Aires), ("canberra", Tz::Australia__Sydney), ("new zealand", Tz::Pacific__Auckland), ("utc", Tz::UTC), ("gmt", Tz::UTC),
];
pub fn zone(place: &str) -> Result<Tz> {
    let p = place.trim().to_lowercase().replace('_', " ");
    let name = |z: &Tz| z.name().rsplit('/').next().unwrap_or("").replace('_', " ").to_lowercase();
    PLACES.iter().find(|x| x.0 == p).map(|x| x.1)
        .or_else(|| chrono_tz::TZ_VARIANTS.iter().find(|z| z.name().to_lowercase() == p.replace(' ', "_") || name(z) == p).copied())
        .or_else(|| p.split(',').next().filter(|f| f.trim() != p).and_then(|f| zone(f).ok()))
        .ok_or_else(|| Error::NotFound(format!("No time zone is known for “{place}”. Name a large city nearby.")))
}
pub fn world_time(place: &str) -> Result<String> {
    let z = zone(place)?;
    let (now, here) = (chrono::Utc::now().with_timezone(&z), Local::now());
    let diff = f64::from(now.offset().fix().local_minus_utc() - here.offset().fix().local_minus_utc()) / 3600.0;
    Ok(format!("{}: {} ({}, {:+} hours from here)", place.trim(), now.format("%H:%M, %A %d %B %Y"), z.name(), diff))
}
pub fn convert_time(t: &str, from: &str, to: &str) -> Result<String> {
    let bad = || Error::invalid("Use a time like 15:30 or 2026-01-31T15:30.");
    let at = NaiveDateTime::parse_from_str(t.trim(), "%Y-%m-%dT%H:%M").ok().or_else(|| NaiveTime::parse_from_str(t.trim(), "%H:%M").ok().map(|x| Local::now().date_naive().and_time(x))).ok_or_else(bad)?;
    let utc = if from.trim().is_empty() { Local.from_local_datetime(&at).earliest().map(|d| d.to_utc()) } else { zone(from)?.from_local_datetime(&at).earliest().map(|d| d.to_utc()) }.ok_or_else(bad)?;
    let there = if to.trim().is_empty() { utc.with_timezone(&Local).naive_local() } else { utc.with_timezone(&zone(to)?).naive_local() };
    let name = |s: &str| if s.trim().is_empty() { "here".to_string() } else { s.trim().to_string() };
    Ok(format!("{} {} is {} {}{}", at.format("%H:%M"), name(from), there.format("%H:%M"), name(to), if there.date() == at.date() { String::new() } else { format!(" on {}", there.format("%A %d %B")) }))
}
pub fn add_to_date(from: &str, days: i64, weeks: i64, months: i64) -> Result<String> {
    let far = || Error::invalid("That date is too far away.");
    let mut d = date(from)?;
    let m = chrono::Months::new(u32::try_from(months.unsigned_abs()).map_err(|_| far())?);
    d = if months < 0 { d.checked_sub_months(m) } else { d.checked_add_months(m) }.ok_or_else(far)?;
    let total = weeks.checked_mul(7).and_then(|w| w.checked_add(days)).filter(|x| x.abs() < 4_000_000).ok_or_else(far)?;
    d = d.checked_add_signed(chrono::Duration::days(total)).ok_or_else(far)?;
    Ok(d.format("%A %d %B %Y (%Y-%m-%d)").to_string())
}
pub fn week(s: &str) -> Result<String> {
    let d = date(s)?;
    let leap = NaiveDate::from_ymd_opt(d.year(), 2, 29).is_some();
    Ok(format!("{} is in week {} of {}, day {} of {}.", d, d.iso_week().week(), d.iso_week().year(), d.ordinal(), if leap { 366 } else { 365 }))
}
pub fn age(birth: &str) -> Result<String> {
    let (b, t) = (date(birth)?, Local::now().date_naive());
    if birth.trim().is_empty() || b > t { return Err(Error::invalid("Give a date in the past, like 1998-04-23.")) }
    let years = t.years_since(b).unwrap_or(0);
    let on = |y: i32| NaiveDate::from_ymd_opt(y, b.month(), b.day()).or_else(|| NaiveDate::from_ymd_opt(y, 3, 1));
    let next = on(t.year()).filter(|d| *d >= t).or_else(|| on(t.year() + 1)).unwrap_or(t);
    Ok(format!("{years} years old, {} days in total. The next birthday is in {} days, on a {}.", (t - b).num_days(), (next - t).num_days(), next.format("%A")))
}
pub fn month(s: &str) -> Result<String> {
    let d = if s.trim().is_empty() { date("")? } else { date(&format!("{}-01", s.trim()))? };
    let first = d.with_day(1).unwrap_or(d);
    let mut out = format!("{}\nMo Tu We Th Fr Sa Su\n{}", d.format("%B %Y"), "   ".repeat(first.weekday().num_days_from_monday() as usize));
    let mut x = first;
    while x.month() == first.month() {
        out += &format!("{:2}{}", x.day(), if x.weekday() == chrono::Weekday::Sun { "\n" } else { " " });
        x = x.succ_opt().ok_or_else(|| Error::invalid("That date is too far away."))?;
    }
    Ok(out)
}
pub fn moon(s: &str) -> Result<String> {
    let d = date(s)?;
    // Days since the new moon of 6 January 2000, in periods of 29.53 days.
    let days = (d - NaiveDate::from_ymd_opt(2000, 1, 6).unwrap_or(d)).num_days() as f64 + 0.24;
    let p = (days / 29.530_588_853).rem_euclid(1.0);
    let name = ["New moon", "Waxing crescent", "First quarter", "Waxing gibbous", "Full moon", "Waning gibbous", "Last quarter", "Waning crescent"][((p * 8.0 + 0.5) as usize) % 8];
    Ok(format!("{d}: {name}, about {:.0}% lit. The next full moon is in about {:.0} days.", (1.0 - (p * std::f64::consts::TAU).cos()) * 50.0, ((0.5 - p).rem_euclid(1.0) * 29.53).round()))
}
/// "in 2 h 5 min" or "3 d ago", for lists.
pub fn when(ms: i64) -> String {
    chrono::DateTime::from_timestamp_millis(ms).map(|d| d.with_timezone(&Local)).map(|d| if d.hour() == 0 && d.minute() == 0 { d.format("%Y-%m-%d").to_string() } else { d.format("%Y-%m-%d %H:%M").to_string() }).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn text_tools() {
        assert!(count("One two. Three!").starts_with("Words: 3"));
        assert_eq!(["upper", "title", "sentence", "snake", "kebab", "camel"].map(|s| change_case("hello big WORLD. ok", s).unwrap()), ["HELLO BIG WORLD. OK", "Hello Big World. Ok", "Hello big world. Ok", "hello_big_world_ok", "hello-big-world-ok", "helloBigWorldOk"]);
        assert_eq!((sort_lines("b\nA\nc", false).as_str(), sort_lines("10\n9\n1", true).as_str()), ("A\nb\nc", "10\n9\n1"));
        assert!(unique_lines("a\nb\nA").starts_with("a\nb\n\n[1"));
        assert_eq!(emails("Write to <ann@site.org>, ann@site.org or x@y."), ["ann@site.org"]);
        assert_eq!(links("see (https://a.org/x?y=1), http://b.org."), ["https://a.org/x?y=1", "http://b.org/"]);
        assert_eq!(numbers("1,250.5 and -3, 7 items, v2.0. A-4"), [1250.5, -3.0, 7.0, 2.0, 4.0]);
        assert_eq!(clean("  a \u{a0} b\n\n\n c\u{200b} \n"), "a b\n\nc");
        assert_eq!(compare("a\nb\nc", "a\nx\nc").unwrap(), "2 equal lines. Removed (-) and added (+):\n- b\n+ x");
    }
    #[test]
    fn every_format_can_be_read_back() {
        for f in ["base64", "url", "hex", "binary", "html"] { assert_eq!(decode(&encode("Héllo <b> & 1+1", f).unwrap(), f).unwrap(), "Héllo <b> & 1+1", "{f}") }
        assert_eq!(decode(&encode("SOS 2", "morse").unwrap(), "morse").unwrap(), "SOS 2");
        for f in ["base64", "hex", "binary"] { assert!(decode("é!", f).is_err(), "{f}") }
        assert!(decode("%4", "url").is_err() && decode("%zz", "url").is_err());
        assert_eq!(hash(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }
    #[test]
    fn number_tools() {
        assert_eq!(percentage("of", 18.0, 250.0).unwrap(), "18% of 250 is 45");
        assert_eq!(percentage("change", 80.0, 100.0).unwrap(), "From 80 to 100 is a change of +25.00%");
        assert!(percentage("share", 1.0, 0.0).is_err() && split_bill(10.0, 0, 0.0).is_err());
        assert!(split_bill(100.0, 4, 10.0).unwrap().ends_with("27.50"));
        assert!(loan(200_000.0, 6.0, 360).unwrap().contains("1199.10") && loan(1200.0, 0.0, 12).unwrap().contains(": 100\n"));
        assert!(savings(1000.0, 0.0, 0.0, 1).unwrap().contains("1000"));
        assert!(statistics("2 4 4 4 5 5 7 9").unwrap().contains("Standard deviation: 2"));
        assert_eq!((number_base("255", 10, 16).unwrap().as_str(), number_base("0xff", 16, 2).unwrap().as_str()), ("FF", "11111111"));
        assert!(number_base("9", 8, 10).is_err());
        assert!(colour("#1E9DFF").unwrap().contains("RGB: 30, 157, 255") && colour("30, 157, 255").unwrap().contains("#1E9DFF") && colour("#fff").unwrap().contains("HSL: 0°, 0%, 100%") && colour("blue").is_err());
    }
    #[test]
    fn date_tools() {
        assert_eq!(add_to_date("2026-01-31", 0, 0, 1).unwrap(), "Saturday 28 February 2026 (2026-02-28)");
        assert_eq!(add_to_date("2026-03-01", -1, -1, 0).unwrap(), "Saturday 21 February 2026 (2026-02-21)");
        assert!(add_to_date("", i64::MAX, 1, 0).is_err());
        assert!(week("2026-12-24").unwrap().contains("week 52 of 2026, day 358 of 365"));
        assert!(month("2026-12").unwrap().contains("Mo Tu We Th Fr Sa Su\n    1  2") && month("x").is_err());
        assert!(moon("2026-12-24").unwrap().contains("Full moon"));
        assert!(age("1990-02-29").is_err() && age("2999-01-01").is_err() && age("1992-02-29").unwrap().contains("years old"));
        for p in ["Nairobi", "new york", "Tokyo", "Paris, France", "kenya", "Europe/London"] { assert!(zone(p).is_ok(), "{p}") }
        assert!(zone("Atlantis").is_err());
        assert_eq!(convert_time("2026-01-10T12:00", "Lisbon", "Tokyo").unwrap(), "12:00 Lisbon is 21:00 Tokyo");
        assert!(world_time("Nairobi").unwrap().contains("Africa/Nairobi"));
    }
}
