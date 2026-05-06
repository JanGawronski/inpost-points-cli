use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Serialize)]
pub struct CacheStats {
    pub path: String,
    pub entries: u64,
    pub bytes: u64,
}

#[derive(Debug, Serialize, Deserialize)]
struct CacheEntry {
    created_at_epoch_secs: u64,
    status: u16,
    url: String,
    body: String,
}

#[derive(Debug, Clone)]
pub struct CacheStore {
    root: PathBuf,
}

impl CacheStore {
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }

    pub fn get(&self, key: &str, ttl_secs: u64) -> Result<Option<String>> {
        let path = self.entry_path(key);
        if !path.exists() {
            return Ok(None);
        }

        let raw =
            fs::read_to_string(&path).with_context(|| format!("Cannot read {}", path.display()))?;
        let entry: CacheEntry = serde_json::from_str(&raw)
            .with_context(|| format!("Cannot parse {}", path.display()))?;

        let now = now_epoch_secs()?;
        let expired = now.saturating_sub(entry.created_at_epoch_secs) > ttl_secs;
        if expired {
            let _ = fs::remove_file(&path);
            return Ok(None);
        }

        Ok(Some(entry.body))
    }

    pub fn put(&self, key: &str, url: &str, status: u16, body: &str) -> Result<()> {
        fs::create_dir_all(&self.root)
            .with_context(|| format!("Cannot create cache dir {}", self.root.display()))?;

        let entry = CacheEntry {
            created_at_epoch_secs: now_epoch_secs()?,
            status,
            url: url.to_string(),
            body: body.to_string(),
        };
        let serialized = serde_json::to_string(&entry)?;
        let path = self.entry_path(key);
        fs::write(&path, serialized).with_context(|| format!("Cannot write {}", path.display()))?;
        Ok(())
    }

    pub fn clear(&self) -> Result<u64> {
        if !self.root.exists() {
            return Ok(0);
        }

        let mut removed = 0;
        for file in list_cache_files(&self.root)? {
            fs::remove_file(&file)
                .with_context(|| format!("Cannot remove cache file {}", file.display()))?;
            removed += 1;
        }
        Ok(removed)
    }

    pub fn prune(&self, ttl_secs: u64) -> Result<u64> {
        if !self.root.exists() {
            return Ok(0);
        }

        let mut removed = 0;
        let now = now_epoch_secs()?;

        for file in list_cache_files(&self.root)? {
            let remove = match fs::read_to_string(&file) {
                Ok(raw) => match serde_json::from_str::<CacheEntry>(&raw) {
                    Ok(entry) => now.saturating_sub(entry.created_at_epoch_secs) > ttl_secs,
                    Err(_) => true,
                },
                Err(_) => true,
            };

            if remove {
                fs::remove_file(&file)
                    .with_context(|| format!("Cannot remove cache file {}", file.display()))?;
                removed += 1;
            }
        }

        Ok(removed)
    }

    pub fn stats(&self) -> Result<CacheStats> {
        if !self.root.exists() {
            return Ok(CacheStats {
                path: self.root.display().to_string(),
                entries: 0,
                bytes: 0,
            });
        }

        let mut entries = 0;
        let mut bytes = 0;

        for file in list_cache_files(&self.root)? {
            let meta = fs::metadata(&file)
                .with_context(|| format!("Cannot read metadata for {}", file.display()))?;
            entries += 1;
            bytes += meta.len();
        }

        Ok(CacheStats {
            path: self.root.display().to_string(),
            entries,
            bytes,
        })
    }

    fn entry_path(&self, key: &str) -> PathBuf {
        self.root.join(format!("{key}.json"))
    }
}

pub fn make_cache_key(method: &str, endpoint: &str, query: &[(String, String)]) -> String {
    let mut sorted = query.to_vec();
    sorted.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    let query_string = sorted
        .iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect::<Vec<_>>()
        .join("&");
    let canonical = format!("{method} {endpoint}?{query_string}");

    let mut hasher = Sha256::new();
    hasher.update(canonical.as_bytes());
    let digest = hasher.finalize();
    format!("{digest:x}")
}

fn now_epoch_secs() -> Result<u64> {
    Ok(SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs())
}

fn list_cache_files(root: &Path) -> Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    for entry in fs::read_dir(root).with_context(|| format!("Cannot read {}", root.display()))? {
        let entry = entry?;
        let path = entry.path();
        if path.is_file() {
            files.push(path);
        }
    }
    Ok(files)
}
