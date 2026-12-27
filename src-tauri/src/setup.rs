//! What NEXUS still needs before it can answer, and doing it for the user: using what is already there, connecting a
//! key the user pastes, or installing the light engine. Downloads begin only after a press on a button that names their size.
use crate::{
    activity, chat, credentials,
    db::now,
    download, engine,
    error::{Error, Result},
    here, local, monitor, natural,
    providers::{self, Config},
    speech,
    state::AppState,
    switch::{self, Choice},
    voice,
};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use tokio_util::sync::CancellationToken;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Setup {
    /// A model is chosen and everything it needs is there.
    pub ready: bool,
    pub model: Option<String>,
    pub service: Option<String>,
    pub local: bool,
    pub internet: bool,
    pub local_only: bool,
    pub offers: Vec<engine::Offer>,
    /// A download that was interrupted and goes on by itself.
    pub wish: Option<String>,
    /// Speech can be recognised: online, or by the engine on this computer.
    pub hears: bool,
    pub hears_size: u64,
    pub speaks: bool,
    pub disk_free: u64,
}

fn usable(st: &AppState) -> Option<(Config, String)> {
    let s = st.cfg();
    let (p, m) = (s.default_provider?, s.default_model?);
    let c = chat::provider_config(st, &p).ok()?;
    let there = if c.kind == engine::ID { engine::installed(st).iter().any(|x| x.id == m) } else { chat::has_key(&c) };
    there.then_some((c, m))
}
pub async fn check(app: &AppHandle) -> Result<Setup> {
    let st = app.state::<AppState>();
    let h = tauri::async_runtime::spawn_blocking(crate::hardware::read).await??;
    let u = usable(&st);
    let v = voice::status(&st);
    let internet = monitor::internet();
    let o = speech::options(&st)?;
    Ok(Setup {
        ready: u.is_some(),
        local: u.as_ref().is_some_and(|u| u.0.is_local()),
        service: u.as_ref().map(|u| u.0.name.clone()),
        model: u.map(|u| u.1),
        internet,
        local_only: st.cfg().local_only,
        offers: engine::offers(&st, &h),
        wish: engine::wish(&st),
        hears: v.ready || o.hears.is_some(),
        hears_size: v.download_size,
        speaks: here::any(&st) || o.speaks.is_some() || natural::possible(&st),
        disk_free: download::free_space(&st.data_dir),
    })
}

/// Uses what is already on this computer or already connected. Downloads nothing and sends no message of the user.
pub async fn find(app: &AppHandle) -> Result<Option<Choice>> {
    let st = app.state::<AppState>();
    if usable(&st).is_some() {
        return Ok(None);
    }
    if let Some(m) = engine::installed(&st).last() {
        engine::choose(app, m.id)?;
        return Ok(Some(Choice { provider: engine::ID.into(), service: "NEXUS".into(), model: m.id.into(), local: true }));
    }
    let mut found = None;
    if !st.cfg().local_only {
        for c in chat::provider_configs(&st)?.into_iter().filter(|c| !c.is_local() && chat::has_key(c)) {
            if let Some(m) = switch::best_of(&st, &c.id).await.into_iter().next() {
                found = Some(Choice { provider: c.id, service: c.name, model: m, local: false });
                break;
            }
        }
    }
    if found.is_none() {
        found = installed(app).await?;
    }
    if let Some(c) = &found {
        activate(app, &c.provider, &c.model)?;
        activity::info(app, "nexus", "model", "chip", "AI model found and chosen", format!("{} ({})", c.model, c.service));
    }
    Ok(found)
}
async fn installed(app: &AppHandle) -> Result<Option<Choice>> {
    let st = app.state::<AppState>();
    let mut all = vec![];
    for r in local::discover(app, st.cfg().auto_start_runtime).await?.runtimes {
        let models: Vec<_> = r.models.into_iter().filter(|m| m.local && switch::talks(&m.id)).collect();
        if models.is_empty() {
            continue;
        }
        let same = |c: &Config| c.base_url.trim_end_matches("/v1") == r.base_url.trim_end_matches("/v1");
        let id = match chat::provider_configs(&st)?.into_iter().find(same) {
            Some(c) => c.id,
            None => insert(&st, &r.kind, &r.name, &r.base_url)?,
        };
        chat::cache_caps(&st, &id, &models);
        all.extend(models.into_iter().map(|m| { let c = Choice { provider: id.clone(), service: r.name.clone(), model: m.id.clone(), local: true }; (m, c) }));
    }
    switch::order_local(&mut all, false, st.snap().map_or(8_000_000_000, |s| s.mem_total) as f64);
    Ok(all.into_iter().next().map(|x| x.1))
}
fn insert(st: &AppState, kind: &str, name: &str, url: &str) -> Result<String> {
    let mut c = Config { id: format!("{kind}-{}", now()), kind: kind.into(), name: name.into(), base_url: url.into() };
    c.validate()?;
    st.db.lock().execute("INSERT INTO providers(id,kind,name,base_url,created_at) VALUES(?1,?2,?3,?4,?5)", (&c.id, &c.kind, &c.name, &c.base_url, now()))?;
    Ok(c.id)
}
fn activate(app: &AppHandle, provider: &str, model: &str) -> Result<()> {
    let mut s = app.state::<AppState>().cfg();
    (s.default_provider, s.default_model) = (Some(provider.into()), Some(model.into()));
    crate::apply_settings(app, s)?;
    app.emit("changed", "models")?;
    Ok(())
}

/// Services say by the beginning of a key whose key it is, so nobody has to know what an endpoint is.
fn service(key: &str) -> Option<(&'static str, &'static str, &'static str)> {
    let k = key.trim();
    let known = |kind: &str| providers::KINDS.iter().find(|x| x.0 == kind).map(|x| (x.0, x.1, x.2));
    match k {
        _ if k.starts_with("AIza") || k.starts_with("AQ.") => known("gemini"),
        _ if k.starts_with("sk-ant-") => known("anthropic"),
        _ if k.starts_with("sk-or-") => Some(("compatible", "OpenRouter", "https://openrouter.ai/api/v1")),
        _ if k.starts_with("sk-proj-") || k.starts_with("sk-svcacct-") || (k.starts_with("sk-") && k.len() > 45) => known("openai"),
        _ if k.starts_with("gsk_") => Some(("compatible", "Groq", "https://api.groq.com/openai/v1")),
        _ if k.starts_with("xai-") => Some(("compatible", "xAI Grok", "https://api.x.ai/v1")),
        _ if k.starts_with("csk-") => Some(("compatible", "Cerebras", "https://api.cerebras.ai/v1")),
        _ => None,
    }
}
/// Takes a key, finds out whose it is, tries it with a real question, and only then keeps it.
pub async fn connect(app: &AppHandle, key: &str) -> Result<Choice> {
    let st = app.state::<AppState>();
    let key = key.trim().trim_matches(['"', '\'']);
    if key.is_empty() {
        return Err(Error::invalid("Paste the key first."));
    }
    let (kind, name, url) = service(key).ok_or_else(|| Error::invalid("NEXUS does not recognise this key. Copy it again completely. Keys of other services can be added in Settings, AI Providers."))?;
    let old = chat::provider_configs(&st)?.into_iter().find(|c| c.kind == kind && c.base_url == url);
    let before = old.as_ref().and_then(|c| credentials::get(&c.id).ok().flatten());
    let id = match &old {
        Some(c) => c.id.clone(),
        None => insert(&st, kind, name, url)?,
    };
    let r = async {
        credentials::set(&id, key)?;
        renew(&st);
        attempt(app, &id).await
    }
    .await;
    match r {
        Ok(model) => {
            activate(app, &id, &model)?;
            activity::info(app, "user", "model", "key", "AI provider connected", format!("{name}, {model}"));
            Ok(Choice { provider: id, service: name.into(), model, local: false })
        }
        Err(e) => {
            // A key that does not work must not replace one that did.
            match before {
                Some(k) => credentials::set(&id, &k)?,
                None => credentials::delete(&id)?,
            }
            if old.is_none() {
                st.db.lock().execute("DELETE FROM providers WHERE id=?1", [&id])?;
            }
            renew(&st);
            let _ = app.emit("changed", "models");
            Err(e)
        }
    }
}
fn renew(st: &AppState) {
    st.model_cache.lock().unwrap_or_else(|p| p.into_inner()).clear();
    st.speech_models.lock().unwrap_or_else(|p| p.into_inner()).clear();
    st.model_lists.lock().unwrap_or_else(|p| p.into_inner()).clear();
    switch::forget(st);
    speech::forget(st);
}
async fn attempt(app: &AppHandle, id: &str) -> Result<String> {
    let st = app.state::<AppState>();
    let (cfg, p) = chat::connect(&st, id)?;
    let list = p.models().await?;
    chat::cache_caps(&st, id, &list);
    let models = switch::best_of(&st, id).await;
    let first = models.first().cloned().ok_or_else(|| Error::provider("model_not_found", format!("{} offers no model for this key.", cfg.name)))?;
    let mut last = None;
    for m in models.iter().take(4) {
        match chat::ask_with(app, id, m, "Reply with the word ready.", 200, &CancellationToken::new()).await {
            Ok(_) => return Ok(m.clone()),
            // A wrong key is wrong for every model.
            Err(e) if matches!(e.code(), "auth" | "network" | "denied") => return Err(e),
            Err(e) => last = Some(e),
        }
    }
    // An overloaded service says nothing about the key. It has been accepted, so it is kept.
    match last {
        Some(e) if matches!(e.code(), "unavailable" | "timeout" | "rate_limited" | "empty") => Ok(first),
        Some(e) => Err(e),
        None => Ok(first),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn keys_say_whose_they_are() {
        let who = |k: &str| service(k).map(|x| x.1);
        assert_eq!(who(" AIzaSyExample0123456789 "), Some("Google Gemini"));
        assert_eq!(who("AQ.Ab8RN6example"), Some("Google Gemini"));
        assert_eq!((who("sk-ant-api03-x"), who("sk-or-v1-x"), who("sk-proj-x"), who("gsk_x")), (Some("Anthropic Claude"), Some("OpenRouter"), Some("OpenAI"), Some("Groq")));
        // Short keys that begin with sk- belong to several services. Guessing would show the key to a stranger.
        assert_eq!((who("sk-0123456789abcdef0123456789abcdef"), who("hello"), who("")), (None, None, None));
        for k in ["AIza", "sk-ant-", "gsk_", "xai-", "csk-", "sk-or-"] {
            let (kind, name, url) = service(k).unwrap();
            assert!(Config { id: "x".into(), kind: kind.into(), name: name.into(), base_url: url.into() }.validate().is_ok());
        }
    }
}
