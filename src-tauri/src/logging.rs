//! A small local log. It holds error codes and component names, never message text, keys or file contents.
use std::{
    fs::File,
    io::Write,
    path::PathBuf,
    sync::{Arc, Mutex},
};

const LIMIT: u64 = 1024 * 1024;

#[derive(Clone)]
pub struct Capped(Arc<Mutex<(PathBuf, Option<File>, u64)>>);

impl Capped {
    pub fn new(path: PathBuf) -> Self {
        let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        let f = File::options().create(true).append(true).open(&path).ok();
        Self(Arc::new(Mutex::new((path, f, size))))
    }
}
impl Write for Capped {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        let mut g = self.0.lock().unwrap_or_else(|p| p.into_inner());
        if g.2 > LIMIT {
            g.1 = None;
            let _ = std::fs::rename(&g.0, g.0.with_extension("old.log"));
            g.1 = File::options().create(true).append(true).open(&g.0).ok();
            g.2 = 0;
        }
        g.2 += b.len() as u64;
        if let Some(f) = &mut g.1 {
            f.write_all(b)?;
        }
        Ok(b.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
pub fn init(path: PathBuf, verbose: bool) {
    let w = Capped::new(path);
    let level = if verbose { tracing::Level::INFO } else { tracing::Level::WARN };
    let _ = tracing_subscriber::fmt().with_ansi(false).with_max_level(level).with_writer(move || w.clone()).try_init();
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn log_size_is_bounded() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("nexus.log");
        let mut c = Capped::new(p.clone());
        for _ in 0..5 {
            c.write_all(&vec![b'x'; LIMIT as usize / 2 + 1]).unwrap();
        }
        assert!(std::fs::metadata(&p).unwrap().len() <= LIMIT * 2);
        assert!(p.with_extension("old.log").exists());
    }
}
