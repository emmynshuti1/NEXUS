use crate::{
    activity, download,
    error::{Error, Result},
    providers::get_json,
    state::AppState,
};
use semver::Version;
use serde::Serialize;
use serde_json::{json, Value};
use tauri::{AppHandle, Emitter, Manager};

pub const REPO: &str = "emmynshuti1/NEXUS";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Release {
    pub version: String,
    pub name: String,
    pub notes: String,
    pub date: String,
    pub url: String,
    pub prerelease: bool,
    pub installable: bool,
    #[serde(skip)]
    msi: Option<(String, String, u64)>,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Updates {
    pub current: String,
    pub available: Option<Release>,
    pub releases: Vec<Release>,
}

fn parse(v: &Value) -> Vec<Release> {
    let prefix = format!("https://github.com/{REPO}/releases/");
    let mut out: Vec<(Version, Release)> = v
        .as_array()
        .into_iter()
        .flatten()
        .filter(|r| r["draft"] != true)
        .filter_map(|r| {
            let ver = Version::parse(r["tag_name"].as_str()?.trim_start_matches('v')).ok()?;
            let url = r["html_url"].as_str().filter(|u| u.starts_with(&prefix))?.to_string();
            let msi = r["assets"].as_array().into_iter().flatten().find(|a| a["name"].as_str().is_some_and(|n| n.ends_with(".msi"))).and_then(|a| {
                let u = a["browser_download_url"].as_str().filter(|u| u.starts_with(&prefix))?;
                Some((u.to_string(), a["digest"].as_str()?.strip_prefix("sha256:")?.to_string(), a["size"].as_u64()?))
            });
            Some((
                ver.clone(),
                Release {
                    version: ver.to_string(),
                    name: r["name"].as_str().unwrap_or("").into(),
                    notes: r["body"].as_str().unwrap_or("").chars().take(20_000).collect(),
                    date: r["published_at"].as_str().unwrap_or("").into(),
                    url,
                    prerelease: r["prerelease"] == true || !ver.pre.is_empty(),
                    installable: msi.is_some(),
                    msi,
                },
            ))
        })
        .collect();
    out.sort_by(|a, b| b.0.cmp(&a.0));
    out.into_iter().map(|x| x.1).collect()
}

fn newer(list: &[Release], current: &str, pre: bool) -> Option<Release> {
    let cur = Version::parse(current).ok()?;
    list.iter().find(|r| (pre || !r.prerelease) && Version::parse(&r.version).is_ok_and(|v| v > cur)).cloned()
}

pub async fn check(st: &AppState) -> Result<Updates> {
    let v = get_json(st.http.get(format!("https://api.github.com/repos/{REPO}/releases?per_page=20")).header("Accept", "application/vnd.github+json")).await?;
    let releases = parse(&v);
    let current = env!("CARGO_PKG_VERSION").to_string();
    Ok(Updates { available: newer(&releases, &current, st.cfg().update_prereleases), current, releases })
}

/// Downloads the installer, checks it against the hash GitHub publishes, and hands it to Windows Installer.
pub async fn install(app: AppHandle) -> Result<()> {
    let st = app.state::<AppState>();
    let r = check(&st).await?.available.ok_or_else(|| Error::invalid("NEXUS is up to date."))?;
    let (url, sha, _) = r.msi.ok_or_else(|| Error::invalid("This release has no installer. Open the release page instead."))?;
    let cancel = st.begin_job("install-update");
    let dest = st.data_dir.join(format!("downloads\\NEXUS-{}.msi", r.version));
    let res = download::fetch(&st.http, &url, &dest, &sha, &cancel, |d, t| {
        let _ = app.emit("install", json!({"model":"update","phase":"downloading","done":d,"total":t,"speed":0,"eta":null}));
    })
    .await;
    st.end_job("install-update");
    let _ = app.emit("install", json!({"model":"update","phase": if res.is_ok() {"done"} else {"ended"},"error": res.as_ref().err().map(|e| e.to_string())}));
    res?;
    activity::info(&app, "nexus", "update", "download", "Update downloaded", format!("NEXUS {}", r.version));
    std::process::Command::new("msiexec").arg("/i").arg(&dest).spawn()?;
    app.exit(0);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn rel(tag: &str, pre: bool) -> Value {
        json!({"tag_name":tag,"prerelease":pre,"draft":false,"html_url":format!("https://github.com/{REPO}/releases/tag/{tag}"),"assets":[{"name":"N.msi","size":1,"digest":"sha256:ab","browser_download_url":format!("https://github.com/{REPO}/releases/download/{tag}/N.msi")}]})
    }
    #[test]
    fn versions_compare_semantically() {
        let l = parse(&json!([rel("v1.9.0", false), rel("v1.10.0", false), rel("v2.0.0-beta.1", true), rel("nightly", false)]));
        assert_eq!(l.len(), 3);
        assert_eq!(newer(&l, "1.9.0", false).unwrap().version, "1.10.0");
        assert_eq!(newer(&l, "1.9.0", true).unwrap().version, "2.0.0-beta.1");
        assert!(newer(&l, "1.10.0", false).is_none());
    }
    #[test]
    fn foreign_download_addresses_are_ignored() {
        let mut r = rel("v9.0.0", false);
        r["assets"][0]["browser_download_url"] = json!("https://evil.example/N.msi");
        assert!(!parse(&json!([r]))[0].installable);
    }
}
