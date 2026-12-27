use crate::{db::Db, error::Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

macro_rules! settings {
    ($($(#[$m:meta])* $name:ident : $ty:ty = $default:expr),* $(,)?) => {
        #[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
        #[serde(default, rename_all = "camelCase")]
        pub struct Settings { $($(#[$m])* pub $name: $ty),* }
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
    /// The version whose news were shown last.
    seen_version: String = String::new(),
    splash: bool = true,
    sounds: bool = false,
    weather_place: String = String::new(),
    /// Cards the user has shown, hidden or folded, by name. The names belong to the interface, see src/lib/cards.ts.
    cards: BTreeMap<String, String> = BTreeMap::new(),
    /// Where the user has moved cards and sidebars. The names and the form belong to the interface, see src/lib/layout.ts.
    layout: serde_json::Value = serde_json::Value::Null,
    quick_commands: Vec<String> = ["task", "calendar", "info", "updates", "clear", "workflow"].map(String::from).to_vec(),
    // appearance
    ui_scale: f32 = 1.0,
    text_scale: f32 = 1.0,
    icon_scale: f32 = 1.0,
    tooltips: String = "full".into(),
    glow: f32 = 1.0,
    globe_quality: String = "high".into(),
    animations: bool = true,
    reduced_motion: String = "system".into(),
    high_contrast: bool = false,
    theme: String = "dark".into(),
    accent: String = "blue".into(),
    accent_hue: i32 = 0,
    font: String = "nexus".into(),
    color_vision: String = "normal".into(),
    message_width: String = "normal".into(),
    line_spacing: f32 = 1.0,
    strong_focus: bool = false,
    underline_links: bool = false,
    large_targets: bool = false,
    solid_panels: bool = false,
    announce_replies: bool = true,
    visual_alerts: bool = false,
    suggestions: bool = true,
    hardware_acceleration: bool = true,
    // assistant
    default_provider: Option<String> = None,
    default_model: Option<String> = None,
    /// Another model answers when the chosen one cannot.
    auto_switch: bool = true,
    temperature: Option<f32> = None,
    top_p: Option<f32> = None,
    max_tokens: u32 = 4096,
    context_tokens: u32 = 8192,
    effort: String = "default".into(),
    persona: String = String::new(),
    /// What the assistant should know in the conversations of a folder.
    folder_notes: BTreeMap<String, String> = BTreeMap::new(),
    assistant_name: String = String::new(),
    tone: String = "balanced".into(),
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
    stt_engine: String = "auto".into(),
    stt_model: String = "base".into(),
    stt_language: String = "auto".into(),
    /// Names and special words of the user, which speech recognition would otherwise write wrongly.
    own_words: String = String::new(),
    auto_send: bool = false,
    speak_replies: bool = false,
    /// The text of a spoken reply appears along with the voice.
    write_with_voice: bool = true,
    tts_engine: String = "auto".into(),
    /// The small window listens as soon as it opens. Off: only after a press on the round button.
    talk_listens: bool = true,
    /// Chosen voice per provider id.
    cloud_voices: BTreeMap<String, String> = BTreeMap::new(),
    /// Chosen natural online voice per language, such as "fr".
    natural_voices: BTreeMap<String, String> = BTreeMap::new(),
    tts_voice: String = String::new(),
    tts_rate: f32 = 1.0,
    voice_mode: String = "toggle".into(),
    /// Dictated words are written without filler words and with punctuation.
    dictation_clean: bool = true,
    voice_activation: bool = false,
    /// The narrow sidebar opens while the pointer is on it.
    rail_hover: bool = true,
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
    /// "auto" downloads and installs, "download" waits for a click, "notify" only tells.
    update_mode: String = "auto".into(),
    /// Keep the two global shortcuts working while NEXUS is closed.
    background_shortcuts: bool = true,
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
        ("openApp", "Alt+N"),
        ("quickAssistant", "Ctrl+Alt+Space"),
        ("conversationMode", "Ctrl+Shift+M"),
        ("speakReplies", "Ctrl+Shift+V"),
        ("readLast", "Ctrl+Shift+R"),
        ("copyLast", "Ctrl+Shift+C"),
        ("regenerate", "Ctrl+Shift+G"),
        ("privateChat", "Ctrl+Shift+N"),
        ("findInChat", "Ctrl+F"),
        ("nextChat", "Ctrl+PageDown"),
        ("previousChat", "Ctrl+PageUp"),
        ("focusComposer", "Ctrl+I"),
        ("attach", "Ctrl+O"),
        ("screenshot", "Ctrl+Shift+S"),
        ("models", "Ctrl+Shift+P"),
        ("newTask", "Ctrl+T"),
        ("calendar", "Ctrl+Shift+D"),
        ("workspace", "Ctrl+Shift+W"),
        ("briefing", "Ctrl+B"),
        ("focusTimer", "Ctrl+Shift+F"),
        ("insights", "Ctrl+Shift+I"),
        ("theme", "Ctrl+Shift+L"),
        ("sidebar", "Ctrl+\\"),
        ("fullscreen", "F11"),
        ("zoomIn", "Ctrl+="),
        ("zoomOut", "Ctrl+-"),
        ("zoomReset", "Ctrl+0"),
        ("cheatSheet", "Ctrl+/"),
        ("help", "F1"),
        // Everywhere in Windows. Letters that few keyboards use together with AltGr.
        ("talkAnywhere", "Ctrl+Alt+T"),
        ("askScreen", "Ctrl+Alt+G"),
        ("askClipboard", "Ctrl+Alt+V"),
        ("quickNote", "Ctrl+Alt+K"),
        ("quickTask", "Ctrl+Alt+J"),
        ("briefingAnywhere", "Ctrl+Alt+B"),
        ("focusAnywhere", "Ctrl+Alt+F"),
        ("systemAnywhere", "Ctrl+Alt+Y"),
        ("saveScreenshot", "Ctrl+Alt+S"),
        ("muteSound", "Ctrl+Alt+D"),
        ("playPause", "Ctrl+Alt+P"),
        ("keepOnTop", "Ctrl+Alt+H"),
        ("stopVoice", "Ctrl+Alt+X"),
        ("dictateAnywhere", "Ctrl+Alt+M"),
        ("writeTools", "Ctrl+Alt+W"),
        // Conversation
        ("pasteCopied", "Alt+V"),
        ("stopReply", "Ctrl+Shift+X"),
        ("firstMessage", "Alt+Home"),
        ("lastMessage", "Alt+End"),
        ("allChats", "Ctrl+H"),
        ("renameChat", "F2"),
        ("pinChat", "Ctrl+Shift+U"),
        ("moveChat", "Alt+M"),
        ("exportChat", "Ctrl+E"),
        ("deleteChat", "Ctrl+Shift+Delete"),
        ("compareModels", "Alt+C"),
        // the last reply
        ("editLast", "Ctrl+Shift+E"),
        ("saveLast", "Ctrl+D"),
        ("noteLast", "Ctrl+Shift+J"),
        ("tasksLast", "Ctrl+Shift+T"),
        ("branchLast", "Ctrl+Shift+B"),
        ("shorter", "Alt+1"),
        ("simpler", "Alt+2"),
        ("deeper", "Alt+3"),
        ("whatNext", "Alt+4"),
        ("translateLast", "Alt+5"),
        // voice
        ("faster", "Alt+."),
        ("slower", "Alt+,"),
        ("writeAlong", "Alt+W"),
        ("handsFree", "Alt+H"),
        // screens
        ("nextScreen", "Ctrl+Tab"),
        ("previousScreen", "Ctrl+Shift+Tab"),
        ("providerSettings", "Alt+Shift+P"),
        ("localSettings", "Alt+Shift+M"),
        ("voiceSettings", "Alt+Shift+V"),
        ("lookSettings", "Alt+Shift+A"),
        ("accessSettings", "Alt+Shift+E"),
        ("privacySettings", "Alt+Shift+S"),
        ("keySettings", "Alt+Shift+K"),
        // tools
        ("newNote", "Ctrl+Shift+A"),
        ("notes", "Alt+J"),
        ("reminders", "Alt+R"),
        ("prompts", "Alt+P"),
        ("savedMessages", "Alt+S"),
        ("workflows", "Alt+L"),
        ("documents", "Alt+D"),
        ("meeting", "Alt+Z"),
        // this computer
        ("health", "Ctrl+Shift+H"),
        ("systemCheck", "Alt+X"),
        ("systemInfo", "Alt+Q"),
        ("processList", "Alt+T"),
        ("batteryInfo", "Alt+B"),
        ("networkInfo", "Alt+K"),
        ("diskInfo", "Alt+U"),
        ("temperatureInfo", "Alt+E"),
        ("systemLogs", "Alt+Y"),
        ("connection", "Alt+O"),
        ("filterActivity", "Alt+F"),
        // view
        ("textLarger", "Alt+="),
        ("textSmaller", "Alt+-"),
        ("textNormal", "Alt+0"),
        ("iconsLarger", "Alt+PageUp"),
        ("iconsSmaller", "Alt+PageDown"),
        ("cards", "Alt+A"),
        ("sideColumn", "Alt+\\"),
        ("sidebarSide", "Alt+Shift+B"),
        ("sidebarFree", "Alt+Shift+F"),
        ("resetLayout", "Alt+Shift+R"),
        ("accent", "Alt+Shift+L"),
        ("highContrast", "Alt+Shift+C"),
        // help and window
        ("tour", "Alt+Shift+T"),
        ("news", "Alt+Shift+N"),
        ("updates", "Alt+Shift+U"),
        ("quit", "Ctrl+Q"),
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
        if !crate::languages::known(&self.language) {
            self.language = "en".into();
        }
        one_of(&mut self.start_screen, &["dashboard", "assistant", "system", "activity"]);
        one_of(&mut self.globe_quality, &["high", "balanced", "static", "off"]);
        one_of(&mut self.reduced_motion, &["system", "on", "off"]);
        one_of(&mut self.effort, &["default", "low", "medium", "high"]);
        // An engine is a fixed name or the id of a provider.
        for e in [&mut self.stt_engine, &mut self.tts_engine] {
            if e.is_empty() || e.len() > 80 || !e.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
                *e = "auto".into();
            }
        }
        one_of(&mut self.theme, &["dark", "midnight", "light", "system"]);
        one_of(&mut self.accent, &["blue", "teal", "green", "violet", "magenta", "amber", "custom"]);
        one_of(&mut self.font, &["nexus", "system", "readable", "dyslexic"]);
        one_of(&mut self.color_vision, &["normal", "redgreen", "blueyellow", "mono"]);
        one_of(&mut self.message_width, &["normal", "wide", "full"]);
        one_of(&mut self.tone, &["balanced", "concise", "friendly", "professional", "teacher", "creative"]);
        one_of(&mut self.update_mode, &["auto", "download", "notify"]);
        self.accent_hue = self.accent_hue.rem_euclid(360);
        self.line_spacing = clamp_f(self.line_spacing, 1.0, 1.8, 1.0);
        self.assistant_name.truncate(floor_char(&self.assistant_name, 24));
        self.weather_place.truncate(floor_char(&self.weather_place, 80));
        self.quick_commands.truncate(12);
        self.cards.retain(|k, v| k.len() <= 40 && matches!(v.as_str(), "on" | "off" | "fold"));
        self.natural_voices.retain(|k, v| k.len() <= 8 && v.len() <= 120);
        // The interface checks the content. Here only the size matters, so that a mistake cannot fill the database.
        if !self.layout.is_object() || self.layout.to_string().len() > 20_000 {
            self.layout = serde_json::Value::Null;
        }
        one_of(&mut self.tooltips, &["full", "short", "off"]);
        one_of(&mut self.stt_model, &["base", "tiny", "small"]);
        one_of(&mut self.voice_mode, &["toggle", "hold"]);
        one_of(&mut self.temp_unit, &["C", "F"]);
        one_of(&mut self.keep_alive, &["5m", "0", "30m", "2h", "-1"]);
        self.ui_scale = clamp_f(self.ui_scale, 0.5, 3.0, 1.0);
        self.text_scale = clamp_f(self.text_scale, 0.8, 2.0, 1.0);
        self.icon_scale = clamp_f(self.icon_scale, 0.8, 1.6, 1.0);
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
        self.own_words.truncate(floor_char(&self.own_words, 600));
        self.folder_notes.retain(|k, v| !k.trim().is_empty() && k.len() <= 200 && !v.trim().is_empty());
        self.folder_notes.values_mut().for_each(|v| v.truncate(floor_char(v, 8000)));
        self.user_name.truncate(floor_char(&self.user_name, 60));
        self.tool_permissions.retain(|_, v| matches!(v.as_str(), "allow" | "ask" | "deny"));
        // A shortcut that is new in this version must not take keys the user has given to something else.
        for (k, v) in default_shortcuts() {
            if !self.shortcuts.contains_key(&k) {
                let taken = self.shortcuts.values().any(|x| x.eq_ignore_ascii_case(&v));
                self.shortcuts.insert(k, if taken { String::new() } else { v });
            }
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
        assert_eq!((s.language.as_str(), s.ui_scale, s.poll_ms, s.temperature), ("en", 3.0, 1000, Some(2.0)));
        assert_eq!(s.tool_permissions.len(), 1);
        assert_eq!(s.shortcuts["newConversation"], "Ctrl+N");
    }
    #[test]
    fn new_shortcuts_respect_the_users_own() {
        let s: Settings = serde_json::from_str(r#"{"shortcuts":{"search":"Alt+N"},"sttEngine":"../x","quickCommands":["a","b","c","d","e","f","g"]}"#).unwrap();
        let s = s.sanitize();
        assert_eq!((s.shortcuts["search"].as_str(), s.shortcuts["openApp"].as_str(), s.stt_engine.as_str(), s.quick_commands.len()), ("Alt+N", "", "auto", 7));
        let d = default_shortcuts();
        let mut all: Vec<_> = d.values().collect();
        all.sort();
        all.dedup();
        assert_eq!(all.len(), d.len(), "two actions share a shortcut");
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
