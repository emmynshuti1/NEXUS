//! What matters today, and what would help this computer. Both are plain rules over local data, not AI.
use crate::{activity::clip, automation, db::now, desktop, error::Result, monitor::Snapshot, state::AppState, web::Weather};
use serde::Serialize;

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Briefing {
    pub overdue: Vec<automation::Task>,
    pub today: Vec<automation::Task>,
    pub open: usize,
    pub done_yesterday: usize,
    pub reminders: Vec<automation::Reminder>,
    pub events: Vec<crate::calendar::Shown>,
    pub weather: Option<Weather>,
    pub findings: Vec<Finding>,
    pub score: u8,
}
fn midnight(offset: i64) -> i64 {
    use chrono::{Duration, Local, TimeZone};
    let d = (Local::now().date_naive() + Duration::days(offset)).and_hms_opt(0, 0, 0).unwrap_or_default();
    Local.from_local_datetime(&d).earliest().map_or_else(now, |d| d.timestamp_millis())
}
pub fn briefing(st: &AppState, weather: Option<Weather>) -> Result<Briefing> {
    let (a, b, y) = (midnight(0), midnight(1), midnight(-1));
    let tasks = automation::tasks(st, None, None)?;
    let done_yesterday = tasks.iter().filter(|t| t.status == "completed" && t.finished_at.is_some_and(|f| f >= y && f < a)).count();
    let open: Vec<_> = tasks.into_iter().filter(|t| t.status == "pending" || t.status == "running").collect();
    let n = open.len();
    let (mut overdue, mut today) = (vec![], vec![]);
    for t in open {
        match t.due_at {
            Some(d) if d < now() => overdue.push(t),
            Some(d) if d < b => today.push(t),
            _ => {}
        }
    }
    today.sort_by_key(|t| t.due_at);
    let reminders = automation::reminders(st)?.into_iter().filter(|r| !r.done && r.due_at < b).collect();
    let findings = health(st.snap().as_ref(), desktop::recycle_bin().map_or(0, |b| b.1));
    Ok(Briefing { overdue, today, open: n, done_yesterday, reminders, events: crate::calendar::today(st)?, weather, score: score(&findings), findings })
}
impl Briefing {
    pub fn words(&self) -> String {
        let mut o = vec![];
        let list = |t: &[automation::Task]| t.iter().map(|t| clip(&t.title, 80)).collect::<Vec<_>>().join("; ");
        if !self.overdue.is_empty() {
            o.push(format!("Overdue tasks: {}", list(&self.overdue)));
        }
        o.push(if self.today.is_empty() { "No tasks are due today.".into() } else { format!("Due today: {}", list(&self.today)) });
        o.push(format!("Open tasks in total: {}. Completed yesterday: {}.", self.open, self.done_yesterday));
        if !self.reminders.is_empty() {
            o.push(format!("Reminders today: {}", self.reminders.iter().map(|r| clip(&r.text, 80)).collect::<Vec<_>>().join("; ")));
        }
        if !self.events.is_empty() {
            let at = |e: &crate::calendar::Shown| if e.all_day { String::new() } else { use chrono::TimeZone; chrono::Local.timestamp_millis_opt(e.start).earliest().map(|d| d.format("%H:%M ").to_string()).unwrap_or_default() };
            o.push(format!("In the calendar today: {}", self.events.iter().map(|e| format!("{}{}", at(e), clip(&e.title, 80))).collect::<Vec<_>>().join("; ")));
        }
        if let Some(w) = &self.weather {
            o.push(format!("Weather in {}", w.words()));
        }
        o.push(format!("Computer health: {} of 100. {}", self.score, self.findings.iter().map(|f| f.title).collect::<Vec<_>>().join(", ")));
        o.join("\n")
    }
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Finding {
    pub id: &'static str,
    /// serious, advice
    pub level: &'static str,
    pub title: &'static str,
    pub value: String,
    /// What the interface can offer to do about it.
    pub action: &'static str,
    #[serde(skip)]
    cost: u8,
}
pub fn health(s: Option<&Snapshot>, bin: i64) -> Vec<Finding> {
    let mut out = vec![];
    let mut add = |id, level, title, value: String, action, cost| out.push(Finding { id, level, title, value, action, cost });
    if let Some(s) = s {
        let gb = |b: u64| format!("{:.1} GB", b as f64 / 1_073_741_824.0);
        let free = s.disk_total.saturating_sub(s.disk_used);
        if s.disk >= 92.0 {
            add("disk", "serious", "Storage is almost full", gb(free), "storage", 30);
        } else if s.disk >= 82.0 {
            add("disk", "advice", "Storage is filling up", gb(free), "storage", 12);
        }
        if s.mem >= 90.0 {
            add("mem", "serious", "Memory is almost full", format!("{:.0}%", s.mem), "processes", 22);
        } else if s.mem >= 80.0 {
            add("mem", "advice", "Memory use is high", format!("{:.0}%", s.mem), "processes", 8);
        }
        if s.cpu >= 90.0 {
            add("cpu", "serious", "The processor is very busy", format!("{:.0}%", s.cpu), "processes", 15);
        }
        if let Some(b) = s.battery.as_ref().filter(|b| !b.plugged && b.percent <= 20.0) {
            add("battery", "serious", "Battery is low", format!("{:.0}%", b.percent), "power", 10);
        }
        if s.temp.is_some_and(|t| t >= 88.0) {
            add("temp", "serious", "The computer is running hot", format!("{:.0} °C", s.temp.unwrap_or(0.0)), "processes", 15);
        }
        if s.uptime > 7 * 86_400 {
            add("uptime", "advice", "A restart would help", format!("{} d", s.uptime / 86_400), "restart", 6);
        }
    }
    if bin > 1_000_000_000 {
        add("bin", "advice", "The Recycle Bin can be emptied", format!("{:.1} GB", bin as f64 / 1_073_741_824.0), "bin", 5);
    }
    out
}
pub fn score(f: &[Finding]) -> u8 {
    100u8.saturating_sub(f.iter().map(|f| f.cost).sum())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Db;
    fn snap(cpu: f32, mem: f32, disk: f32, uptime: u64) -> Snapshot {
        Snapshot { ts: 0, cpu, cpu_mhz: None, mem, mem_used: 1, mem_total: 2, disk, disk_used: 90 << 30, disk_total: 100 << 30, disk_active: None, net_down: 0.0, net_up: 0.0, battery: None, gpu: None, temp: None, uptime }
    }
    #[test]
    fn health_rules() {
        assert_eq!(score(&health(Some(&snap(5.0, 40.0, 50.0, 60)), 0)), 100);
        let bad = health(Some(&snap(95.0, 95.0, 95.0, 9 * 86_400)), 2_000_000_000);
        assert_eq!((bad.len(), score(&bad), bad[0].value.as_str()), (5, 22, "10.0 GB"));
        assert_eq!(score(&health(None, 0)), 100);
    }
    #[test]
    fn briefing_sorts_the_day() {
        let d = tempfile::tempdir().unwrap();
        let st = AppState::new(Db::open(&d.path().join("t.db")).unwrap().0, d.path().into());
        automation::add_task(&st, "Late", "", "user", Some(now() - 60_000), "pending").unwrap();
        automation::add_task(&st, "Some day", "", "user", None, "pending").unwrap();
        automation::add_task(&st, "Next week", "", "user", Some(now() + 7 * 86_400_000), "pending").unwrap();
        let b = briefing(&st, None).unwrap();
        assert_eq!((b.overdue.len(), b.today.len(), b.open), (1, 0, 3));
        assert!(b.words().contains("Overdue tasks: Late"));
    }
}
