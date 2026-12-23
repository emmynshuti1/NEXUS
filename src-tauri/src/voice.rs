//! Speech recognition. The local engine is whisper.cpp, downloaded once at the user's request. Audio is written to a
//! private temporary file only while it is being transcribed.
use crate::{
    activity, chat, credentials, download,
    error::{Error, Result},
    providers,
    state::AppState,
};
use serde::Serialize;
use serde_json::json;
use std::{
    path::{Path, PathBuf},
    sync::atomic::Ordering::Relaxed,
};
use tauri::{AppHandle, Emitter, Manager};

const ENGINE_URL: &str = "https://github.com/ggml-org/whisper.cpp/releases/download/b5907/whisper-bin-x64.zip";
const ENGINE_SHA: &str = "ecca07b277d943e9b9f4712856a144b857271a6b333104e511e1988e80db582b";
const ENGINE_SIZE: u64 = 9_168_428;

struct Model {
    id: &'static str,
    file: &'static str,
    sha: &'static str,
    size: u64,
}
const MODELS: &[Model] = &[
    Model { id: "tiny", file: "ggml-tiny-q5_1.bin", sha: "818710568da3ca15689e31a743197b520007872ff9576237bda97bd1b469c3d7", size: 32_152_673 },
    Model { id: "base", file: "ggml-base-q5_1.bin", sha: "422f1ae452ade6f30a004d7e5c6a43195e4433bc370bf23fac9cc591f01a8898", size: 59_707_625 },
    Model { id: "small", file: "ggml-small-q5_1.bin", sha: "ae85e4a935d7a567bd102fe55afc16bb595bdb618e11b2fc7591bc08120411bb", size: 190_085_487 },
];

fn model(id: &str) -> &'static Model {
    MODELS.iter().find(|m| m.id == id).unwrap_or(&MODELS[1])
}
fn dir(st: &AppState) -> PathBuf {
    st.data_dir.join("voice")
}
fn find_cli(root: &Path) -> Option<PathBuf> {
    [root.join("whisper-cli.exe"), root.join("Release\\whisper-cli.exe")].into_iter().find(|p| p.is_file())
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub engine: bool,
    pub models: Vec<String>,
    pub download_size: u64,
    pub ready: bool,
}
pub fn status(st: &AppState) -> Status {
    let d = dir(st);
    let engine = find_cli(&d.join("engine")).is_some();
    let models: Vec<String> = MODELS.iter().filter(|m| d.join(m.file).is_file()).map(|m| m.id.to_string()).collect();
    let want = model(&st.cfg().stt_model);
    let have = models.iter().any(|m| m == want.id);
    Status { engine, download_size: if engine { 0 } else { ENGINE_SIZE } + if have { 0 } else { want.size }, ready: engine && have, models }
}

pub async fn install(app: AppHandle) -> Result<()> {
    let st = app.state::<AppState>();
    let cancel = st.begin_job("install-voice");
    let d = dir(&st);
    let m = model(&st.cfg().stt_model);
    let r = async {
        std::fs::create_dir_all(&d)?;
        let base = std::sync::atomic::AtomicU64::new(0);
        let total = status(&st).download_size;
        let emit = |done: u64| {
            let _ = app.emit("install", json!({"model":"voice","phase":"downloading","done":base.load(Relaxed)+done,"total":total,"speed":0,"eta":null}));
        };
        if find_cli(&d.join("engine")).is_none() {
            let z = d.join("engine.zip");
            download::fetch(&st.http, ENGINE_URL, &z, ENGINE_SHA, &cancel, |n, _| emit(n)).await?;
            unzip(&z, &d.join("engine"))?;
            let _ = std::fs::remove_file(&z);
            base.store(ENGINE_SIZE, Relaxed);
        }
        let f = d.join(m.file);
        if !f.is_file() {
            let url = format!("https://huggingface.co/ggerganov/whisper.cpp/resolve/main/{}", m.file);
            download::fetch(&st.http, &url, &f, m.sha, &cancel, |n, _| emit(n)).await?;
        }
        if !status(&st).ready {
            return Err(Error::Other("The speech engine is incomplete.".into()));
        }
        Ok(())
    }
    .await;
    st.end_job("install-voice");
    let _ = app.emit("install", json!({"model":"voice","phase": if r.is_ok() {"done"} else {"ended"},"error": r.as_ref().err().map(|e: &Error| e.to_string())}));
    match &r {
        Ok(()) => activity::info(&app, "nexus", "model", "mic", "Offline speech recognition installed", format!("Whisper {}", m.id)),
        Err(Error::Cancelled) => {}
        Err(e) => activity::error(&app, "nexus", "model", "Speech installation failed", e.to_string()),
    }
    r
}

/// Only the files the engine needs, and only inside the target folder.
fn unzip(z: &Path, to: &Path) -> Result<()> {
    let bad = |_| Error::Other("The speech engine archive is damaged.".into());
    let mut a = zip::ZipArchive::new(std::fs::File::open(z)?).map_err(bad)?;
    std::fs::create_dir_all(to)?;
    for i in 0..a.len() {
        let mut f = a.by_index(i).map_err(bad)?;
        let Some(name) = f.enclosed_name().and_then(|n| n.file_name().map(|n| n.to_string_lossy().to_string())) else { continue };
        if f.is_file() && (name.ends_with(".dll") || name == "whisper-cli.exe") {
            std::io::copy(&mut f, &mut std::fs::File::create(to.join(name))?)?;
        }
    }
    Ok(())
}

/// 16-bit mono PCM at 16 kHz to a WAV file image.
pub fn wav(pcm: &[u8]) -> Vec<u8> {
    let n = pcm.len() as u32;
    let mut o = Vec::with_capacity(pcm.len() + 44);
    o.extend(b"RIFF");
    o.extend((36 + n).to_le_bytes());
    o.extend(b"WAVEfmt ");
    o.extend(16u32.to_le_bytes());
    o.extend(1u16.to_le_bytes());
    o.extend(1u16.to_le_bytes());
    o.extend(16_000u32.to_le_bytes());
    o.extend(32_000u32.to_le_bytes());
    o.extend(2u16.to_le_bytes());
    o.extend(16u16.to_le_bytes());
    o.extend(b"data");
    o.extend(n.to_le_bytes());
    o.extend(pcm);
    o
}

/// Removes the markers whisper prints for silence and noise, such as [BLANK_AUDIO] or (wind blowing).
pub fn clean(s: &str) -> String {
    let mut out = String::new();
    let mut depth = 0;
    for c in s.chars() {
        match c {
            '[' | '(' => depth += 1,
            ']' | ')' if depth > 0 => depth -= 1,
            _ if depth == 0 => out.push(c),
            _ => {}
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub async fn transcribe(app: &AppHandle, pcm: Vec<u8>) -> Result<String> {
    let st = app.state::<AppState>();
    let s = st.cfg();
    if pcm.len() < 6400 {
        return Err(Error::invalid("That recording was too short."));
    }
    if pcm.len() > 32_000 * 600 {
        return Err(Error::invalid("Recordings can be up to ten minutes long."));
    }
    let w = wav(&pcm);
    let text = if s.stt_engine == "openai" { cloud(&st, w).await? } else { local(&st, &s.stt_model, &s.stt_language, w).await? };
    let t = clean(&text);
    if t.is_empty() { Err(Error::invalid("No speech was recognised.")) } else { Ok(t) }
}

async fn local(st: &AppState, m: &str, lang: &str, w: Vec<u8>) -> Result<String> {
    let d = dir(st);
    let (Some(exe), true) = (find_cli(&d.join("engine")), d.join(model(m).file).is_file()) else {
        return Err(Error::provider("voice_missing", "Offline speech recognition is not installed yet."));
    };
    struct Temp(PathBuf);
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
        }
    }
    let f = Temp(d.join(format!("rec-{}.wav", st.id())));
    tokio::fs::write(&f.0, w).await?;
    let lang = if lang.len() == 2 && lang.chars().all(|c| c.is_ascii_lowercase()) { lang } else { "auto" };
    let threads = std::thread::available_parallelism().map_or(4, |n| (n.get() / 2).clamp(2, 8)).to_string();
    let run = tokio::process::Command::new(&exe)
        .current_dir(exe.parent().unwrap_or(&d))
        .arg("-m")
        .arg(d.join(model(m).file))
        .arg("-f")
        .arg(&f.0)
        .args(["-l", lang, "-t", &threads, "-nt", "-np"])
        .creation_flags(crate::local::NO_WINDOW)
        .kill_on_drop(true)
        .output();
    let o = tokio::time::timeout(std::time::Duration::from_secs(180), run).await.map_err(|_| Error::provider("timeout", "Speech recognition took too long."))??;
    if !o.status.success() {
        return Err(Error::Other("The speech engine could not process that recording.".into()));
    }
    Ok(String::from_utf8_lossy(&o.stdout).to_string())
}

async fn cloud(st: &AppState, w: Vec<u8>) -> Result<String> {
    if st.cfg().local_only {
        return Err(Error::Denied("Local-only mode is on, so online speech recognition is blocked.".into()));
    }
    let cfg = chat::provider_configs(st)?.into_iter().find(|c| c.kind == "openai").ok_or_else(|| Error::invalid("Add OpenAI in Settings, AI Providers first."))?;
    let key = credentials::get(&cfg.id)?.ok_or_else(|| Error::provider("auth", "Add your OpenAI key in Settings first."))?;
    let list = providers::get_json(st.http.get(format!("{}/models", cfg.base_url)).bearer_auth(&key)).await?;
    let m = pick_stt(&list);
    let form = reqwest::multipart::Form::new()
        .text("model", m)
        .part("file", reqwest::multipart::Part::bytes(w).file_name("speech.wav").mime_str("audio/wav").map_err(Error::from)?);
    let r = st.http.post(format!("{}/audio/transcriptions", cfg.base_url)).bearer_auth(&key).multipart(form).send().await?;
    let status = r.status();
    let t = r.text().await?;
    if !status.is_success() {
        return Err(providers::http_error(status.as_u16(), &t));
    }
    Ok(serde_json::from_str::<serde_json::Value>(&t)?["text"].as_str().unwrap_or("").to_string())
}

/// Newest transcription model the account offers.
fn pick_stt(list: &serde_json::Value) -> String {
    list["data"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|m| Some((m["created"].as_i64().unwrap_or(0), m["id"].as_str()?)))
        .filter(|(_, id)| id.contains("transcribe") && !id.contains("diarize") && !id.contains("realtime"))
        .max()
        .map_or_else(|| "whisper-1".into(), |m| m.1.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wav_header() {
        let w = wav(&[0; 100]);
        assert_eq!((w.len(), &w[0..4], u32::from_le_bytes(w[40..44].try_into().unwrap())), (144, &b"RIFF"[..], 100));
    }
    #[test]
    fn noise_markers_are_removed() {
        assert_eq!(clean(" [BLANK_AUDIO] \n"), "");
        assert_eq!(clean(" Hello (wind) there.\n"), "Hello there.");
        assert_eq!(clean("a) b"), "a) b");
    }
    #[test]
    fn transcription_model_choice() {
        assert_eq!(pick_stt(&json!({"data":[{"id":"a-transcribe","created":1},{"id":"b-transcribe","created":2},{"id":"c-transcribe-diarize","created":3}]})), "b-transcribe");
        assert_eq!(pick_stt(&json!({})), "whisper-1");
    }
}
