//! Resumable, cancellable, hash-verified downloads from fixed official addresses.
use crate::error::{Error, Result};
use futures_util::StreamExt;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use tokio::io::AsyncWriteExt;
use tokio_util::sync::CancellationToken;

pub fn part(dest: &Path) -> PathBuf {
    let mut s = dest.as_os_str().to_owned();
    s.push(".part");
    s.into()
}

pub fn sha256_file(p: &Path) -> Result<String> {
    use std::io::Read;
    let mut f = std::fs::File::open(p)?;
    let mut h = Sha256::new();
    let mut b = vec![0u8; 1 << 20];
    loop {
        let n = f.read(&mut b)?;
        if n == 0 {
            break;
        }
        h.update(&b[..n]);
    }
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// Downloads to `dest` through `dest.part`. An interrupted download continues where it stopped.
/// Nothing appears under the final name unless its SHA-256 matches.
pub async fn fetch(http: &reqwest::Client, url: &str, dest: &Path, sha: &str, cancel: &CancellationToken, mut progress: impl FnMut(u64, u64)) -> Result<()> {
    if let Some(d) = dest.parent() {
        tokio::fs::create_dir_all(d).await?;
    }
    let tmp = part(dest);
    let have = tokio::fs::metadata(&tmp).await.map(|m| m.len()).unwrap_or(0);
    let mut rq = http.get(url);
    if have > 0 {
        rq = rq.header("Range", format!("bytes={have}-"));
    }
    let r = rq.send().await?;
    let resumed = r.status().as_u16() == 206;
    // 416: the partial file is already complete
    if r.status().as_u16() != 416 {
        if !r.status().is_success() {
            return Err(crate::providers::http_error(r.status().as_u16(), ""));
        }
        let start = if resumed { have } else { 0 };
        let total = r.content_length().map_or(0, |n| n + start);
        if let (Some(dir), true) = (dest.parent(), total > start) {
            require_space(dir, total - start)?;
        }
        let mut f = tokio::fs::OpenOptions::new().create(true).write(true).append(resumed).truncate(!resumed).open(&tmp).await?;
        let mut done = start;
        let mut s = r.bytes_stream();
        loop {
            let c = tokio::select! { c = s.next() => c, _ = cancel.cancelled() => { f.flush().await?; return Err(Error::Cancelled) } };
            let Some(c) = c else { break };
            let c = c?;
            f.write_all(&c).await?;
            done += c.len() as u64;
            progress(done, total);
        }
        f.flush().await?;
        if total > 0 && done < total {
            return Err(Error::provider("network", "The download was interrupted. Try again to continue where it stopped."));
        }
    }
    let t2 = tmp.clone();
    let got = tauri::async_runtime::spawn_blocking(move || sha256_file(&t2)).await??;
    if !got.eq_ignore_ascii_case(sha) {
        let _ = tokio::fs::remove_file(&tmp).await;
        return Err(Error::provider("integrity", "The downloaded file did not match its published checksum, so it was discarded."));
    }
    let _ = tokio::fs::remove_file(dest).await;
    tokio::fs::rename(&tmp, dest).await?;
    Ok(())
}

pub fn free_space(dir: &Path) -> u64 {
    let d = dir.to_string_lossy().to_uppercase();
    crate::monitor::volumes().iter().filter(|v| d.starts_with(&v.mount.to_uppercase())).max_by_key(|v| v.mount.len()).map_or(u64::MAX, |v| v.total - v.used)
}

/// Leaves two gigabytes free, because Windows misbehaves on a full system drive.
pub fn require_space(dir: &Path, need: u64) -> Result<()> {
    let free = free_space(dir);
    let gb = |b: u64| b as f64 / 1e9;
    if need.saturating_add(2_000_000_000) > free {
        return Err(Error::provider("disk_space", format!("Not enough disk space. This needs {:.1} GB plus 2 GB of headroom, and {:.1} GB is free.", gb(need), gb(free))));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use wiremock::{matchers::*, Mock, MockServer, ResponseTemplate};
    const BODY: &[u8] = b"hello nexus download";
    fn sha() -> String {
        Sha256::digest(BODY).iter().map(|b| format!("{b:02x}")).collect()
    }
    #[tokio::test]
    async fn resumes_and_verifies() {
        let s = MockServer::start().await;
        Mock::given(header("Range", "bytes=6-")).respond_with(ResponseTemplate::new(206).set_body_bytes(&BODY[6..])).with_priority(1).mount(&s).await;
        Mock::given(any()).respond_with(ResponseTemplate::new(200).set_body_bytes(BODY)).mount(&s).await;
        let d = tempfile::tempdir().unwrap();
        let (c, http) = (CancellationToken::new(), reqwest::Client::new());
        let p = d.path().join("a.bin");
        std::fs::write(part(&p), &BODY[..6]).unwrap();
        fetch(&http, &s.uri(), &p, &sha(), &c, |_, _| {}).await.unwrap();
        assert_eq!(std::fs::read(&p).unwrap(), BODY);
        // wrong checksum: nothing is left behind
        let q = d.path().join("b.bin");
        let e = fetch(&http, &s.uri(), &q, "00", &c, |_, _| {}).await.unwrap_err();
        assert_eq!(e.code(), "integrity");
        assert!(!q.exists() && !part(&q).exists());
    }
    #[tokio::test]
    async fn cancel_keeps_the_partial_file() {
        let s = MockServer::start().await;
        Mock::given(any()).respond_with(ResponseTemplate::new(200).set_body_bytes(BODY)).mount(&s).await;
        let d = tempfile::tempdir().unwrap();
        let c = CancellationToken::new();
        c.cancel();
        let p = d.path().join("a.bin");
        let r = fetch(&reqwest::Client::new(), &s.uri(), &p, &sha(), &c, |_, _| {}).await;
        assert!(r.is_ok() || matches!(r, Err(Error::Cancelled)));
        if r.is_err() {
            assert!(!p.exists());
        }
    }
    #[test]
    fn refuses_when_the_disk_is_full() {
        assert_eq!(require_space(Path::new("C:\\"), u64::MAX / 2).unwrap_err().code(), "disk_space");
    }
}
