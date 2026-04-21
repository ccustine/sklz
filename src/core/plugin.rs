// Copyright 2026 Metastacks LLC
// SPDX-License-Identifier: Apache-2.0

//! Types for Claude Code plugin manifests and component discovery.

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::core::skills;
use crate::core::types::SkillInfo;

/// Plugin manifest from .claude-plugin/plugin.json
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginManifest {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub author: Option<AuthorInfo>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub homepage: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repository: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub license: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keywords: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mcp_servers: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthorInfo {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}

/// Marketplace manifest (marketplace.json at repo root)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MarketplaceManifest {
    #[serde(rename = "$schema", default, skip_serializing_if = "Option::is_none")]
    pub schema: Option<String>,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<AuthorInfo>,
    #[serde(default)]
    pub plugins: Vec<MarketplacePluginEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MarketplacePluginEntry {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub author: Option<AuthorInfo>,
    pub source: MarketplacePluginSource,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub homepage: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum MarketplacePluginSource {
    Path(String),
    Structured(MarketplaceSourceDetails),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MarketplaceSourceDetails {
    pub source: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repo: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none", rename = "ref")]
    pub git_ref: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sha: Option<String>,
}

/// Hooks configuration from hooks/hooks.json
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HooksConfig {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default)]
    pub hooks: BTreeMap<String, Vec<HookEventEntry>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HookEventEntry {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub matcher: Option<String>,
    #[serde(rename = "_tag", default, skip_serializing_if = "Option::is_none")]
    pub tag: Option<String>,
    pub hooks: Vec<HookAction>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HookAction {
    #[serde(rename = "type")]
    pub hook_type: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timeout: Option<u64>,
}

/// An agent definition from agents/*.md
#[derive(Debug, Clone)]
pub struct AgentDefinition {
    pub name: String,
    pub path: PathBuf,
}

/// A fully-resolved plugin with all discovered components
#[derive(Debug, Clone)]
pub struct ResolvedPlugin {
    pub manifest: PluginManifest,
    pub root_path: PathBuf,
    pub skills: Vec<SkillInfo>,
    pub hooks: Option<HooksConfig>,
    pub agents: Vec<AgentDefinition>,
    pub mcp_server_names: Vec<String>,
    pub commands: Vec<String>,
}

/// Read and parse .claude-plugin/plugin.json from a plugin directory
pub fn read_plugin_manifest(plugin_dir: &Path) -> Result<PluginManifest> {
    let manifest_path = plugin_dir.join(".claude-plugin").join("plugin.json");
    let content = std::fs::read_to_string(&manifest_path)
        .with_context(|| format!("Failed to read plugin manifest at {}", manifest_path.display()))?;
    let manifest: PluginManifest = serde_json::from_str(&content)
        .with_context(|| "Failed to parse plugin.json")?;
    Ok(manifest)
}

/// Read and parse a marketplace.json file
pub fn read_marketplace_manifest(path: &Path) -> Result<MarketplaceManifest> {
    let content = std::fs::read_to_string(path)
        .with_context(|| format!("Failed to read marketplace manifest at {}", path.display()))?;
    let manifest: MarketplaceManifest = serde_json::from_str(&content)
        .with_context(|| "Failed to parse marketplace.json")?;
    Ok(manifest)
}

/// Discover all components in a plugin directory
pub fn resolve_plugin(plugin_dir: &Path) -> Result<ResolvedPlugin> {
    let manifest = read_plugin_manifest(plugin_dir)?;

    // Discover skills
    let skills = skills::discover_skills(plugin_dir, false).unwrap_or_default();

    // Read hooks
    let hooks_path = plugin_dir.join("hooks").join("hooks.json");
    let hooks = if hooks_path.exists() {
        let content = std::fs::read_to_string(&hooks_path)?;
        Some(serde_json::from_str::<HooksConfig>(&content)?)
    } else {
        None
    };

    // Discover agents
    let agents_dir = plugin_dir.join("agents");
    let mut agents = Vec::new();
    if agents_dir.is_dir() {
        for entry in std::fs::read_dir(&agents_dir)? {
            let entry = entry?;
            let path = entry.path();
            if path.extension().map(|e| e == "md").unwrap_or(false) {
                let name = path.file_stem()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_default();
                agents.push(AgentDefinition { name, path });
            }
        }
    }

    // Extract MCP server names from manifest
    let mcp_server_names = manifest.mcp_servers.as_ref()
        .and_then(|v| v.as_object())
        .map(|obj| obj.keys().cloned().collect())
        .unwrap_or_default();

    // Discover commands
    let commands_dir = plugin_dir.join("commands");
    let mut commands = Vec::new();
    if commands_dir.is_dir() {
        for entry in std::fs::read_dir(&commands_dir)? {
            let entry = entry?;
            let path = entry.path();
            if path.extension().map(|e| e == "md").unwrap_or(false) {
                if let Some(name) = path.file_stem() {
                    commands.push(name.to_string_lossy().to_string());
                }
            }
        }
    }

    Ok(ResolvedPlugin {
        manifest,
        root_path: plugin_dir.to_path_buf(),
        skills,
        hooks,
        agents,
        mcp_server_names,
        commands,
    })
}

/// Check if a directory looks like a Claude Code plugin (has .claude-plugin/plugin.json)
pub fn is_plugin_dir(dir: &Path) -> bool {
    dir.join(".claude-plugin").join("plugin.json").exists()
}

/// Check if a directory contains a marketplace manifest
pub fn is_marketplace_dir(dir: &Path) -> bool {
    dir.join("marketplace.json").exists()
}
