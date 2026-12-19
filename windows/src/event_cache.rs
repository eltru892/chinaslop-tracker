//! Bounded, account-isolated event caching. Only public calendar data is retained.
use crate::{events::Calendar, model::Account};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

#[derive(Default)]
pub struct EventCache {
    entries: HashMap<String, (Instant, Calendar)>,
}

pub fn cache_key(account: &Account, game: &str, server: &str) -> String {
    // Include credentials so replacing a connection cannot reuse the previous account's feed.
    let digest = Sha256::digest(format!("{}\0{}", account.hoyo_id, account.hoyo_token));
    format!("{}:{game}:{server}:{}", account.id, hex::encode(digest))
}

impl EventCache {
    pub fn get(&self, key: &str, now: Instant) -> Option<Calendar> {
        self.entries
            .get(key)
            .filter(|(at, _)| now.saturating_duration_since(*at) < Duration::from_secs(900))
            .map(|(_, calendar)| calendar.clone())
    }

    pub fn insert(&mut self, key: String, calendar: Calendar, now: Instant) {
        if !self.entries.contains_key(&key)
            && self.entries.len() >= 20
            && let Some(oldest) = self
                .entries
                .iter()
                .min_by_key(|(_, (at, _))| *at)
                .map(|(key, _)| key.clone())
        {
            self.entries.remove(&oldest);
        }
        self.entries.insert(key, (now, calendar));
    }

    pub fn remove(&mut self, key: &str) {
        self.entries.remove(key);
    }
}

/// Only cache public CDN artwork. Weekly keys expire even when a CDN reuses a URL.
pub fn art_path(url: &str) -> Option<std::path::PathBuf> {
    let parsed = reqwest::Url::parse(url).ok()?;
    if parsed.scheme() != "https"
        || !matches!(
            parsed.host_str()?,
            "upload-os-bbs.hoyolab.com"
                | "act-webstatic.hoyolab.com"
                | "act-webstatic.hoyoverse.com"
                | "act-webstatic.mihoyo.com"
                | "web-static.hg-cdn.com"
        )
    {
        return None;
    }
    static ROOT: std::sync::OnceLock<Option<std::path::PathBuf>> = std::sync::OnceLock::new();
    let root = ROOT
        .get_or_init(|| {
            directories::ProjectDirs::from("com", "ChinaslopTracker", "Rust")
                .map(|dirs| dirs.cache_dir().join("event-art"))
        })
        .as_ref()?;
    let week = chrono::Utc::now().timestamp() / 604800;
    Some(root.join(format!("{week}-{}", hex::encode(Sha256::digest(url)))))
}
pub fn save_art(path: std::path::PathBuf, bytes: &[u8]) -> std::io::Result<()> {
    use std::fs;
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _guard = LOCK.lock().unwrap_or_else(|err| err.into_inner());
    let Some(root) = path.parent() else {
        return Ok(());
    };
    if bytes.len() > 8 * 1024 * 1024 {
        return Ok(());
    }
    fs::create_dir_all(root)?;
    let temp = path.with_extension("part");
    fs::write(&temp, bytes)?;
    fs::rename(temp, &path)?;
    let mut files: Vec<_> = fs::read_dir(root)?
        .flatten()
        .filter_map(|file| {
            let name = file.path();
            let (week, hash) = name.file_name()?.to_str()?.split_once('-')?;
            if week.parse::<u64>().is_err()
                || hash.len() != 64
                || !hash.bytes().all(|b| b.is_ascii_hexdigit())
            {
                return None;
            }
            let meta = file.metadata().ok()?;
            Some((meta.modified().ok()?, meta.len(), name))
        })
        .collect();
    files.sort_unstable_by_key(|f| std::cmp::Reverse(f.0));
    let mut total = 0;
    for (i, (_, len, name)) in files.into_iter().enumerate() {
        total += len;
        if i >= 128 || total > 64 * 1024 * 1024 {
            let _ = fs::remove_file(name);
        }
    }
    Ok(())
}
