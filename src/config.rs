use anyhow::{Context, Result, anyhow};
use serde::{Deserialize, Serialize};
use std::env;
use std::fs;
use std::path::PathBuf;

use crate::cli::{Cli, LocationLinkVendorArg};

const APP_NAME: &str = "inpost-points-cli";
const DEFAULT_POINTS_ENDPOINT: &str = "https://api-global-points.easypack24.net/v1/points";

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MapLinkVendor {
    Google,
    Openstreetmap,
    Apple,
    Bing,
}

impl Default for MapLinkVendor {
    fn default() -> Self {
        Self::Google
    }
}

impl From<LocationLinkVendorArg> for MapLinkVendor {
    fn from(value: LocationLinkVendorArg) -> Self {
        match value {
            LocationLinkVendorArg::Google => Self::Google,
            LocationLinkVendorArg::Openstreetmap => Self::Openstreetmap,
            LocationLinkVendorArg::Apple => Self::Apple,
            LocationLinkVendorArg::Bing => Self::Bing,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub points_endpoint: String,
    pub token: Option<String>,
    pub timeout_secs: u64,
    pub cache_ttl_secs: u64,
    pub cache_enabled: bool,
    pub default_results: u64,
    pub map_link_vendor: MapLinkVendor,
    pub auth_header: String,
    pub auth_prefix: String,
}

#[derive(Debug, Serialize)]
pub struct RedactedConfig {
    pub points_endpoint: String,
    pub token: Option<String>,
    pub timeout_secs: u64,
    pub cache_ttl_secs: u64,
    pub cache_enabled: bool,
    pub default_results: u64,
    pub map_link_vendor: MapLinkVendor,
    pub auth_header: String,
    pub auth_prefix: String,
    pub config_path: String,
    pub cache_path: String,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            points_endpoint: DEFAULT_POINTS_ENDPOINT.to_string(),
            token: None,
            timeout_secs: 20,
            cache_ttl_secs: 300,
            cache_enabled: true,
            default_results: 25,
            map_link_vendor: MapLinkVendor::Google,
            auth_header: "Authorization".to_string(),
            auth_prefix: "Bearer".to_string(),
        }
    }
}

impl AppConfig {
    pub fn load_or_default() -> Result<Self> {
        let path = Self::config_file_path()?;
        if !path.exists() {
            return Ok(Self::default());
        }

        let raw = fs::read_to_string(&path)
            .with_context(|| format!("Cannot read config file {}", path.display()))?;
        let config: Self = toml::from_str(&raw)
            .with_context(|| format!("Cannot parse config file {}", path.display()))?;
        Ok(config)
    }

    pub fn save(&self) -> Result<PathBuf> {
        let path = Self::config_file_path()?;
        let dir = path
            .parent()
            .ok_or_else(|| anyhow!("Cannot get parent for {}", path.display()))?;
        fs::create_dir_all(dir)
            .with_context(|| format!("Cannot create config directory {}", dir.display()))?;

        let serialized = toml::to_string_pretty(self)?;
        fs::write(&path, serialized)
            .with_context(|| format!("Cannot write config file {}", path.display()))?;
        Ok(path)
    }

    pub fn apply_overrides(&mut self, cli: &Cli) {
        if let Some(endpoint) = &cli.points_endpoint {
            self.points_endpoint = endpoint.clone();
        }
        if let Some(token) = &cli.token {
            self.token = Some(token.clone());
        }
        if let Some(header) = &cli.auth_header {
            self.auth_header = header.clone();
        }
        if let Some(prefix) = &cli.auth_prefix {
            self.auth_prefix = prefix.clone();
        }
        if let Some(timeout) = cli.timeout_secs {
            self.timeout_secs = timeout;
        }
        if let Some(ttl) = cli.cache_ttl_secs {
            self.cache_ttl_secs = ttl;
        }
        if let Some(default_results) = cli.default_results {
            self.default_results = default_results;
        }
        if let Some(vendor) = cli.location_link_vendor {
            self.map_link_vendor = vendor.into();
        }
        if cli.no_cache {
            self.cache_enabled = false;
        }
    }

    pub fn resolved_token(&self) -> Option<String> {
        env::var("INPOST_TOKEN").ok().or_else(|| self.token.clone())
    }

    pub fn redacted(&self) -> RedactedConfig {
        RedactedConfig {
            points_endpoint: self.points_endpoint.clone(),
            token: self.token.as_ref().map(|t| redact_token(t)),
            timeout_secs: self.timeout_secs,
            cache_ttl_secs: self.cache_ttl_secs,
            cache_enabled: self.cache_enabled,
            default_results: self.default_results,
            map_link_vendor: self.map_link_vendor,
            auth_header: self.auth_header.clone(),
            auth_prefix: self.auth_prefix.clone(),
            config_path: Self::config_file_path()
                .map(|p| p.display().to_string())
                .unwrap_or_else(|_| "<unknown>".to_string()),
            cache_path: Self::cache_dir_path()
                .map(|p| p.display().to_string())
                .unwrap_or_else(|_| "<unknown>".to_string()),
        }
    }

    pub fn config_file_path() -> Result<PathBuf> {
        let base = dirs::config_dir()
            .or_else(|| dirs::home_dir().map(|home| home.join(".config")))
            .ok_or_else(|| anyhow!("Cannot resolve config directory"))?;
        Ok(base.join(APP_NAME).join("config.toml"))
    }

    pub fn cache_dir_path() -> Result<PathBuf> {
        let base = dirs::cache_dir()
            .or_else(|| dirs::home_dir().map(|home| home.join(".cache")))
            .ok_or_else(|| anyhow!("Cannot resolve cache directory"))?;
        Ok(base.join(APP_NAME))
    }
}

fn redact_token(token: &str) -> String {
    let len = token.chars().count();
    if len <= 8 {
        return "********".to_string();
    }
    let start: String = token.chars().take(4).collect();
    let end: String = token.chars().skip(len.saturating_sub(4)).collect();
    format!("{start}…{end}")
}
