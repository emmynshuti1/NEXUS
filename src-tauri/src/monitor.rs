//! One background thread samples the machine. Readings the hardware does not offer stay `None`.
use crate::{activity, db::now, error::Result, state::AppState};
use serde::Serialize;
use std::{collections::HashMap, sync::atomic::Ordering, time::Duration};
use sysinfo::{Disks, Networks, ProcessRefreshKind, ProcessesToUpdate, System};
use tauri::{AppHandle, Emitter, Manager};
use windows::{
    core::{HSTRING, PCWSTR},
    Win32::System::{
        Performance::{
            PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData, PdhGetFormattedCounterArrayW, PdhGetFormattedCounterValue,
            PdhOpenQueryW, PDH_FMT_COUNTERVALUE, PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT, PDH_FMT_DOUBLE, PDH_HCOUNTER,
            PDH_HQUERY, PDH_MORE_DATA,
        },
        Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS},
    },
};

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Battery {
    pub percent: f32,
    pub charging: bool,
    pub plugged: bool,
    pub seconds_left: Option<u32>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub ts: i64,
    pub cpu: f32,
    pub cpu_mhz: Option<u32>,
    pub mem: f32,
    pub mem_used: u64,
    pub mem_total: u64,
    pub disk: f32,
    pub disk_used: u64,
    pub disk_total: u64,
    pub disk_active: Option<f32>,
    pub net_down: f64,
    pub net_up: f64,
    pub battery: Option<Battery>,
    pub gpu: Option<f32>,
    pub temp: Option<f32>,
    pub uptime: u64,
}

pub fn battery() -> Option<Battery> {
    let mut s = SYSTEM_POWER_STATUS::default();
    unsafe { GetSystemPowerStatus(&mut s) }.ok()?;
    decode_battery(s.BatteryFlag, s.BatteryLifePercent, s.ACLineStatus, s.BatteryLifeTime)
}

fn decode_battery(flag: u8, percent: u8, ac: u8, secs: u32) -> Option<Battery> {
    // 128 = no battery, 255 = unknown
    if flag == 255 || flag & 128 != 0 || percent > 100 {
        return None;
    }
    Some(Battery {
        percent: f32::from(percent),
        charging: flag & 8 != 0,
        plugged: ac == 1,
        seconds_left: (secs != u32::MAX && ac != 1).then_some(secs),
    })
}

/// Windows performance counters, addressed by their language-neutral names.
struct Pdh {
    query: PDH_HQUERY,
    gpu: Option<PDH_HCOUNTER>,
    temp: Option<PDH_HCOUNTER>,
    disk: Option<PDH_HCOUNTER>,
    freq: Option<PDH_HCOUNTER>,
}

impl Pdh {
    fn new() -> Option<Self> {
        let mut query = PDH_HQUERY::default();
        if unsafe { PdhOpenQueryW(PCWSTR::null(), 0, &mut query) } != 0 {
            return None;
        }
        let add = |path: &str| {
            let mut c = PDH_HCOUNTER::default();
            (unsafe { PdhAddEnglishCounterW(query, &HSTRING::from(path), 0, &mut c) } == 0).then_some(c)
        };
        let p = Self {
            gpu: add(r"\GPU Engine(*)\Utilization Percentage"),
            temp: add(r"\Thermal Zone Information(*)\Temperature"),
            disk: add(r"\PhysicalDisk(_Total)\% Idle Time"),
            freq: add(r"\Processor Information(_Total)\% Processor Performance"),
            query,
        };
        p.collect();
        Some(p)
    }
    fn collect(&self) {
        unsafe { PdhCollectQueryData(self.query) };
    }
    fn value(&self, c: Option<PDH_HCOUNTER>) -> Option<f64> {
        let mut v = PDH_FMT_COUNTERVALUE::default();
        let r = unsafe { PdhGetFormattedCounterValue(c?, PDH_FMT(PDH_FMT_DOUBLE.0 | 0x8000), None, &mut v) };
        (r == 0 && v.CStatus <= 1).then_some(unsafe { v.Anonymous.doubleValue })
    }
    fn array(&self, c: Option<PDH_HCOUNTER>) -> Vec<(String, f64)> {
        let Some(c) = c else { return vec![] };
        let (mut size, mut count) = (0u32, 0u32);
        unsafe {
            if PdhGetFormattedCounterArrayW(c, PDH_FMT_DOUBLE, &mut size, &mut count, None) != PDH_MORE_DATA || size == 0 {
                return vec![];
            }
            // u64 storage keeps the buffer aligned for the item structs at its head
            let mut buf = vec![0u64; (size as usize).div_ceil(8)];
            let items = buf.as_mut_ptr() as *mut PDH_FMT_COUNTERVALUE_ITEM_W;
            if PdhGetFormattedCounterArrayW(c, PDH_FMT_DOUBLE, &mut size, &mut count, Some(items)) != 0 {
                return vec![];
            }
            std::slice::from_raw_parts(items, count as usize)
                .iter()
                .filter(|i| i.FmtValue.CStatus <= 1)
                .map(|i| (i.szName.to_string().unwrap_or_default(), i.FmtValue.Anonymous.doubleValue))
                .collect()
        }
    }
    fn gpu_load(&self) -> Option<f32> {
        gpu_load(&self.array(self.gpu))
    }
    /// ACPI thermal zones report Kelvin. Many machines expose none, or a constant placeholder.
    fn temperature(&self) -> Option<f32> {
        self.array(self.temp).into_iter().map(|(_, k)| (k - 273.15) as f32).filter(|c| (5.0..125.0).contains(c)).reduce(f32::max)
    }
}
impl Drop for Pdh {
    fn drop(&mut self) {
        unsafe { PdhCloseQuery(self.query) };
    }
}

/// Same rule as Task Manager: sum each engine over all processes, then report the busiest engine.
fn gpu_load(rows: &[(String, f64)]) -> Option<f32> {
    if rows.is_empty() {
        return None;
    }
    let mut engines: HashMap<&str, f64> = HashMap::new();
    for (name, v) in rows {
        // pid_1234_luid_0x0_0x1_phys_0_eng_3_engtype_3D
        let key = name.find("luid_").map(|i| &name[i..]).unwrap_or(name);
        *engines.entry(key).or_default() += v;
    }
    engines.values().copied().reduce(f64::max).map(|v| v.clamp(0.0, 100.0) as f32)
}

pub fn start(app: AppHandle) {
    let spawned = std::thread::Builder::new().name("nexus-monitor".into()).spawn(move || {
        if let Err(e) = run(&app) {
            tracing::error!("monitoring stopped: {}", e.code());
            activity::error(&app, "monitor", "monitor", "Monitoring stopped", e.to_string());
        }
    });
    if let Err(e) = spawned {
        tracing::error!("monitoring could not start: {e}");
    }
}

fn system_disk(d: &Disks) -> (u64, u64) {
    let root = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into());
    d.iter()
        .find(|d| d.mount_point().to_string_lossy().starts_with(&root))
        .or_else(|| d.iter().next())
        .map(|d| (d.total_space().saturating_sub(d.available_space()), d.total_space()))
        .unwrap_or((0, 0))
}

fn pct(a: u64, b: u64) -> f32 {
    if b == 0 { 0.0 } else { (a as f64 / b as f64 * 100.0) as f32 }
}

fn run(app: &AppHandle) -> Result<()> {
    let st = app.state::<AppState>();
    let mut sys = System::new()?;
    let mut disks = Disks::new_with_refreshed_list()?;
    let mut nets = Networks::new_with_refreshed_list()?;
    let pdh = Pdh::new();
    sys.refresh_cpu_all();
    let base_mhz = sys.cpus().first().map(|c| c.frequency() as f64).filter(|f| *f > 0.0);
    std::thread::sleep(Duration::from_millis(400));

    let mut last = std::time::Instant::now();
    let mut last_wall = now();
    let (mut minute, mut disk_tick) = (0i64, 0u32);
    let mut last_battery: Option<Battery> = None;
    let mut last_ip = crate::hardware::local_ip();
    let mut alerts = Alerts::default();
    let mut first = true;
    let mut check_at = Some(std::time::Instant::now() + Duration::from_secs(12));

    loop {
        let cfg = st.cfg();
        sys.refresh_cpu_usage();
        sys.refresh_memory();
        nets.refresh(true);
        if disk_tick % 15 == 0 {
            disks.refresh(true);
        }
        disk_tick = disk_tick.wrapping_add(1);
        if let Some(p) = &pdh {
            p.collect();
        }
        let secs = last.elapsed().as_secs_f64().max(0.05);
        last = std::time::Instant::now();
        let ts = now();
        let resumed = !first && (ts - last_wall) as f64 / 1000.0 > secs + 30.0 || secs > 120.0;
        last_wall = ts;

        // Loopback and virtual adapters would count the same bytes twice.
        let (mut down, mut up) = nets
            .iter()
            .filter(|(n, _)| !["Loopback", "vEthernet", "VMware", "VirtualBox", "Bluetooth"].iter().any(|x| n.to_string_lossy().contains(x)))
            .fold((0u64, 0u64), |a, (_, d)| (a.0 + d.received(), a.1 + d.transmitted()));
        if first || resumed {
            (down, up) = (0, 0);
        }
        let (du, dt) = system_disk(&disks);
        let bat = battery();
        let snap = Snapshot {
            ts,
            cpu: sys.global_cpu_usage().clamp(0.0, 100.0),
            cpu_mhz: match (&pdh, base_mhz) {
                (Some(p), Some(b)) => p.value(p.freq).map(|v| (v / 100.0 * b) as u32).filter(|v| *v > 100),
                _ => None,
            }
            .or(base_mhz.map(|b| b as u32)),
            mem: pct(sys.used_memory(), sys.total_memory()),
            mem_used: sys.used_memory(),
            mem_total: sys.total_memory(),
            disk: pct(du, dt),
            disk_used: du,
            disk_total: dt,
            disk_active: pdh.as_ref().and_then(|p| p.value(p.disk)).map(|idle| (100.0 - idle).clamp(0.0, 100.0) as f32),
            net_down: down as f64 / secs,
            net_up: up as f64 / secs,
            battery: bat.clone(),
            gpu: pdh.as_ref().and_then(Pdh::gpu_load),
            temp: pdh.as_ref().and_then(Pdh::temperature),
            uptime: System::uptime().unwrap_or(0),
        };

        *st.snapshot.write().unwrap_or_else(|p| p.into_inner()) = Some(snap.clone());
        {
            let mut r = st.recent.write().unwrap_or_else(|p| p.into_inner());
            r.push_back(snap.clone());
            while r.len() > 180 {
                r.pop_front();
            }
        }
        let visible = st.visible.load(Ordering::Relaxed);
        if visible {
            let _ = app.emit("metrics", &snap);
        }
        if ts / 60_000 != minute {
            minute = ts / 60_000;
            if let Err(e) = record(&st, &snap, cfg.history_days) {
                tracing::warn!("metrics not stored: {}", e.code());
            }
        }
        if first {
            activity::info(app, "monitor", "monitor", "gear", "System monitor active", "Real-time telemetry started.");
        }
        // Starting an application is itself a load spike, so the first check waits until that has passed.
        if check_at.is_some_and(|t| std::time::Instant::now() >= t) {
            check_at = None;
            system_check(app, "nexus");
        }
        if resumed {
            activity::info(app, "system", "info", "monitor", "Resumed from sleep", "Monitoring continued.");
        }
        if let Some(b) = &bat {
            let changed = last_battery.as_ref().is_some_and(|l| l.charging != b.charging || l.plugged != b.plugged);
            if changed {
                activity::info(app, "system", "info", "battery", "System information updated", format!("Battery {:.0}% ({})", b.percent, battery_label(b)));
            }
        }
        last_battery = bat;
        if disk_tick % 15 == 1 && !first {
            let ip = crate::hardware::local_ip();
            if ip != last_ip {
                let d = if ip.is_some() { "A network connection is available." } else { "The network connection was lost." };
                activity::info(app, "system", "info", "wifi", if ip.is_some() { "Network connected" } else { "Network disconnected" }, d);
                last_ip = ip;
                let _ = app.emit("network", last_ip.is_some());
            }
        }
        if cfg.alerts {
            for (key, title, detail) in alerts.check(&snap, &cfg) {
                activity::warn(app, "monitor", "monitor", key, title.clone(), detail.clone());
                crate::notify(app, &title, &detail);
            }
        }
        first = false;
        std::thread::sleep(Duration::from_millis(if visible { cfg.poll_ms } else { cfg.poll_ms.max(10_000) }));
    }
}

pub fn battery_label(b: &Battery) -> &'static str {
    match (b.charging, b.plugged) {
        (true, _) => "Charging",
        (false, true) => "Plugged in",
        _ => "On battery",
    }
}

pub fn system_check(app: &AppHandle, source: &str) {
    if let Some(s) = app.state::<AppState>().snap() {
        let ok = s.cpu < 90.0 && s.mem < 90.0 && s.disk < 95.0;
        let d = format!("CPU {:.0}% | Memory {:.0}% | Disk {:.0}%", s.cpu, s.mem, s.disk);
        if ok {
            activity::info(app, source, "system", "gear", "System check completed", d);
        } else {
            activity::warn(app, source, "system", "gear", "System check completed with warnings", d);
        }
    }
}

/// A threshold must hold for three samples, then stays quiet for fifteen minutes.
#[derive(Default)]
struct Alerts {
    streak: HashMap<&'static str, u32>,
    quiet_until: HashMap<&'static str, i64>,
}
impl Alerts {
    fn check(&mut self, s: &Snapshot, c: &crate::settings::Settings) -> Vec<(&'static str, String, String)> {
        let low = s.battery.as_ref().is_some_and(|b| !b.plugged && b.percent <= f32::from(c.battery_alert));
        let rules = [
            ("cpu", s.cpu >= f32::from(c.cpu_alert), "High CPU usage", format!("CPU has stayed at {:.0}%.", s.cpu)),
            ("memory", s.mem >= f32::from(c.mem_alert), "High memory usage", format!("Memory is {:.0}% full.", s.mem)),
            ("storage", s.disk >= f32::from(c.disk_alert), "Low disk space", format!("The system drive is {:.0}% full.", s.disk)),
            ("battery", low, "Battery low", format!("{:.0}% remaining.", s.battery.as_ref().map_or(0.0, |b| b.percent))),
        ];
        let mut out = vec![];
        for (k, hit, title, detail) in rules {
            let n = self.streak.entry(k).or_default();
            *n = if hit { *n + 1 } else { 0 };
            if *n >= 3 && self.quiet_until.get(k).is_none_or(|t| s.ts >= *t) {
                self.quiet_until.insert(k, s.ts + 15 * 60_000);
                out.push((k, title.to_string(), detail));
            }
        }
        out
    }
}

fn record(st: &AppState, s: &Snapshot, days: u32) -> Result<()> {
    let c = st.db.lock();
    c.execute(
        "INSERT OR REPLACE INTO metrics(ts,cpu,mem,disk,disk_active,net_down,net_up,battery,gpu,temp) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)",
        (s.ts, s.cpu, s.mem, s.disk, s.disk_active, s.net_down, s.net_up, s.battery.as_ref().map(|b| b.percent), s.gpu, s.temp),
    )?;
    c.execute("DELETE FROM metrics WHERE ts < ?1", [s.ts - i64::from(days) * 86_400_000])?;
    Ok(())
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Point {
    pub ts: i64,
    pub cpu: f64,
    pub mem: f64,
    pub disk: f64,
    pub disk_active: Option<f64>,
    pub net: f64,
}

/// History for a range, averaged into at most `buckets` points. Gaps (app closed, asleep) stay gaps.
pub fn history(st: &AppState, minutes: i64, buckets: i64) -> Result<Vec<Point>> {
    let minutes = minutes.clamp(1, 60 * 24 * 365);
    let end = now();
    let start = end - minutes * 60_000;
    if minutes <= 5 {
        let r = st.recent.read().unwrap_or_else(|p| p.into_inner());
        return Ok(r
            .iter()
            .filter(|s| s.ts >= start)
            .map(|s| Point {
                ts: s.ts,
                cpu: s.cpu.into(),
                mem: s.mem.into(),
                disk: s.disk.into(),
                disk_active: s.disk_active.map(Into::into),
                net: s.net_down + s.net_up,
            })
            .collect());
    }
    let w = ((end - start) / buckets.clamp(10, 500)).max(60_000);
    let c = st.db.lock();
    let mut q = c.prepare(
        "SELECT CAST(avg(ts) AS INTEGER),avg(cpu),avg(mem),avg(disk),avg(disk_active),avg(net_down+net_up) FROM metrics WHERE ts>=?1 GROUP BY (ts-?1)/?2 ORDER BY 1",
    )?;
    let v = q.query_map([start, w], |r| {
        Ok(Point { ts: r.get(0)?, cpu: r.get(1)?, mem: r.get(2)?, disk: r.get(3)?, disk_active: r.get(4)?, net: r.get(5)? })
    })?;
    Ok(v.collect::<rusqlite::Result<_>>()?)
}

#[derive(Debug, Serialize)]
pub struct Proc {
    pub name: String,
    pub count: u32,
    pub cpu: f32,
    pub mem: u64,
}

/// Processes grouped by program. Needs two samples to measure CPU, so it takes about half a second.
pub fn processes() -> Result<Vec<Proc>> {
    let mut s = System::new()?;
    let kind = ProcessRefreshKind::nothing().with_cpu().with_memory();
    s.refresh_processes_specifics(ProcessesToUpdate::All, true, kind);
    std::thread::sleep(Duration::from_millis(500));
    s.refresh_processes_specifics(ProcessesToUpdate::All, true, kind);
    let cores = std::thread::available_parallelism().map_or(1, |n| n.get()) as f32;
    let mut m: HashMap<String, Proc> = HashMap::new();
    for p in s.processes().values().filter(|p| p.pid().as_u32() != 0) {
        let name = p.name().to_string_lossy().to_string();
        let e = m.entry(name.clone()).or_insert(Proc { name, count: 0, cpu: 0.0, mem: 0 });
        e.count += 1;
        e.cpu += p.cpu_usage() / cores;
        e.mem += p.memory();
    }
    let mut v: Vec<_> = m.into_values().collect();
    v.sort_by_key(|p| std::cmp::Reverse(p.mem));
    v.truncate(80);
    Ok(v)
}

#[derive(Debug, Serialize)]
pub struct Volume {
    pub name: String,
    pub mount: String,
    pub fs: String,
    pub kind: String,
    pub used: u64,
    pub total: u64,
    pub removable: bool,
}
pub fn volumes() -> Vec<Volume> {
    let Ok(d) = Disks::new_with_refreshed_list() else { return vec![] };
    d.iter()
        .map(|d| Volume {
            name: d.name().to_string_lossy().to_string(),
            mount: d.mount_point().to_string_lossy().to_string(),
            fs: d.file_system().to_string_lossy().to_string(),
            kind: d.kind().to_string(),
            used: d.total_space().saturating_sub(d.available_space()),
            total: d.total_space(),
            removable: d.is_removable(),
        })
        .collect()
}

/// Whether Windows reaches the internet right now. A doubt counts as yes, because asking a service costs little.
pub fn internet() -> bool {
    use windows::Networking::Connectivity::{NetworkConnectivityLevel, NetworkInformation};
    if crate::hardware::local_ip().is_none() {
        return false;
    }
    NetworkInformation::GetInternetConnectionProfile().and_then(|p| p.GetNetworkConnectivityLevel()).map_or(true, |l| l == NetworkConnectivityLevel::InternetAccess)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn snap(cpu: f32, ts: i64) -> Snapshot {
        Snapshot { ts, cpu, cpu_mhz: None, mem: 1.0, mem_used: 1, mem_total: 100, disk: 1.0, disk_used: 1, disk_total: 100, disk_active: None, net_down: 0.0, net_up: 0.0, battery: None, gpu: None, temp: None, uptime: 1 }
    }
    #[test]
    fn battery_states() {
        assert_eq!(decode_battery(128, 255, 1, u32::MAX), None);
        assert_eq!(decode_battery(255, 50, 1, 0), None);
        let b = decode_battery(8, 82, 1, u32::MAX).unwrap();
        assert!(b.charging && b.plugged && b.seconds_left.is_none());
        assert_eq!(decode_battery(1, 60, 0, 3600).unwrap().seconds_left, Some(3600));
    }
    #[test]
    fn gpu_uses_busiest_engine() {
        let r = |n: &str, v| (n.to_string(), v);
        assert_eq!(gpu_load(&[]), None);
        let rows = [r("pid_1_luid_a_eng_0_engtype_3D", 10.0), r("pid_2_luid_a_eng_0_engtype_3D", 15.0), r("pid_1_luid_a_eng_1_engtype_Copy", 20.0)];
        assert_eq!(gpu_load(&rows), Some(25.0));
    }
    #[test]
    fn alerts_need_a_streak_and_then_rest() {
        let c = crate::settings::Settings::default();
        let mut a = Alerts::default();
        assert!(a.check(&snap(99.0, 1), &c).is_empty());
        assert!(a.check(&snap(99.0, 2), &c).is_empty());
        assert_eq!(a.check(&snap(99.0, 3), &c).len(), 1);
        assert!(a.check(&snap(99.0, 4), &c).is_empty());
        assert_eq!(a.check(&snap(99.0, 3 + 15 * 60_000), &c).len(), 1);
    }
    #[test]
    fn live_readings_are_plausible() {
        assert!(!volumes().is_empty());
        assert!(processes().unwrap().iter().any(|p| p.mem > 0));
        if let Some(b) = battery() {
            assert!((0.0..=100.0).contains(&b.percent));
        }
    }
}
