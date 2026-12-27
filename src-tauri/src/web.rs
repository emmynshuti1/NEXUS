//! What NEXUS reads from the internet on request: pages the user approved, the weather, and a few public services
//! that need no account. Each receives only the words it needs, such as the name of a town.
use crate::{
    error::{Error, Result},
    providers::get_json,
    state::AppState,
};
use futures_util::StreamExt;
use serde::Serialize;
use serde_json::Value;
use std::net::{IpAddr, SocketAddr};

const MAX_PAGE: usize = 2_000_000;

/// Addresses on the user's own network must stay out of a model's reach.
fn public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(a) => {
            let o = a.octets();
            !(a.is_private() || a.is_loopback() || a.is_link_local() || a.is_unspecified() || a.is_broadcast() || a.is_multicast() || a.is_documentation()
                || o[0] == 0 || o[0] >= 240 || (o[0] == 100 && (64..128).contains(&o[1])) || (o[0] == 192 && o[1] == 0 && o[2] == 0) || (o[0] == 198 && (o[1] & 0xfe) == 18))
        }
        IpAddr::V6(a) => match a.to_ipv4_mapped() {
            Some(v4) => public(IpAddr::V4(v4)),
            None => !(a.is_loopback() || a.is_unspecified() || a.is_multicast() || a.is_unique_local() || a.is_unicast_link_local() || (a.segments()[0] == 0x64 && a.segments()[1] == 0xff9b)),
        },
    }
}

pub fn online_allowed(st: &AppState) -> Result<()> {
    if st.cfg().local_only { Err(Error::Denied("Local-only mode is on, so NEXUS does not read from the internet.".into())) } else { Ok(()) }
}

/// A client that can reach only the public address this host has right now.
pub async fn client_for(u: &reqwest::Url) -> Result<reqwest::Client> {
    let host = u.host_str().unwrap_or("").trim_matches(['[', ']']).to_string();
    let port = u.port_or_known_default().unwrap_or(443);
    let found: Vec<SocketAddr> = tokio::net::lookup_host((host.as_str(), port)).await.map_err(|_| Error::provider("network", "That web address could not be found."))?.collect();
    if found.is_empty() || found.iter().any(|a| !public(a.ip())) {
        return Err(Error::Denied("That address belongs to a private network, so NEXUS does not read it.".into()));
    }
    Ok(reqwest::Client::builder()
        .user_agent("Mozilla/5.0 (compatible; NEXUS desktop)")
        .redirect(reqwest::redirect::Policy::none())
        .no_proxy()
        .resolve_to_addrs(&host, &found)
        .timeout(std::time::Duration::from_secs(25))
        .build()?)
}

/// Fetches a page as readable text. Every hop is resolved first and pinned to the address that was checked.
pub async fn page(st: &AppState, url: &str) -> Result<String> {
    online_allowed(st)?;
    let mut u = crate::tools::check_url(url)?;
    for _ in 0..6 {
        let http = client_for(&u).await?;
        let r = http.get(u.clone()).header("Accept", "text/html,text/plain;q=0.9").send().await?;
        if r.status().is_redirection() {
            let to = r.headers().get("location").and_then(|l| l.to_str().ok()).ok_or_else(|| Error::Other("The page redirects without an address.".into()))?;
            u = crate::tools::check_url(u.join(to).map_err(|_| Error::invalid("The page redirects to an invalid address."))?.as_str())?;
            continue;
        }
        if !r.status().is_success() {
            return Err(Error::Other(format!("The page answered with error {}.", r.status().as_u16())));
        }
        let kind = r.headers().get("content-type").and_then(|c| c.to_str().ok()).unwrap_or("text/html").to_lowercase();
        if !["text/", "json", "xml"].iter().any(|t| kind.contains(t)) {
            return Err(Error::invalid("That address is not a readable page."));
        }
        let mut body = vec![];
        let mut s = r.bytes_stream();
        while let Some(c) = s.next().await {
            body.extend_from_slice(&c?);
            if body.len() > MAX_PAGE {
                break;
            }
        }
        let raw = String::from_utf8_lossy(&body);
        let mut t = if kind.contains("html") { readable(&raw) } else { raw.to_string() };
        if t.len() > 24_000 {
            t.truncate(crate::settings::floor_char(&t, 24_000));
            t += "\n[The page continues.]";
        }
        return if t.trim().is_empty() { Err(Error::Other("That page has no readable text.".into())) } else { Ok(format!("{u}\n\n{t}")) };
    }
    Err(Error::Other("The page redirects too many times.".into()))
}

/// Text of an HTML page without scripts, styles, menus and markup.
pub fn readable(html: &str) -> String {
    let mut out = String::new();
    let mut rest = html;
    while let Some(i) = rest.find('<') {
        out += &rest[..i];
        rest = &rest[i..];
        if let Some(r) = rest.strip_prefix("<!--") {
            rest = r.find("-->").map_or("", |e| &r[e + 3..]);
            continue;
        }
        let name: String = rest[1..].chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '/').collect::<String>().to_ascii_lowercase();
        if matches!(name.as_str(), "script" | "style" | "noscript" | "svg" | "nav" | "footer" | "template" | "iframe") {
            let end = format!("</{name}");
            // ASCII case is all that differs in tag names, so byte positions stay valid.
            let low = rest.to_ascii_lowercase();
            rest = low.find(&end).map_or("", |e| &rest[e..]);
            rest = rest.find('>').map_or("", |e| &rest[e + 1..]);
            continue;
        }
        if matches!(name.trim_start_matches('/'), "p" | "div" | "br" | "li" | "tr" | "h1" | "h2" | "h3" | "h4" | "h5" | "section" | "article" | "title" | "ul" | "ol" | "table") {
            out.push('\n');
        } else if name == "td" || name == "th" {
            out.push(' ');
        }
        rest = rest.find('>').map_or("", |e| &rest[e + 1..]);
    }
    out += rest;
    let out = entities(&out);
    let mut lines: Vec<String> = vec![];
    for l in out.lines() {
        let l = l.split_whitespace().collect::<Vec<_>>().join(" ");
        if !l.is_empty() && lines.last() != Some(&l) {
            lines.push(l);
        }
    }
    lines.join("\n")
}
fn entities(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out += &rest[..i];
        rest = &rest[i..];
        let end = rest.char_indices().take(12).find(|(_, c)| *c == ';').map(|(i, _)| i);
        let known = end.and_then(|e| {
            let n = &rest[1..e];
            let c = match n {
                "amp" => '&', "lt" => '<', "gt" => '>', "quot" => '"', "apos" => '\'', "nbsp" => ' ', "ndash" => '–', "mdash" => '—', "hellip" => '…', "rsquo" => '’', "lsquo" => '‘',
                "ldquo" => '“', "rdquo" => '”', "eacute" => 'é', "copy" => '©',
                _ => {
                    let d = n.strip_prefix('#')?;
                    char::from_u32(d.strip_prefix(['x', 'X']).map_or_else(|| d.parse().ok(), |h| u32::from_str_radix(h, 16).ok())?)?
                }
            };
            Some((c, e))
        });
        match known {
            Some((c, e)) => {
                out.push(c);
                rest = &rest[e + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out + rest
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Weather {
    pub place: String,
    pub temp: f64,
    pub feels: f64,
    pub humidity: f64,
    pub wind: f64,
    pub code: i64,
    pub text: &'static str,
    pub days: Vec<Forecast>,
}
#[derive(Debug, Clone, Serialize)]
pub struct Forecast {
    pub date: String,
    pub min: f64,
    pub max: f64,
    pub rain: Option<f64>,
    pub code: i64,
    pub text: &'static str,
}
/// WMO weather codes.
fn sky(code: i64) -> &'static str {
    match code {
        0 => "Clear sky",
        1 | 2 => "Partly cloudy",
        3 => "Overcast",
        45 | 48 => "Fog",
        51..=57 => "Drizzle",
        61..=67 => "Rain",
        71..=77 => "Snow",
        80..=82 => "Showers",
        85 | 86 => "Snow showers",
        95..=99 => "Thunderstorm",
        _ => "Unknown",
    }
}
fn url(base: &str, p: &[(&str, String)]) -> Result<reqwest::Url> {
    reqwest::Url::parse_with_params(base, p).map_err(|_| Error::invalid("That request is not valid."))
}
/// Name with country, latitude and longitude of a town.
async fn locate(st: &AppState, place: &str) -> Result<(String, f64, f64)> {
    online_allowed(st)?;
    let place = place.trim();
    if place.is_empty() || place.len() > 80 {
        return Err(Error::invalid("Name a town or city. The user can also set one in Settings, General."));
    }
    // The service knows towns only by their own name, so "Paris, France" is asked for as "Paris".
    let g = get_json(st.http.get(url("https://geocoding-api.open-meteo.com/v1/search", &[("name", place.split(',').next().unwrap_or(place).trim().into()), ("count", "10".into())])?)).await?;
    let country = place.split(',').nth(1).map(|c| c.trim().to_lowercase()).unwrap_or_default();
    let all = g["results"].as_array().cloned().unwrap_or_default();
    let l = all.iter().find(|r| !country.is_empty() && [&r["country"], &r["country_code"], &r["admin1"]].iter().any(|c| c.as_str().is_some_and(|c| c.to_lowercase() == country))).or(all.first()).cloned().unwrap_or_default();
    let (Some(lat), Some(lon)) = (l["latitude"].as_f64(), l["longitude"].as_f64()) else { return Err(Error::NotFound(format!("No place called “{place}” was found."))) };
    Ok(([l["name"].as_str(), l["country"].as_str()].into_iter().flatten().collect::<Vec<_>>().join(", "), lat, lon))
}
fn unexpected() -> Error {
    Error::provider("rejected", "The service sent an unexpected answer.")
}
pub async fn sun(st: &AppState, place: &str) -> Result<String> {
    let (name, lat, lon) = locate(st, place).await?;
    let v = get_json(st.http.get(url("https://api.open-meteo.com/v1/forecast", &[("latitude", lat.to_string()), ("longitude", lon.to_string()), ("daily", "sunrise,sunset,daylight_duration".into()), ("timezone", "auto".into()), ("forecast_days", "1".into())])?)).await?;
    let d = &v["daily"];
    let at = |k: &str| d[k][0].as_str().and_then(|s| s.split('T').nth(1)).map(str::to_string).ok_or_else(unexpected);
    let light = d["daylight_duration"][0].as_f64().unwrap_or(0.0) as i64;
    Ok(format!("{name}, today, local time: sunrise {}, sunset {}, {} h {:02} min of daylight.", at("sunrise")?, at("sunset")?, light / 3600, light % 3600 / 60))
}
pub async fn air(st: &AppState, place: &str) -> Result<String> {
    let (name, lat, lon) = locate(st, place).await?;
    let v = get_json(st.http.get(url("https://air-quality-api.open-meteo.com/v1/air-quality", &[("latitude", lat.to_string()), ("longitude", lon.to_string()), ("current", "european_aqi,pm10,pm2_5,uv_index".into()), ("timezone", "auto".into())])?)).await?;
    let c = &v["current"];
    let aqi = c["european_aqi"].as_f64().ok_or_else(unexpected)?;
    let word = match aqi as i64 { ..=20 => "good", 21..=40 => "fair", 41..=60 => "moderate", 61..=80 => "poor", 81..=100 => "very poor", _ => "extremely poor" };
    let n = |k: &str| c[k].as_f64().map_or("unknown".into(), |x| format!("{x:.0}"));
    Ok(format!("{name}: air quality is {word} (European index {aqi:.0}). Fine dust PM2.5 {} µg/m³, PM10 {} µg/m³, UV index {}.", n("pm2_5"), n("pm10"), n("uv_index")))
}
pub async fn currency(st: &AppState, amount: f64, from: &str, to: &str) -> Result<String> {
    online_allowed(st)?;
    let (f, t) = (from.to_uppercase(), to.to_uppercase());
    if [&f, &t].iter().any(|c| c.len() != 3 || !c.chars().all(|x| x.is_ascii_uppercase())) {
        return Err(Error::invalid("Use currency codes of three letters, such as USD, EUR or JPY."));
    }
    let v = get_json(st.http.get(format!("https://open.er-api.com/v6/latest/{f}"))).await?;
    let r = v["rates"][&t].as_f64().ok_or_else(|| Error::NotFound(format!("There is no rate for {f} to {t}.")))?;
    Ok(format!("{amount} {f} = {:.2} {t}\nRate: 1 {f} = {r} {t}, of {}. Banks and exchange offices add their own margin. Rates by Exchange Rate API (www.exchangerate-api.com).", amount * r, v["time_last_update_utc"].as_str().unwrap_or("today")))
}
pub async fn holidays(st: &AppState, country: &str) -> Result<String> {
    use chrono::Datelike;
    online_allowed(st)?;
    let c = country.to_uppercase();
    if c.len() != 2 || !c.chars().all(|x| x.is_ascii_uppercase()) {
        return Err(Error::invalid("Use a country code of two letters, such as FR, US or ZA."));
    }
    let today = chrono::Local::now().date_naive();
    let mut out = vec![];
    for y in [today.year(), today.year() + 1] {
        // Countries the service does not know are answered with an empty text.
        let r = st.http.get(format!("https://date.nager.at/api/v3/PublicHolidays/{y}/{c}")).timeout(std::time::Duration::from_secs(20)).send().await?;
        let t = if r.status().is_success() { r.text().await? } else { String::new() };
        for h in serde_json::from_str::<Value>(&t).unwrap_or_default().as_array().into_iter().flatten() {
            if let (Some(d), Some(n)) = (h["date"].as_str(), h["name"].as_str()) {
                if d >= today.to_string().as_str() {
                    out.push(format!("{d}: {n}"));
                }
            }
        }
    }
    out.dedup();
    out.truncate(12);
    if out.is_empty() { Err(Error::NotFound(format!("The holidays of {c} are not known to the service (date.nager.at)."))) } else { Ok(out.join("\n")) }
}
pub async fn define(st: &AppState, word: &str) -> Result<String> {
    online_allowed(st)?;
    let mut u = url("https://api.dictionaryapi.dev/api/v2/entries/en/", &[])?;
    if word.is_empty() || word.len() > 60 {
        return Err(Error::invalid("Give one word."));
    }
    u.path_segments_mut().map_err(|()| unexpected())?.pop_if_empty().push(word);
    u.set_query(None);
    let r = st.http.get(u).timeout(std::time::Duration::from_secs(20)).send().await?;
    if r.status().as_u16() == 404 {
        return Err(Error::NotFound(format!("The dictionary does not know “{word}”.")));
    }
    let v: Value = r.json().await?;
    let mut out = vec![];
    for m in v[0]["meanings"].as_array().into_iter().flatten().take(4) {
        for d in m["definitions"].as_array().into_iter().flatten().take(2) {
            out.push(format!("- ({}) {}", m["partOfSpeech"].as_str().unwrap_or(""), d["definition"].as_str().unwrap_or("")));
        }
    }
    if out.is_empty() { Err(unexpected()) } else { Ok(format!("{word}\n{}", out.join("\n"))) }
}
pub async fn wikipedia(st: &AppState, topic: &str, lang: &str) -> Result<String> {
    online_allowed(st)?;
    let l = if (2..=3).contains(&lang.len()) && lang.chars().all(|c| c.is_ascii_lowercase()) { lang } else { "en" };
    if topic.is_empty() || topic.len() > 200 {
        return Err(Error::invalid("Give a topic."));
    }
    // The best match of the search, with the introduction of its article, in one request.
    let v = get_json(st.http.get(url(&format!("https://{l}.wikipedia.org/w/api.php"), &[("action", "query".into()), ("format", "json".into()), ("formatversion", "2".into()), ("generator", "search".into()), ("gsrsearch", topic.into()), ("gsrlimit", "1".into()), ("prop", "extracts|info".into()), ("inprop", "url".into()), ("exintro", "1".into()), ("explaintext", "1".into())])?)).await?;
    let p = &v["query"]["pages"][0];
    let t = p["extract"].as_str().filter(|t| !t.trim().is_empty()).ok_or_else(|| Error::NotFound(format!("Wikipedia has no article about “{topic}”.")))?;
    Ok(format!("{}\n{}\n\n{}", p["title"].as_str().unwrap_or(topic), p["fullurl"].as_str().unwrap_or(""), t.chars().take(4000).collect::<String>()))
}
pub async fn check(st: &AppState, address: &str) -> Result<String> {
    online_allowed(st)?;
    let u = crate::tools::check_url(&if address.contains("://") { address.to_string() } else { format!("https://{address}") })?;
    let http = client_for(&u).await?;
    let t = std::time::Instant::now();
    let host = u.host_str().unwrap_or("").to_string();
    match http.get(u).send().await {
        Ok(r) => Ok(format!("{host} answered in {} ms with status {}{}.", t.elapsed().as_millis(), r.status().as_u16(), if r.status().is_server_error() { ", so the site has a problem" } else { "" })),
        Err(e) => Ok(format!("{host} does not answer: {}", Error::from(e))),
    }
}
/// Times three independent, well-known hosts. Nothing but the request itself is sent.
pub async fn latency(st: &AppState) -> Result<String> {
    online_allowed(st)?;
    let mut out = vec![];
    for (n, u) in [("Cloudflare", "https://www.cloudflare.com/cdn-cgi/trace"), ("Google", "https://www.google.com/generate_204"), ("Microsoft", "http://www.msftconnecttest.com/connecttest.txt")] {
        // The first request opens the connection. The second one shows the time of a round trip.
        let ask = || st.http.get(u).timeout(std::time::Duration::from_secs(8)).send();
        let first = ask().await;
        let t = std::time::Instant::now();
        out.push(match (first.is_ok(), ask().await) { (true, Ok(_)) => format!("{n}: {} ms", t.elapsed().as_millis()), _ => format!("{n}: no answer") });
    }
    let dead = out.iter().filter(|x| x.ends_with("no answer")).count();
    Ok(format!("{}\n{}", match dead { 0 => "The internet connection works.", 3 => "There is no internet connection.", _ => "The connection works, but not every site answers." }, out.join("\n")))
}
pub async fn feed(st: &AppState, address: &str) -> Result<String> {
    let t = page(st, address).await?;
    let l = headlines(&t);
    if l.is_empty() { Err(Error::invalid("That address is not an RSS or Atom feed.")) } else { Ok(l.join("\n")) }
}
fn headlines(xml: &str) -> Vec<String> {
    let part = |s: &str, tag: &str| -> Option<String> {
        let i = s.find(&format!("<{tag}"))?;
        let s = &s[i..];
        let s = &s[s.find('>')? + 1..];
        let t = &s[..s.find(&format!("</{tag}"))?];
        Some(entities(t.trim().trim_start_matches("<![CDATA[").trim_end_matches("]]>").trim()))
    };
    let tag = if xml.contains("<item") { "<item" } else { "<entry" };
    xml.split(tag).skip(1).take(20).filter_map(|e| Some(format!("- {}{}", part(e, "title")?, part(e, "pubDate").or_else(|| part(e, "updated")).map_or(String::new(), |d| format!(" ({d})"))))).collect()
}
pub async fn weather(st: &AppState, place: &str) -> Result<Weather> {
    online_allowed(st)?;
    let (name, lat, lon) = locate(st, place).await?;
    let v = get_json(st.http.get(url(
        "https://api.open-meteo.com/v1/forecast",
        &[
            ("latitude", lat.to_string()),
            ("longitude", lon.to_string()),
            ("current", "temperature_2m,relative_humidity_2m,apparent_temperature,weather_code,wind_speed_10m".into()),
            ("daily", "weather_code,temperature_2m_max,temperature_2m_min,precipitation_probability_max".into()),
            ("timezone", "auto".into()),
            ("forecast_days", "4".into()),
        ],
    )?))
    .await?;
    report(name, &v)
}
fn report(place: String, v: &Value) -> Result<Weather> {
    let c = &v["current"];
    let n = |x: &Value| x.as_f64().ok_or_else(|| Error::provider("rejected", "The weather service sent an unexpected answer."));
    let d = &v["daily"];
    let days = d["time"].as_array().into_iter().flatten().enumerate().filter_map(|(i, t)| {
        let code = d["weather_code"][i].as_i64()?;
        Some(Forecast { date: t.as_str()?.into(), min: d["temperature_2m_min"][i].as_f64()?, max: d["temperature_2m_max"][i].as_f64()?, rain: d["precipitation_probability_max"][i].as_f64(), code, text: sky(code) })
    });
    let code = c["weather_code"].as_i64().unwrap_or(-1);
    Ok(Weather { place, temp: n(&c["temperature_2m"])?, feels: n(&c["apparent_temperature"])?, humidity: n(&c["relative_humidity_2m"])?, wind: n(&c["wind_speed_10m"])?, code, text: sky(code), days: days.collect() })
}
impl Weather {
    pub fn words(&self) -> String {
        let mut s = format!("{}: {:.0} °C, {}, feels like {:.0} °C, humidity {:.0}%, wind {:.0} km/h.", self.place, self.temp, self.text.to_lowercase(), self.feels, self.humidity, self.wind);
        for d in &self.days {
            s += &format!("\n{}: {:.0} to {:.0} °C, {}{}", d.date, d.min, d.max, d.text.to_lowercase(), d.rain.map_or(String::new(), |r| format!(", {r:.0}% chance of rain")));
        }
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{db::Db, settings::Settings};
    #[test]
    fn feeds() {
        assert_eq!(headlines("<rss><title>All</title><item><title><![CDATA[One & two]]></title><pubDate>Mon</pubDate></item><item><title>A &amp; B</title></item></rss>"), ["- One & two (Mon)", "- A & B"]);
        assert_eq!(headlines("<feed><entry><title type='html'>X</title><updated>2026</updated></entry></feed>"), ["- X (2026)"]);
        assert!(headlines("<html>").is_empty());
    }
    /// Asks the real services: `cargo test live_services -- --ignored --nocapture`.
    #[tokio::test]
    #[ignore]
    async fn live_services() {
        let d = tempfile::tempdir().unwrap();
        let st = AppState::new(Db::open(&d.path().join("t.db")).unwrap().0, d.path().into());
        let out = [currency(&st, 10.0, "usd", "jpy").await, currency(&st, 1.0, "USD", "XXX").await, holidays(&st, "FR").await, holidays(&st, "KE").await, define(&st, "nexus").await, define(&st, "qwxzy").await, wikipedia(&st, "Lisbon", "").await, wikipedia(&st, "Lisbonne", "fr").await,
            sun(&st, "Lisbon").await, air(&st, "Paris, France").await, check(&st, "example.com").await, check(&st, "http://127.0.0.1").await, latency(&st).await, feed(&st, "https://feeds.bbci.co.uk/news/rss.xml").await];
        for (i, o) in out.iter().enumerate() {
            println!("--- {i}: {}", match o { Ok(t) => t.chars().take(300).collect::<String>(), Err(e) => format!("ERROR {e}") });
        }
        assert_eq!(out.iter().map(Result::is_ok).collect::<Vec<_>>(), [true, false, true, out[3].is_ok(), true, false, true, true, true, true, true, false, true, true]);
    }
    #[test]
    fn private_networks_are_refused() {
        for a in ["127.0.0.1", "10.1.2.3", "192.168.1.1", "172.16.0.1", "169.254.169.254", "0.0.0.0", "100.64.0.1", "::1", "fe80::1", "fd00::1", "::ffff:127.0.0.1", "64:ff9b::a00:1"] {
            assert!(!public(a.parse().unwrap()), "{a}");
        }
        assert!(public("1.1.1.1".parse().unwrap()) && public("2606:4700::1111".parse().unwrap()));
    }
    #[tokio::test]
    async fn local_addresses_never_get_a_request() {
        let d = tempfile::tempdir().unwrap();
        let st = AppState::new(Db::open(&d.path().join("t.db")).unwrap().0, d.path().into());
        for u in ["http://127.0.0.1:1/", "http://localhost:1/", "http://[::1]:1/"] {
            assert_eq!(page(&st, u).await.unwrap_err().code(), "denied", "{u}");
        }
        *st.settings.write().unwrap() = Settings { local_only: true, ..Default::default() };
        assert_eq!(page(&st, "https://example.com").await.unwrap_err().code(), "denied");
        assert_eq!(weather(&st, "Lisbon").await.unwrap_err().code(), "denied");
    }
    #[test]
    fn pages_become_text() {
        let t = readable("<html><head><title>Hi &amp; bye</title><style>p{}</style></head><BODY><SCRIPT>if(a<b){}</SCRIPT><nav>Menu</nav><p>One&nbsp;two</p><p>Caf&#233; &#x2713; &unknown;</p><!-- x --></body>");
        assert_eq!(t, "Hi & bye\nOne two\nCafé ✓ &unknown;");
        assert_eq!(readable("<p>open <b"), "open");
        assert_eq!(readable("é<script>é"), "é");
    }
    #[test]
    fn weather_report() {
        let v = serde_json::json!({"current":{"temperature_2m":21.4,"apparent_temperature":22,"relative_humidity_2m":60,"wind_speed_10m":7,"weather_code":61},"daily":{"time":["2026-12-24"],"weather_code":[95],"temperature_2m_max":[26],"temperature_2m_min":[16],"precipitation_probability_max":[null]}});
        let w = report("Lisbon, Portugal".into(), &v).unwrap();
        assert_eq!((w.text, w.days[0].text, w.days[0].rain), ("Rain", "Thunderstorm", None));
        assert!(w.words().starts_with("Lisbon, Portugal: 21 °C, rain") && report("x".into(), &Value::Null).is_err());
    }
}
