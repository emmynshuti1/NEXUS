//! Hardware facts that do not change while the app runs.
use crate::error::Result;
use serde::Serialize;
use sysinfo::System;
use windows::Win32::{
    Graphics::Dxgi::{CreateDXGIFactory1, IDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE},
    System::SystemInformation::{GetSystemFirmwareTable, RSMB},
};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Gpu {
    pub name: String,
    pub vram: u64,
    pub shared: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Hardware {
    pub os: String,
    pub os_build: String,
    pub cpu: String,
    pub arch: String,
    pub cores: usize,
    pub threads: usize,
    pub ram_total: u64,
    pub ram_available: u64,
    pub ram_type: Option<String>,
    pub gpus: Vec<Gpu>,
    pub storage_total: u64,
    pub storage_free: u64,
    pub storage_type: Option<String>,
    pub hostname: String,
    pub ip: Option<String>,
}

/// The address Windows would use to reach the internet. Connecting a UDP socket sends no packet.
pub fn local_ip() -> Option<String> {
    let s = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect("192.0.2.1:9").ok()?;
    let ip = s.local_addr().ok()?.ip();
    (!ip.is_unspecified() && !ip.is_loopback()).then(|| ip.to_string())
}

pub fn gpus() -> Vec<Gpu> {
    let mut out: Vec<Gpu> = vec![];
    unsafe {
        let Ok(f) = CreateDXGIFactory1::<IDXGIFactory1>() else { return out };
        let mut i = 0;
        while let Ok(a) = f.EnumAdapters1(i) {
            i += 1;
            let Ok(d) = a.GetDesc1() else { continue };
            if d.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0 {
                continue;
            }
            let end = d.Description.iter().position(|c| *c == 0).unwrap_or(d.Description.len());
            let name = String::from_utf16_lossy(&d.Description[..end]).trim().to_string();
            if !out.iter().any(|g| g.name == name) {
                out.push(Gpu { name, vram: d.DedicatedVideoMemory as u64, shared: d.SharedSystemMemory as u64 });
            }
        }
    }
    out
}

fn smbios() -> Option<Vec<u8>> {
    unsafe {
        let n = GetSystemFirmwareTable(RSMB, 0, None);
        if n == 0 {
            return None;
        }
        let mut b = vec![0u8; n as usize];
        let got = GetSystemFirmwareTable(RSMB, 0, Some(&mut b));
        (got > 8 && got as usize <= b.len()).then(|| b[8..got as usize].to_vec())
    }
}

/// Walks SMBIOS structures looking for type 17 (memory device) and maps its type byte (offset 0x12).
fn ram_type(table: &[u8]) -> Option<String> {
    let mut p = 0;
    while p + 4 <= table.len() {
        let (kind, len) = (table[p], table[p + 1] as usize);
        if len < 4 || p + len > table.len() {
            return None;
        }
        if kind == 17 && len > 0x12 {
            let size = u16::from_le_bytes([table[p + 0x0C], table[p + 0x0D]]);
            let name = match table[p + 0x12] {
                0x18 => "DDR3",
                0x1A => "DDR4",
                0x1D => "LPDDR3",
                0x1E => "LPDDR4",
                0x22 => "DDR5",
                0x23 => "LPDDR5",
                _ => "",
            };
            if size != 0 && !name.is_empty() {
                return Some(name.into());
            }
        }
        // strings follow the formatted area and end with a double NUL
        let mut q = p + len;
        while q + 1 < table.len() && !(table[q] == 0 && table[q + 1] == 0) {
            q += 1;
        }
        p = q + 2;
        if kind == 127 {
            break;
        }
    }
    None
}

pub fn read() -> Result<Hardware> {
    let mut s = System::new()?;
    s.refresh_memory();
    s.refresh_cpu_all();
    let vols = crate::monitor::volumes();
    let root = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into());
    let sys = vols.iter().find(|v| v.mount.starts_with(&root));
    let threads = s.cpus().len();
    Ok(Hardware {
        os: System::long_os_version().unwrap_or_else(|_| "Windows".into()),
        os_build: System::kernel_version().unwrap_or_default(),
        cpu: s.cpus().first().map(|c| c.brand().trim().to_string()).unwrap_or_default(),
        arch: std::env::consts::ARCH.into(),
        cores: System::physical_core_count().unwrap_or(threads),
        threads,
        ram_total: s.total_memory(),
        ram_available: s.available_memory(),
        ram_type: smbios().and_then(|t| ram_type(&t)),
        gpus: gpus(),
        storage_total: sys.map_or(0, |v| v.total),
        storage_free: sys.map_or(0, |v| v.total - v.used),
        storage_type: sys.map(|v| v.kind.clone()).filter(|k| k == "SSD" || k == "HDD"),
        hostname: System::host_name().unwrap_or_default(),
        ip: local_ip(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses_memory_type() {
        let mut t = vec![1u8, 4, 0, 0, b'x', 0, 0];
        let mut dev = vec![0u8; 0x28];
        (dev[0], dev[1], dev[0x0C], dev[0x12]) = (17, 0x28, 1, 0x22);
        t.extend(&dev);
        t.extend([0, 0]);
        assert_eq!(ram_type(&t).as_deref(), Some("DDR5"));
        assert_eq!(ram_type(&[17, 200, 0, 0, 1]), None);
        assert_eq!(ram_type(&[]), None);
    }
    #[test]
    fn reads_this_machine() {
        let h = read().unwrap();
        assert!(h.threads > 0 && h.ram_total > 0 && h.storage_total > 0 && !h.cpu.is_empty());
    }
}
