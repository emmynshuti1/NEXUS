//! API keys live only in Windows Credential Manager. They are never written to the database, logs or interface.
use crate::error::{Error, Result};
use windows::{
    core::{HSTRING, PWSTR},
    Win32::{
        Foundation::ERROR_NOT_FOUND,
        Security::Credentials::{
            CredDeleteW, CredFree, CredReadW, CredWriteW, CREDENTIALW, CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC,
        },
    },
};

const PREFIX: &str = "NEXUS-CommandCenter/";

fn target(id: &str) -> HSTRING {
    HSTRING::from(format!("{PREFIX}{id}"))
}

pub fn set(id: &str, secret: &str) -> Result<()> {
    let secret = secret.trim();
    if secret.is_empty() || secret.len() > 2000 || secret.chars().any(|c| c.is_control()) {
        return Err(Error::invalid("That does not look like a valid API key."));
    }
    let mut name = target(id).to_vec();
    name.push(0);
    let mut user: Vec<u16> = "NEXUS\0".encode_utf16().collect();
    let mut blob = secret.as_bytes().to_vec();
    let cred = CREDENTIALW {
        Type: CRED_TYPE_GENERIC,
        TargetName: PWSTR(name.as_mut_ptr()),
        CredentialBlobSize: blob.len() as u32,
        CredentialBlob: blob.as_mut_ptr(),
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        UserName: PWSTR(user.as_mut_ptr()),
        ..Default::default()
    };
    let r = unsafe { CredWriteW(&cred, 0) };
    blob.fill(0);
    r.map_err(Into::into)
}

pub fn get(id: &str) -> Result<Option<String>> {
    let mut p: *mut CREDENTIALW = std::ptr::null_mut();
    match unsafe { CredReadW(&target(id), CRED_TYPE_GENERIC, None, &mut p) } {
        Ok(()) => unsafe {
            let c = &*p;
            let s = std::slice::from_raw_parts(c.CredentialBlob, c.CredentialBlobSize as usize);
            let out = String::from_utf8(s.to_vec()).ok();
            CredFree(p as *const _);
            Ok(out)
        },
        Err(e) if e.code() == ERROR_NOT_FOUND.to_hresult() => Ok(None),
        Err(e) => Err(e.into()),
    }
}

pub fn delete(id: &str) -> Result<()> {
    match unsafe { CredDeleteW(&target(id), CRED_TYPE_GENERIC, None) } {
        Err(e) if e.code() != ERROR_NOT_FOUND.to_hresult() => Err(e.into()),
        _ => Ok(()),
    }
}

/// "sk-...wxyz": enough to recognise a key, not enough to use it.
pub fn hint(secret: &str) -> String {
    let n = secret.chars().count();
    if n < 12 {
        return "saved".into();
    }
    let tail: String = secret.chars().skip(n - 4).collect();
    format!("…{tail}")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn round_trip_and_delete() {
        let id = format!("test-{}", crate::db::now());
        assert_eq!(get(&id).unwrap(), None);
        set(&id, "  sk-test-0123456789abcd ").unwrap();
        assert_eq!(get(&id).unwrap().as_deref(), Some("sk-test-0123456789abcd"));
        delete(&id).unwrap();
        assert_eq!(get(&id).unwrap(), None);
        delete(&id).unwrap();
    }
    #[test]
    fn rejects_garbage_and_hides_keys() {
        assert!(set("x", "").is_err());
        assert!(set("x", "a\nb").is_err());
        assert_eq!(hint("sk-abcdefghijklmnop"), "…mnop");
        assert_eq!(hint("short"), "saved");
    }
}
