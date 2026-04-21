// Copyright 2026 Metastacks LLC
// SPDX-License-Identifier: Apache-2.0

//! Read-only access to Claude Code's native plugin management files.

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Claude Code's installed_plugins.json format (version 2)
#[derive(Debug, Serialize, Deserialize)]
pub struct InstalledPluginsFile {
    pub version: u64,
    pub plugins: BTreeMap<String, Vec<InstalledPluginEntry>>,
}

/// A single installation record for a plugin
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledPluginEntry {
    pub scope: String,
    pub install_path: String,
    pub version: String,
    pub installed_at: String,
    pub last_updated: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub git_commit_sha: Option<String>,
}

/// Claude Code's known_marketplaces.json format
/// Keys are marketplace names, values are marketplace config
#[derive(Debug, Serialize, Deserialize)]
pub struct KnownMarketplacesFile(pub BTreeMap<String, KnownMarketplaceEntry>);

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KnownMarketplaceEntry {
    pub source: MarketplaceSourceInfo,
    pub install_location: String,
    pub last_updated: String,
    #[serde(default)]
    pub auto_update: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MarketplaceSourceInfo {
    pub source: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repo: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
}

/// A Claude Code profile (e.g. ~/.claude, ~/.claude-redhat)
#[derive(Debug, Clone)]
pub struct ClaudeProfile {
    pub name: String,
    pub config_dir: PathBuf,
}

impl ClaudeProfile {
    pub fn plugins_dir(&self) -> PathBuf {
        self.config_dir.join("plugins")
    }

    pub fn installed_plugins_path(&self) -> PathBuf {
        self.plugins_dir().join("installed_plugins.json")
    }

    pub fn known_marketplaces_path(&self) -> PathBuf {
        self.plugins_dir().join("known_marketplaces.json")
    }

    pub fn plugin_cache_dir(&self) -> PathBuf {
        self.plugins_dir().join("cache")
    }

    pub fn plugin_local_dir(&self) -> PathBuf {
        self.plugins_dir().join("local")
    }

    pub fn marketplaces_dir(&self) -> PathBuf {
        self.plugins_dir().join("marketplaces")
    }
}

/// Read installed_plugins.json from a Claude Code profile
pub fn read_installed_plugins(profile: &ClaudeProfile) -> Result<InstalledPluginsFile> {
    let path = profile.installed_plugins_path();
    if !path.exists() {
        return Ok(InstalledPluginsFile {
            version: 2,
            plugins: BTreeMap::new(),
        });
    }
    let content = std::fs::read_to_string(&path)
        .with_context(|| format!("Failed to read {}", path.display()))?;
    let file: InstalledPluginsFile = serde_json::from_str(&content)
        .with_context(|| format!("Failed to parse {}", path.display()))?;
    Ok(file)
}

/// Read known_marketplaces.json from a Claude Code profile
pub fn read_known_marketplaces(profile: &ClaudeProfile) -> Result<KnownMarketplacesFile> {
    let path = profile.known_marketplaces_path();
    if !path.exists() {
        return Ok(KnownMarketplacesFile(BTreeMap::new()));
    }
    let content = std::fs::read_to_string(&path)
        .with_context(|| format!("Failed to read {}", path.display()))?;
    let file: KnownMarketplacesFile = serde_json::from_str(&content)
        .with_context(|| format!("Failed to parse {}", path.display()))?;
    Ok(file)
}

/// Discover all Claude Code profiles on the system
/// Looks for ~/.claude, ~/.claude-*, and CLAUDE_CONFIG_DIR
pub fn discover_profiles() -> Vec<ClaudeProfile> {
    let mut profiles = Vec::new();

    let home = match std::env::var("HOME").ok().map(PathBuf::from).or_else(dirs::home_dir) {
        Some(h) => h,
        None => return profiles,
    };

    // Check CLAUDE_CONFIG_DIR first
    if let Ok(config_dir) = std::env::var("CLAUDE_CONFIG_DIR") {
        let path = PathBuf::from(&config_dir);
        if path.exists() && has_claude_markers(&path) {
            let name = path.file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| "claude-code".to_string());
            profiles.push(ClaudeProfile { name, config_dir: path });
        }
    }

    // Scan home directory for .claude and .claude-* directories
    if let Ok(entries) = std::fs::read_dir(&home) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            let path = entry.path();

            if !path.is_dir() {
                continue;
            }

            if name == ".claude" {
                if has_claude_markers(&path) && !profiles.iter().any(|p| p.config_dir == path) {
                    profiles.push(ClaudeProfile {
                        name: "claude-code".to_string(),
                        config_dir: path,
                    });
                }
            } else if let Some(suffix) = name.strip_prefix(".claude-") {
                if has_claude_markers(&path) && !profiles.iter().any(|p| p.config_dir == path) {
                    profiles.push(ClaudeProfile {
                        name: format!("claude-{}", suffix),
                        config_dir: path,
                    });
                }
            }
        }
    }

    profiles.sort_by(|a, b| a.name.cmp(&b.name));
    profiles
}

/// Check if a directory looks like a Claude Code config directory
fn has_claude_markers(dir: &Path) -> bool {
    const MARKERS: &[&str] = &["settings.json", "projects", "plugins", "CLAUDE.md", ".claude.json"];
    MARKERS.iter().any(|m| dir.join(m).exists())
}

/// Parse a plugin key from installed_plugins.json (e.g. "superpowers-lab@superpowers-marketplace")
/// Returns (plugin_name, marketplace_name)
pub fn parse_plugin_key(key: &str) -> (String, Option<String>) {
    if let Some(idx) = key.rfind('@') {
        let plugin = key[..idx].to_string();
        let marketplace = key[idx + 1..].to_string();
        (plugin, Some(marketplace))
    } else {
        (key.to_string(), None)
    }
}
