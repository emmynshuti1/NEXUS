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

/// An installer that has been downloaded and matched against the hash GitHub publishes.
#[derive(Debug, Clone)]
pub struct Ready {
    pub version: String,
    path: std::path::PathBuf,
    sha: String,
}

/// Only the installed edition can replace itself. The Store replaces the edition it delivered. The portable edition and development builds point to the download page.
pub fn installable() -> bool {
    if crate::package::from_store() {
        return false;
    }
    let dir = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
        .open_subkey(r"Software\emmynshuti1\NEXUS Command Center")
        .and_then(|k| k.get_value::<String, _>("InstallDir"));
    let (Ok(dir), Ok(exe)) = (dir, std::env::current_exe()) else { return false };
    exe.parent().is_some_and(|p| std::path::Path::new(&dir).canonicalize().is_ok_and(|a| p.canonicalize().is_ok_and(|b| a == b)))
}

pub fn ready(st: &AppState) -> Option<Ready> {
    st.update.lock().unwrap_or_else(|p| p.into_inner()).clone()
}

/// Downloads the newest installer and keeps it for later. Does nothing if that has already happened.
pub async fn prepare(app: &AppHandle) -> Result<Ready> {
    let st = app.state::<AppState>();
    let r = check(&st).await?.available.ok_or_else(|| Error::invalid("NEXUS is up to date."))?;
    if let Some(x) = ready(&st).filter(|x| x.version == r.version) {
        return Ok(x);
    }
    if !installable() {
        return Err(Error::invalid("This edition of NEXUS does not update itself. Open the release page instead."));
    }
    let (url, sha, _) = r.msi.ok_or_else(|| Error::invalid("This release has no installer. Open the release page instead."))?;
    let cancel = st.begin_job("install-update");
    let path = st.data_dir.join(format!("downloads\\NEXUS-{}.msi", r.version));
    let have = { let (p, s) = (path.clone(), sha.clone()); tauri::async_runtime::spawn_blocking(move || download::sha256_file(&p).is_ok_and(|h| h.eq_ignore_ascii_case(&s))).await? };
    let res = if have {
        Ok(())
    } else {
        download::fetch(&st.http, &url, &path, &sha, &cancel, |d, t| {
            let _ = app.emit("install", json!({"model":"update","phase":"downloading","done":d,"total":t,"speed":0,"eta":null}));
        })
        .await
    };
    st.end_job("install-update");
    let _ = app.emit("install", json!({"model":"update","phase": if res.is_ok() {"done"} else {"ended"},"error": res.as_ref().err().map(|e| e.to_string())}));
    res?;
    let x = Ready { version: r.version.clone(), path, sha };
    *st.update.lock().unwrap_or_else(|p| p.into_inner()) = Some(x.clone());
    activity::info(app, "nexus", "update", "download", "Update downloaded", format!("NEXUS {}", r.version));
    app.emit("update-ready", &r.version)?;
    Ok(x)
}

/// Hands the installer to Windows Installer. The file is checked once more, because time has passed since the download.
fn launch(x: &Ready, restart: bool) -> Result<()> {
    if !download::sha256_file(&x.path)?.eq_ignore_ascii_case(&x.sha) {
        return Err(Error::provider("integrity", "The downloaded update was changed on disk, so it was not installed."));
    }
    let exe = std::path::PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into())).join("System32\\msiexec.exe");
    let mut c = std::process::Command::new(exe);
    c.arg("/i").arg(&x.path).arg(if restart { "/passive" } else { "/qn" }).arg("REBOOT=ReallySuppress");
    if restart {
        c.arg("AUTOLAUNCH=1");
    }
    c.spawn()?;
    Ok(())
}
pub async fn install(app: AppHandle) -> Result<()> {
    let x = prepare(&app).await?;
    launch(&x, true)?;
    app.exit(0);
    Ok(())
}

/// Called while NEXUS closes. An update that failed twice is left for the user to start.
pub fn install_on_exit(st: &AppState) {
    let Some(x) = ready(st).filter(|_| st.cfg().update_mode == "auto") else { return };
    let tries = st.db.get_setting("updateTries").ok().flatten().and_then(|s| s.strip_prefix(&format!("{}:", x.version)).and_then(|n| n.parse::<u32>().ok())).unwrap_or(0);
    if tries < 2 && st.db.set_setting("updateTries", &format!("{}:{}", x.version, tries + 1)).is_ok() {
        if let Err(e) = launch(&x, false) {
            tracing::warn!("update: {}", e.code());
        }
    }
}

/// Looks for a new version and, if the user wants that, downloads it without disturbing anything.
pub async fn background(app: &AppHandle) {
    let st = app.state::<AppState>();
    if crate::package::from_store() || !st.cfg().update_check || ready(&st).is_some() {
        return;
    }
    let Ok(u) = check(&st).await else { return };
    let Some(a) = u.available else { return };
    let known = st.db.get_setting("updateSeen").ok().flatten().is_some_and(|v| v == a.version);
    if !known {
        let _ = st.db.set_setting("updateSeen", &a.version);
        activity::info(app, "nexus", "update", "download", "Update available", format!("NEXUS {}", a.version));
    }
    let _ = app.emit("update-available", &a);
    if st.cfg().update_mode == "auto" && a.installable && installable() {
        if let Err(e) = prepare(app).await {
            tracing::warn!("update: {}", e.code());
        }
    }
}

/// Installers of versions that are already running are no longer needed.
pub fn tidy(st: &AppState) {
    let Ok(cur) = Version::parse(env!("CARGO_PKG_VERSION")) else { return };
    for e in std::fs::read_dir(st.data_dir.join("downloads")).into_iter().flatten().flatten() {
        let n = e.file_name().to_string_lossy().to_string();
        let v = n.strip_prefix("NEXUS-").and_then(|n| n.strip_suffix(".msi").or(n.strip_suffix(".msi.part"))).and_then(|v| Version::parse(v).ok());
        if v.is_some_and(|v| v <= cur) {
            let _ = std::fs::remove_file(e.path());
        }
    }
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
    #[test]
    fn a_changed_installer_is_refused() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("NEXUS-9.0.0.msi");
        std::fs::write(&p, "tampered").unwrap();
        assert_eq!(launch(&Ready { version: "9.0.0".into(), path: p, sha: "00".into() }, false).unwrap_err().code(), "integrity");
    }
    #[test]
    fn old_installers_are_removed_and_others_kept() {
        let d = tempfile::tempdir().unwrap();
        let st = AppState::new(crate::db::Db::open(&d.path().join("t.db")).unwrap().0, d.path().into());
        let dl = d.path().join("downloads");
        std::fs::create_dir(&dl).unwrap();
        for n in ["NEXUS-0.0.1.msi", "NEXUS-999.0.0.msi", "OllamaSetup.exe"] {
            std::fs::write(dl.join(n), "x").unwrap();
        }
        tidy(&st);
        assert!(!dl.join("NEXUS-0.0.1.msi").exists() && dl.join("NEXUS-999.0.0.msi").exists() && dl.join("OllamaSetup.exe").exists());
        assert!(!installable());
    }
}
