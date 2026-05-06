use anyhow::{Result, anyhow};
use reqwest::Client;
use reqwest::header::{HeaderName, HeaderValue};
use std::time::Duration;

use crate::cache::{CacheStore, make_cache_key};
use crate::config::AppConfig;

#[derive(Clone)]
pub struct ApiClient {
    http: Client,
    config: AppConfig,
    cache: CacheStore,
}

impl ApiClient {
    pub fn new(config: AppConfig, cache_dir: std::path::PathBuf) -> Result<Self> {
        let http = Client::builder()
            .timeout(Duration::from_secs(config.timeout_secs))
            .build()?;

        Ok(Self {
            http,
            config,
            cache: CacheStore::new(cache_dir),
        })
    }

    pub async fn get_points(&self, query: &[(String, String)], use_cache: bool) -> Result<String> {
        let cache_allowed = use_cache && self.config.cache_enabled;
        let key = make_cache_key("GET", &self.config.points_endpoint, query);

        if cache_allowed && let Some(body) = self.cache.get(&key, self.config.cache_ttl_secs)? {
            return Ok(body);
        }

        let mut request = self
            .http
            .get(&self.config.points_endpoint)
            .header("Accept", "application/json")
            .query(query);

        if let Some(token) = self.config.resolved_token() {
            let name = HeaderName::from_bytes(self.config.auth_header.as_bytes())?;
            let auth_value = if self.config.auth_prefix.trim().is_empty() {
                token
            } else {
                format!("{} {}", self.config.auth_prefix.trim(), token)
            };
            let value = HeaderValue::from_str(&auth_value)?;
            request = request.header(name, value);
        }

        let response = request.send().await?;
        let status = response.status();
        let body = response.text().await?;

        if !status.is_success() {
            return Err(anyhow!("Points API returned {status}: {body}"));
        }

        if cache_allowed {
            let _ = self
                .cache
                .put(&key, &self.config.points_endpoint, status.as_u16(), &body);
        }

        Ok(body)
    }
}
