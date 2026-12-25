use crate::{db::Db, monitor::Snapshot, settings::Settings};
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Mutex, RwLock,
    },
};
use tokio::sync::oneshot;
use tokio_util::sync::CancellationToken;

/// Where the answer goes, and what is allowed from then on if the user says so for the whole conversation.
pub type Approval = (oneshot::Sender<bool>, Option<(i64, String)>);

pub struct AppState {
    pub db: Db,
    pub data_dir: PathBuf,
    pub settings: RwLock<Settings>,
    pub snapshot: RwLock<Option<Snapshot>>,
    pub recent: RwLock<std::collections::VecDeque<Snapshot>>,
    pub http: reqwest::Client,
    pub jobs: Mutex<HashMap<String, CancellationToken>>,
    pub approvals: Mutex<HashMap<u64, Approval>>,
    /// Milliseconds a reply has waited for the user's permission. They say nothing about the speed of a model.
    pub waits: Mutex<HashMap<i64, i64>>,
    /// What a window should do once it has loaded, by window name.
    pub pending: Mutex<HashMap<String, String>>,
    pub next_id: AtomicU64,
    /// Sampling slows down while no window can show the result.
    pub visible: AtomicBool,
    pub runtime: Mutex<Option<crate::local::OwnedRuntime>>,
    pub model_cache: Mutex<HashMap<String, crate::providers::Caps>>,
    /// Models that failed a moment ago, until when they are left alone, and why. See `switch`.
    pub resting: Mutex<HashMap<String, (std::time::Instant, String)>>,
    /// The model that answers in place of the chosen one: key of the chosen one, and who helps out.
    pub stand_in: Mutex<Option<(String, crate::switch::Choice)>>,
    pub model_lists: Mutex<HashMap<String, (std::time::Instant, Vec<crate::providers::ModelInfo>)>>,
    /// Files the user chose in the file window of Windows, or that NEXUS has made. They may be used until NEXUS closes.
    /// The next field holds actions the user has allowed for the rest of a conversation, or whole groups of them.
    pub picked: Mutex<std::collections::HashSet<PathBuf>>,
    pub grants: Mutex<std::collections::HashSet<(i64, String)>>,
    /// Model ids per provider, asked for once per session by the speech module.
    pub speech_models: Mutex<HashMap<String, Vec<String>>>,
    /// Voices of services that have reached their limit, until when.
    pub speech_rest: Mutex<HashMap<String, std::time::Instant>>,
    /// A verified installer that waits for the application to close.
    pub update: Mutex<Option<crate::updates::Ready>>,
    /// Started only for the quick assistant, with the main window never shown.
    pub quick_only: AtomicBool,
    /// End of the running focus session in milliseconds, or 0.
    pub focus_until: std::sync::atomic::AtomicI64,
}

impl AppState {
    pub fn new(db: Db, data_dir: PathBuf) -> Self {
        let settings = Settings::load(&db);
        let http = reqwest::Client::builder()
            .user_agent(concat!("NEXUS/", env!("CARGO_PKG_VERSION")))
            .connect_timeout(std::time::Duration::from_secs(10))
            .read_timeout(std::time::Duration::from_secs(180))
            .build()
            .expect("HTTP client configuration is static");
        Self {
            db,
            data_dir,
            settings: RwLock::new(settings),
            snapshot: RwLock::new(None),
            recent: RwLock::new(Default::default()),
            http,
            jobs: Default::default(),
            approvals: Default::default(),
            waits: Default::default(),
            pending: Default::default(),
            next_id: AtomicU64::new(1),
            visible: AtomicBool::new(true),
            runtime: Mutex::new(None),
            model_cache: Default::default(),
            resting: Default::default(),
            stand_in: Default::default(),
            model_lists: Default::default(),
            picked: Default::default(),
            grants: Default::default(),
            speech_models: Default::default(),
            speech_rest: Default::default(),
            update: Default::default(),
            quick_only: AtomicBool::new(false),
            focus_until: Default::default(),
        }
    }
    pub fn cfg(&self) -> Settings {
        self.settings.read().unwrap_or_else(|p| p.into_inner()).clone()
    }
    pub fn id(&self) -> u64 {
        self.next_id.fetch_add(1, Ordering::Relaxed)
    }
    pub fn snap(&self) -> Option<Snapshot> {
        self.snapshot.read().unwrap_or_else(|p| p.into_inner()).clone()
    }
    /// Registers a cancellable job. Starting a job under a live name cancels the earlier one.
    pub fn begin_job(&self, name: &str) -> CancellationToken {
        let t = CancellationToken::new();
        if let Some(old) = self.jobs.lock().unwrap_or_else(|p| p.into_inner()).insert(name.to_string(), t.clone()) {
            old.cancel();
        }
        t
    }
    pub fn end_job(&self, name: &str) {
        self.jobs.lock().unwrap_or_else(|p| p.into_inner()).remove(name);
    }
    pub fn cancel_job(&self, name: &str) -> bool {
        match self.jobs.lock().unwrap_or_else(|p| p.into_inner()).remove(name) {
            Some(t) => {
                t.cancel();
                true
            }
            None => false,
        }
    }
}
