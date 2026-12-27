//! The edition from the Microsoft Store. The program is the same file. Windows tells it that it belongs to a package.
//!
//! Inside a package three things differ: the Store brings new versions, Windows redirects what is written to the
//! registry and to AppData, and starting with Windows is a task the package declares (`store/AppxManifest.xml`).
use crate::error::{Error, Result};
use std::{path::PathBuf, sync::OnceLock};
use windows::{
    core::{HSTRING, PWSTR},
    ApplicationModel::{StartupTask, StartupTaskState},
    Win32::{Foundation::ERROR_SUCCESS, Storage::Packaging::Appx::GetCurrentPackageFamilyName},
};

/// Names of the start tasks in the manifest.
pub const START: &str = "NexusStart";
pub const SHORTCUTS: &str = "NexusShortcuts";
/// How the package starts NEXUS together with Windows. The settings then decide whether a window appears.
pub const STARTUP: &str = "--startup";

fn family() -> Option<&'static str> {
    static F: OnceLock<Option<String>> = OnceLock::new();
    F.get_or_init(|| {
        let mut b = [0u16; 128];
        let mut n = b.len() as u32;
        let r = unsafe { GetCurrentPackageFamilyName(&mut n, Some(PWSTR(b.as_mut_ptr()))) };
        (r == ERROR_SUCCESS && n > 1).then(|| String::from_utf16_lossy(&b[..n as usize - 1]))
    })
    .as_deref()
}
pub fn from_store() -> bool {
    family().is_some()
}

/// The folder Windows keeps for the package. Its path is real, so other programs can open what lies in it.
pub fn data_dir() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("Packages").join(family()?).join("LocalState"))
}

/// Turns a start task on or off. The user's own choice in Windows is never overruled.
pub fn set_startup(task: &'static str, on: bool) -> Result<()> {
    // Waiting for Windows is not allowed on the thread of the windows.
    std::thread::spawn(move || -> Result<()> {
        let t = StartupTask::GetAsync(&HSTRING::from(task))?.join()?;
        if !on {
            t.Disable()?;
            return Ok(());
        }
        let s = t.RequestEnableAsync()?.join()?;
        if matches!(s, StartupTaskState::Enabled | StartupTaskState::EnabledByPolicy) {
            Ok(())
        } else {
            Err(Error::invalid("Starting with Windows is turned off for NEXUS in Windows. You can allow it in Windows Settings, Apps, Startup."))
        }
    })
    .join()
    .map_err(|_| Error::Other("Windows did not answer.".into()))?
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_program_outside_a_package_knows_it() {
        assert!(!super::from_store() && super::data_dir().is_none());
    }
    #[test]
    fn the_manifest_names_the_same_tasks() {
        let m = include_str!("../../store/AppxManifest.xml");
        for t in [super::START, super::SHORTCUTS] {
            assert!(m.contains(&format!("TaskId=\"{t}\"")), "{t}");
        }
        assert!(m.contains(&format!("Parameters=\"{}\"", super::STARTUP)) && m.contains("Parameters=\"--shortcuts\""));
    }
}
