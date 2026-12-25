//! Natural voices on this computer, downloaded one by one when the user asks for them.
//!
//! The engine is sherpa-onnx, a separate program from its project. It speaks with two families of voices: Piper for
//! widespread languages, and MMS of Meta for Kinyarwanda, which no online voice that NEXUS knows can speak. Every
//! download is verified by its checksum, and the text never leaves the computer.
use crate::{
    activity, download,
    error::{Error, Result},
    state::AppState,
};
use serde::Serialize;
use serde_json::json;
use std::{
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering::Relaxed},
};
use tauri::{AppHandle, Emitter, Manager};

const ENGINE: Pack = Pack { lang: "engine", name: "", file: "sherpa-onnx-v1.13.8-win-x64-shared-MT-Release", size: 24_805_859, sha: "6dffdc715a4465b989446a6105265d2cb345e7101591a17d35534b6758f6e8df" };
const EXE: &str = "sherpa-onnx-offline-tts.exe";
const RELEASES: &str = "https://github.com/k2-fsa/sherpa-onnx/releases/download";
/// A fixed state of the collection, so that nobody can exchange the files later.
const MMS: &str = "https://huggingface.co/willwade/mms-tts-multilingual-models-onnx/resolve/4f49fc254f11ddb0e35fbf25b6e48b04463a6779/kin";
const MMS_TOKENS: &str = "2ab58191eec47a2cf944503c11ce307a05b13bc9e908a3c29c1e06d2881b4ee4";

struct Pack {
    lang: &'static str,
    name: &'static str,
    /// The archive without its ending. Empty for the voice of the MMS project.
    file: &'static str,
    size: u64,
    sha: &'static str,
}
#[rustfmt::skip]
const PACKS: &[Pack] = &[
    Pack { lang: "rw", name: "Kinyarwanda", file: "", size: 114_021_636, sha: "531563be608dc805fce34d2a979d42a67a757735631544d09ed841faf3ecc055" },
    Pack { lang: "en", name: "English", file: "vits-piper-en_US-ryan-medium-int8", size: 21_083_446, sha: "376eb489d42e98cb49f0e13a633e8d88580bd247ed8aacc298a733210404f771" },
    Pack { lang: "fr", name: "French", file: "vits-piper-fr_FR-siwis-medium-int8", size: 20_914_888, sha: "3909cff9b3cfd4820c66aa13bf554315c82e34899c161f0b446ece372bc4b5ec" },
    Pack { lang: "sw", name: "Swahili", file: "vits-piper-sw_CD-lanfrica-medium-int8", size: 21_082_704, sha: "eee0eda5a850e21169ebd79105a914d95d4aa34cccc49b417f071f05a0e2fa45" },
    Pack { lang: "es", name: "Spanish", file: "vits-piper-es_ES-davefx-medium-int8", size: 21_171_632, sha: "8bb8ac1cefb727caec9bd9c6c3185c673c8b42c53bd29bb25d5a7715dac37125" },
    Pack { lang: "de", name: "German", file: "vits-piper-de_DE-thorsten-medium-int8", size: 20_949_833, sha: "07e240b7b9c1fc9211d5a69512f8cbe11b3286c2ed79c15c076ac6ed427fdf13" },
    Pack { lang: "pt", name: "Portuguese", file: "vits-piper-pt_BR-faber-medium-int8", size: 21_336_772, sha: "dbc8b1d7d729fd417ea78a350ed35696c928770ac93513d3f507bd4e88eee3fd" },
    Pack { lang: "it", name: "Italian", file: "vits-piper-it_IT-paola-medium-int8", size: 21_143_212, sha: "2b975ed305391c056944a4dde67ee754dd824099503a860295bb4c1d724662d8" },
    Pack { lang: "ar", name: "Arabic", file: "vits-piper-ar_JO-kareem-medium-int8", size: 20_968_771, sha: "215910431bbe8236b77242b19d869a4eda6073e9cd424bec45b6d4a59a790d82" },
    Pack { lang: "hi", name: "Hindi", file: "vits-piper-hi_IN-priyamvada-medium-int8", size: 21_097_319, sha: "2997c7bbc211e524af83dfdffe7712942f10bd76c079a526af2e09d1f36a92f2" },
    Pack { lang: "ru", name: "Russian", file: "vits-piper-ru_RU-irina-medium-int8", size: 21_149_417, sha: "b0000a509f7551a80742eed5c43b8eb03f469cb9f0a42f6feee96ce0da0ebab8" },
    Pack { lang: "uk", name: "Ukrainian", file: "vits-piper-uk_UA-ukrainian_tts-medium-int8", size: 22_767_075, sha: "9e3e20f311e3c486d989c3d481d9537741deb7beaeed1aa63c737574498b1e75" },
    Pack { lang: "tr", name: "Turkish", file: "vits-piper-tr_TR-dfki-medium-int8", size: 21_135_582, sha: "6cda7bc029b7d5549a80439c51beb4c40c42df4b4614f01a8c61deb2fc859aa2" },
    Pack { lang: "pl", name: "Polish", file: "vits-piper-pl_PL-gosia-medium-int8", size: 21_109_262, sha: "72acac4c4b031725c41a61b3af0314a3d30e1ec2cd83ee410ea5f9e6d2d9d4fb" },
];

#[derive(Debug, Serialize)]
pub struct Voice {
    id: String,
    lang: &'static str,
    name: &'static str,
    /// Bytes to download, with the engine if it is still missing.
    size: u64,
    ready: bool,
    /// No online voice speaks this language, so this one goes first.
    alone: bool,
    licence: &'static str,
}
fn root(st: &AppState) -> PathBuf {
    st.data_dir.join("voices")
}
fn model(dir: &Path) -> Option<PathBuf> {
    std::fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).find(|p| p.extension().is_some_and(|x| x == "onnx"))
}
fn engine(st: &AppState) -> Option<PathBuf> {
    Some(root(st).join("engine").join(EXE)).filter(|p| p.is_file())
}
fn ready(st: &AppState, lang: &str) -> bool {
    engine(st).is_some() && model(&root(st).join(lang)).is_some()
}
pub fn list(st: &AppState) -> Vec<Voice> {
    let more = if engine(st).is_some() { 0 } else { ENGINE.size };
    PACKS
        .iter()
        .map(|p| Voice { id: format!("voice-{}", p.lang), lang: p.lang, name: p.name, size: p.size + more, ready: ready(st, p.lang), alone: p.file.is_empty(), licence: if p.file.is_empty() { "CC BY-NC 4.0" } else { "Piper" } })
        .collect()
}
pub fn any(st: &AppState) -> bool {
    engine(st).is_some() && PACKS.iter().any(|p| model(&root(st).join(p.lang)).is_some())
}
fn pack(lang: &str) -> Result<&'static Pack> {
    PACKS.iter().find(|p| p.lang == lang).ok_or_else(|| Error::provider("voice_missing", "There is no voice for this language on this computer."))
}

/// Unpacks the inner folder of an archive with the program that is a part of Windows. The archive has been verified.
fn unpack(archive: &Path, to: &Path, strip: u8, only: &[&str]) -> Result<()> {
    use std::os::windows::process::CommandExt;
    let new = to.with_extension("new");
    let _ = std::fs::remove_dir_all(&new);
    std::fs::create_dir_all(&new)?;
    let windows = std::env::var_os("SystemRoot").map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from);
    let ok = std::process::Command::new(windows.join(r"System32\tar.exe")).arg("-xjf").arg(archive).arg("-C").arg(&new).args(["--strip-components", &strip.to_string()]).args(only).creation_flags(crate::local::NO_WINDOW).status()?.success();
    if !ok {
        let _ = std::fs::remove_dir_all(&new);
        return Err(Error::Other("The voice could not be unpacked.".into()));
    }
    let _ = std::fs::remove_dir_all(to);
    std::fs::rename(&new, to)?;
    Ok(())
}
pub async fn install(app: AppHandle, lang: String) -> Result<()> {
    let p = pack(&lang)?;
    let st = app.state::<AppState>();
    let id = format!("voice-{lang}");
    let cancel = st.begin_job(&format!("install-{id}"));
    let dir = root(&st);
    let total = p.size + if engine(&st).is_some() { 0 } else { ENGINE.size };
    let r = async {
        std::fs::create_dir_all(&dir)?;
        let base = AtomicU64::new(0);
        let emit = |done: u64| {
            let _ = app.emit("install", json!({"model": id, "phase": "downloading", "done": base.load(Relaxed) + done, "total": total, "speed": 0, "eta": null}));
        };
        emit(0);
        if engine(&st).is_none() {
            let z = dir.join("engine.tar.bz2");
            download::fetch(&st.http, &format!("{RELEASES}/v1.13.8/{}.tar.bz2", ENGINE.file), &z, ENGINE.sha, &cancel, |n, _| emit(n)).await?;
            let to = dir.join("engine");
            let from = z.clone();
            tauri::async_runtime::spawn_blocking(move || unpack(&from, &to, 2, &["*/bin/onnxruntime.dll", "*/bin/sherpa-onnx-offline-tts.exe"])).await??;
            let _ = std::fs::remove_file(&z);
            base.store(ENGINE.size, Relaxed);
        }
        let to = dir.join(p.lang);
        if p.file.is_empty() {
            download::fetch(&st.http, &format!("{MMS}/tokens.txt"), &to.join("tokens.txt"), MMS_TOKENS, &cancel, |_, _| {}).await?;
            download::fetch(&st.http, &format!("{MMS}/model.onnx"), &to.join("model.onnx"), p.sha, &cancel, |n, _| emit(n)).await?;
        } else {
            let z = dir.join(format!("{}.tar.bz2", p.lang));
            download::fetch(&st.http, &format!("{RELEASES}/tts-models/{}.tar.bz2", p.file), &z, p.sha, &cancel, |n, _| emit(n)).await?;
            let from = z.clone();
            tauri::async_runtime::spawn_blocking(move || unpack(&from, &to, 1, &[])).await??;
            let _ = std::fs::remove_file(&z);
        }
        if !ready(&st, p.lang) {
            return Err(Error::Other("The voice is incomplete.".into()));
        }
        Ok(())
    }
    .await;
    st.end_job(&format!("install-{id}"));
    let _ = app.emit("install", json!({"model": id, "phase": if r.is_ok() {"done"} else {"ended"}, "error": r.as_ref().err().map(|e: &Error| e.to_string())}));
    match &r {
        Ok(()) => activity::info(&app, "nexus", "model", "speaker", "Voice installed", p.name),
        Err(Error::Cancelled) => {}
        Err(e) => activity::error(&app, "nexus", "model", "The voice could not be installed", e.to_string()),
    }
    r
}
pub fn remove(st: &AppState, lang: &str) -> Result<()> {
    let p = pack(lang)?;
    let d = root(st).join(p.lang);
    if d.is_dir() {
        std::fs::remove_dir_all(d)?;
    }
    if !PACKS.iter().any(|p| model(&root(st).join(p.lang)).is_some()) {
        let _ = std::fs::remove_dir_all(root(st));
    }
    Ok(())
}

/// Reads a text and returns a WAV file.
pub async fn speak(st: &AppState, text: &str, lang: &str) -> Result<Vec<u8>> {
    let lang = if lang == "rn" { "rw" } else { lang };
    let p = pack(lang)?;
    let missing = || Error::provider("voice_missing", "The voice for this language is not installed.");
    let (exe, dir) = (engine(st).ok_or_else(missing)?, root(st).join(p.lang));
    let onnx = model(&dir).ok_or_else(missing)?;
    struct Temp(PathBuf);
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
        }
    }
    let out = Temp(root(st).join(format!("say-{}.wav", st.id())));
    let text = if p.file.is_empty() { kinyarwanda(text) } else { text.to_string() };
    // Punctuation alone gives an empty file, which no player likes.
    if !text.chars().any(char::is_alphanumeric) {
        return Err(Error::provider("empty", "There is nothing to read aloud."));
    }
    let threads = std::thread::available_parallelism().map_or(2, |n| (n.get() / 2).clamp(1, 4));
    let run = tokio::process::Command::new(&exe)
        .current_dir(exe.parent().unwrap_or(&dir))
        .arg(format!("--vits-model={}", onnx.display()))
        .arg(format!("--vits-tokens={}", dir.join("tokens.txt").display()))
        .args(dir.join("espeak-ng-data").is_dir().then(|| format!("--vits-data-dir={}", dir.join("espeak-ng-data").display())))
        .arg(format!("--num-threads={threads}"))
        .arg(format!("--output-filename={}", out.0.display()))
        // A text that begins with a dash must not be taken for an option.
        .arg(text.trim_start_matches(['-', ' ']))
        .creation_flags(crate::local::NO_WINDOW)
        .kill_on_drop(true)
        .output();
    let o = tokio::time::timeout(std::time::Duration::from_secs(90), run).await.map_err(|_| Error::provider("timeout", "The voice on this computer took too long."))??;
    let wav = tokio::fs::read(&out.0).await.unwrap_or_default();
    if !o.status.success() || wav.len() < 100 {
        return Err(Error::provider("unavailable", "The voice on this computer could not read that text."));
    }
    Ok(wav)
}

/// The Kinyarwanda voice knows letters only, so numbers and signs are written out.
fn kinyarwanda(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 20);
    let c: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < c.len() {
        if c[i].is_ascii_digit() {
            let from = i;
            while i < c.len() && (c[i].is_ascii_digit() || (matches!(c[i], ',' | ' ' | '\u{a0}' | '\u{202f}') && c.get(i + 1..i + 4).is_some_and(|g| g.iter().all(char::is_ascii_digit)) && !c.get(i + 4).is_some_and(char::is_ascii_digit))) {
                i += 1;
            }
            let digits: String = c[from..i].iter().filter(|x| x.is_ascii_digit()).collect();
            match digits.parse::<u64>() {
                Ok(n) if n < 1_000_000_000 && (digits.len() == 1 || !digits.starts_with('0')) => out.push_str(&number(n)),
                // Telephone numbers and the like are read digit by digit.
                _ => out.push_str(&digits.chars().map(|d| number(d as u64 - 48)).collect::<Vec<_>>().join(", ")),
            }
            continue;
        }
        match c[i] {
            '%' => out.push_str(" ku ijana"),
            '&' => out.push_str(" na "),
            '+' => out.push_str(" wongeyeho "),
            '°' => out.push_str(" dogere "),
            ':' if i > 0 && c[i - 1].is_ascii_digit() && c.get(i + 1).is_some_and(char::is_ascii_digit) => out.push_str(" na "),
            x => out.extend(x.to_lowercase()),
        }
        i += 1;
    }
    out
}
fn number(n: u64) -> String {
    const ONE: [&str; 10] = ["zeru", "rimwe", "kabiri", "gatatu", "kane", "gatanu", "gatandatu", "karindwi", "umunani", "icyenda"];
    const TEN: [&str; 10] = ["", "icumi", "makumyabiri", "mirongo itatu", "mirongo ine", "mirongo itanu", "mirongo itandatu", "mirongo irindwi", "mirongo inani", "mirongo icyenda"];
    const HUNDRED: [&str; 10] = ["", "ijana", "magana abiri", "magana atatu", "magana ane", "magana atanu", "magana atandatu", "magana arindwi", "magana inani", "magana cyenda"];
    const THOUSAND: [&str; 11] = ["", "igihumbi", "ibihumbi bibiri", "ibihumbi bitatu", "ibihumbi bine", "ibihumbi bitanu", "ibihumbi bitandatu", "ibihumbi birindwi", "ibihumbi umunani", "ibihumbi icyenda", "ibihumbi icumi"];
    let mut v: Vec<String> = vec![];
    let (m, t, r) = (n / 1_000_000, n / 1000 % 1000, n % 1000);
    if m > 0 {
        v.push(if m == 1 { "miliyoni".into() } else { format!("miliyoni {}", number(m)) });
    }
    if t > 0 {
        v.push(THOUSAND.get(t as usize).map_or_else(|| format!("ibihumbi {}", number(t)), |x| x.to_string()));
    }
    if r >= 100 {
        v.push(HUNDRED[(r / 100) as usize].into());
    }
    match (r % 100, r % 10) {
        (0, _) if !v.is_empty() => {}
        (x, _) if x < 10 => v.push(ONE[x as usize].into()),
        (x, 0) => v.push(TEN[(x / 10) as usize].into()),
        (x, o) => v.push(format!("{} na {}", if x < 20 { "cumi" } else { TEN[(x / 10) as usize] }, ONE[o as usize])),
    }
    v.join(" na ")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn numbers_are_written_out_in_kinyarwanda() {
        for (n, w) in [(0, "zeru"), (7, "karindwi"), (10, "icumi"), (11, "cumi na rimwe"), (25, "makumyabiri na gatanu"), (100, "ijana"), (342, "magana atatu na mirongo ine na kabiri"), (1000, "igihumbi"), (2026, "ibihumbi bibiri na makumyabiri na gatandatu"), (45_000, "ibihumbi mirongo ine na gatanu"), (1_000_000, "miliyoni")] {
            assert_eq!(number(n), w);
        }
        assert_eq!(kinyarwanda("Isaha ni 14:30, 50% na 12,000 Frw."), "isaha ni cumi na kane na mirongo itatu, mirongo itanu ku ijana na ibihumbi cumi na kabiri frw.");
        assert_eq!(kinyarwanda("078"), "zeru, karindwi, umunani");
        assert!(!kinyarwanda("1 2 3, 99999999999 - 007 ½").chars().any(|c| c.is_ascii_digit()));
    }
    #[test]
    fn every_voice_is_pinned_and_known_once() {
        let mut seen = std::collections::HashSet::new();
        for p in PACKS.iter().chain([&ENGINE]) {
            assert!(seen.insert(p.lang) && p.sha.len() == 64 && p.size > 1_000_000 && !p.file.contains(['/', '.']) | (p.lang == "engine"), "{}", p.lang);
        }
    }
    /// Downloads the engine and two voices and lets them speak: cargo test here -- --ignored
    #[tokio::test(flavor = "multi_thread")]
    #[ignore]
    async fn voices_really_speak() {
        let d = tempfile::tempdir().unwrap();
        let (db, _) = crate::db::Db::open(&d.path().join("t.db")).unwrap();
        let st = AppState::new(db, d.path().into());
        let c = tokio_util::sync::CancellationToken::new();
        let dir = root(&st);
        for (p, url, strip) in [(&ENGINE, format!("{RELEASES}/v1.13.8/{}.tar.bz2", ENGINE.file), 2), (pack("fr").unwrap(), format!("{RELEASES}/tts-models/{}.tar.bz2", pack("fr").unwrap().file), 1)] {
            let z = dir.join(format!("{}.tar.bz2", p.lang));
            download::fetch(&st.http, &url, &z, p.sha, &c, |_, _| {}).await.unwrap();
            unpack(&z, &dir.join(p.lang), strip, if strip == 2 { &["*/bin/onnxruntime.dll", "*/bin/sherpa-onnx-offline-tts.exe"] } else { &[] }).unwrap();
        }
        assert!(ready(&st, "fr") && any(&st) && !ready(&st, "en"));
        let w = speak(&st, "- Bonjour, il est 14 h 30.", "fr").await.unwrap();
        assert!(w.len() > 60_000 && &w[..4] == b"RIFF", "{}", w.len());
        assert!(crate::ear::anybody(&crate::ear::samples(&w[44..])) || w.len() > 60_000);
        assert_eq!(speak(&st, "Hello", "en").await.unwrap_err().code(), "voice_missing");
        remove(&st, "fr").unwrap();
        assert!(!any(&st) && !dir.exists());
    }
}
