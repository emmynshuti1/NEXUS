use crate::{db::Db, error::Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

macro_rules! settings {
    ($($name:ident : $ty:ty = $default:expr),* $(,)?) => {
        #[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
        #[serde(default, rename_all = "camelCase")]
        pub struct Settings { $(pub $name: $ty),* }
        impl Default for Settings { fn default() -> Self { Self { $($name: $default),* } } }
    };
}

settings! {
    // general
    language: String = "en".into(),
    user_name: String = String::new(),
    start_screen: String = "dashboard".into(),
    autostart: bool = false,
    start_minimized: bool = false,
    close_to_tray: bool = false,
    hour12: bool = true,
    notifications: bool = true,
    notify_replies: bool = true,
    first_run_done: bool = false,
    // appearance
    ui_scale: f32 = 1.0,
    text_scale: f32 = 1.0,
    glow: f32 = 1.0,
    globe_quality: String = "high".into(),
    animations: bool = true,
    reduced_motion: String = "system".into(),
    high_contrast: bool = false,
    hardware_acceleration: bool = true,
    // assistant
    default_provider: Option<String> = None,
    default_model: Option<String> = None,
    temperature: Option<f32> = None,
    top_p: Option<f32> = None,
    max_tokens: u32 = 4096,
    context_tokens: u32 = 8192,
    effort: String = "default".into(),
    persona: String = String::new(),
    memory_enabled: bool = true,
    tools_enabled: bool = true,
    knowledge_enabled: bool = false,
    tool_permissions: BTreeMap<String, String> = BTreeMap::new(),
    // local runtime
    auto_start_runtime: bool = true,
    keep_alive: String = "5m".into(),
    gpu_layers: Option<i32> = None,
    model_dirs: Vec<String> = vec![],
    // voice
    mic_id: String = String::new(),
    stt_engine: String = "local".into(),
    stt_model: String = "base".into(),
    stt_language: String = "auto".into(),
    speak_replies: bool = false,
    tts_voice: String = String::new(),
    tts_rate: f32 = 1.0,
    voice_mode: String = "toggle".into(),
    voice_activation: bool = false,
    // privacy
    local_only: bool = false,
    save_conversations: bool = true,
    retention_days: u32 = 0,
    diagnostics: bool = false,
    // monitoring
    poll_ms: u64 = 2000,
    history_days: u32 = 30,
    temp_unit: String = "C".into(),
    alerts: bool = true,
    cpu_alert: u8 = 95,
    mem_alert: u8 = 92,
    disk_alert: u8 = 95,
    battery_alert: u8 = 15,
    // updates
    update_check: bool = true,
    update_prereleases: bool = false,
    shortcuts: BTreeMap<String, String> = default_shortcuts(),
}

pub fn default_shortcuts() -> BTreeMap<String, String> {
    [
        ("newConversation", "Ctrl+N"),
        ("clearChat", "Ctrl+L"),
        ("search", "Ctrl+K"),
        ("dashboard", "Ctrl+1"),
        ("assistant", "Ctrl+2"),
        ("system", "Ctrl+3"),
        ("activity", "Ctrl+4"),
        ("settings", "Ctrl+,"),
        ("voice", "Ctrl+M"),
        ("quickAssistant", "Ctrl+Alt+Space"),
    ]
    .into_iter()
    .map(|(a, b)| (a.to_string(), b.to_string()))
    .collect()
}

fn one_of(v: &mut String, allowed: &[&str]) {
    if !allowed.contains(&v.as_str()) {
        *v = allowed[0].to_string();
    }
}

fn clamp_f(v: f32, lo: f32, hi: f32, fallback: f32) -> f32 {
    if v.is_finite() { v.clamp(lo, hi) } else { fallback }
}

impl Settings {
    /// Brings every value into range. Runs on load and on every save, so no other code has to defend itself.
    pub fn sanitize(mut self) -> Self {
        one_of(&mut self.language, &["en", "fr"]);
        one_of(&mut self.start_screen, &["dashboard", "assistant", "system", "activity"]);
        one_of(&mut self.globe_quality, &["high", "balanced", "static", "off"]);
        one_of(&mut self.reduced_motion, &["system", "on", "off"]);
        one_of(&mut self.effort, &["default", "low", "medium", "high"]);
        one_of(&mut self.stt_engine, &["local", "openai"]);
        one_of(&mut self.stt_model, &["base", "tiny", "small"]);
        one_of(&mut self.voice_mode, &["toggle", "hold"]);
        one_of(&mut self.temp_unit, &["C", "F"]);
        one_of(&mut self.keep_alive, &["5m", "0", "30m", "2h", "-1"]);
        self.ui_scale = clamp_f(self.ui_scale, 0.8, 1.6, 1.0);
        self.text_scale = clamp_f(self.text_scale, 0.9, 1.5, 1.0);
        self.glow = clamp_f(self.glow, 0.0, 1.5, 1.0);
        self.tts_rate = clamp_f(self.tts_rate, 0.5, 2.0, 1.0);
        self.temperature = self.temperature.filter(|v| v.is_finite()).map(|v| v.clamp(0.0, 2.0));
        self.top_p = self.top_p.filter(|v| v.is_finite()).map(|v| v.clamp(0.0, 1.0));
        self.max_tokens = self.max_tokens.clamp(256, 128_000);
        self.context_tokens = self.context_tokens.clamp(2048, 1_000_000);
        self.poll_ms = self.poll_ms.clamp(1000, 60_000);
        self.history_days = self.history_days.clamp(1, 365);
        self.cpu_alert = self.cpu_alert.clamp(50, 100);
        self.mem_alert = self.mem_alert.clamp(50, 100);
        self.disk_alert = self.disk_alert.clamp(50, 100);
        self.battery_alert = self.battery_alert.clamp(5, 50);
        self.persona.truncate(floor_char(&self.persona, 4000));
        self.user_name.truncate(floor_char(&self.user_name, 60));
        self.tool_permissions.retain(|_, v| matches!(v.as_str(), "allow" | "ask" | "deny"));
        for (k, v) in default_shortcuts() {
            self.shortcuts.entry(k).or_insert(v);
        }
        self
    }

    pub fn load(db: &Db) -> Self {
        db.get_setting("settings")
            .ok()
            .flatten()
            .and_then(|s| serde_json::from_str::<Settings>(&s).ok())
            .unwrap_or_default()
            .sanitize()
    }
    pub fn save(&self, db: &Db) -> Result<()> {
        db.set_setting("settings", &serde_json::to_string(self)?)
    }
}

pub fn floor_char(s: &str, max: usize) -> usize {
    if s.len() <= max {
        return s.len();
    }
    (0..=max).rev().find(|i| s.is_char_boundary(*i)).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bad_values_are_repaired() {
        let s: Settings = serde_json::from_str(
            r#"{"language":"xx","uiScale":99,"pollMs":1,"temperature":9,"toolPermissions":{"a":"allow","b":"root"},"shortcuts":{}}"#,
        )
        .unwrap();
        let s = s.sanitize();
        assert_eq!((s.language.as_str(), s.ui_scale, s.poll_ms, s.temperature), ("en", 1.6, 1000, Some(2.0)));
        assert_eq!(s.tool_permissions.len(), 1);
        assert_eq!(s.shortcuts["newConversation"], "Ctrl+N");
    }
    #[test]
    fn privacy_defaults_are_conservative() {
        let s = Settings::default();
        assert!(!s.diagnostics && !s.voice_activation && !s.autostart && s.default_provider.is_none());
    }
    #[test]
    fn persists() {
        let d = tempfile::tempdir().unwrap();
        let (db, _) = Db::open(&d.path().join("s.db")).unwrap();
        let s = Settings { glow: 0.5, ..Default::default() };
        s.save(&db).unwrap();
        assert_eq!(Settings::load(&db), s);
    }
}
