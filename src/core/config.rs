// Copyright 2026 Metastacks LLC
// SPDX-License-Identifier: Apache-2.0

use anyhow::Result;
use serde::Deserialize;
use std::path::PathBuf;

#[derive(Debug, Deserialize, Default)]
pub struct SklzConfig {
    #[serde(default)]
    pub security: SecurityConfig,
}

#[derive(Debug, Deserialize)]
pub struct SecurityConfig {
    #[serde(default = "default_true")]
    pub auto_scan: bool,
    pub blocklist_url: Option<String>,
    #[serde(default = "default_true")]
    pub reputation_check: bool,
    #[serde(default = "default_cache_ttl")]
    pub cache_ttl_hours: u64,
}

impl Default for SecurityConfig {
    fn default() -> Self {
        Self {
            auto_scan: true,
            blocklist_url: None,
            reputation_check: true,
            cache_ttl_hours: 24,
        }
    }
}

fn default_true() -> bool { true }
fn default_cache_ttl() -> u64 { 24 }

/// Load config from ~/.config/sklz/config.toml, returning defaults if not found.
pub fn load_config() -> Result<SklzConfig> {
    let path = config_path();
    if path.exists() {
        let content = std::fs::read_to_string(&path)?;
        let config: SklzConfig = toml::from_str(&content)?;
        Ok(config)
    } else {
        Ok(SklzConfig::default())
    }
}

fn config_path() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("~/.config"))
        .join("sklz")
        .join("config.toml")
}