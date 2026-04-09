// Copyright 2026 Metastacks LLC
// SPDX-License-Identifier: Apache-2.0

use anyhow::Result;
use serde::Deserialize;
use std::path::{Path, PathBuf};

#[derive(Deserialize)]
struct MarketplaceManifest {
    metadata: Option<MarketplaceMetadata>,
    plugins: Vec<PluginEntry>,
}

#[derive(Deserialize)]
struct MarketplaceMetadata {
    #[serde(rename = "pluginRoot")]
    plugin_root: Option<String>,
}

#[derive(Deserialize)]
struct PluginEntry {
    #[allow(dead_code)]
    name: String,
    source: String,
    skills: Option<Vec<String>>,
}

/// Discover skill paths from Claude Code plugin manifests.
/// Checks .claude-plugin/marketplace.json and .claude-plugin/plugin.json.
pub fn discover_plugin_skill_paths(project_root: &Path) -> Result<Vec<PathBuf>> {
    let mut paths = Vec::new();

    let manifest_files = [
        project_root.join(".claude-plugin/marketplace.json"),
        project_root.join(".claude-plugin/plugin.json"),
    ];

    for manifest_path in &manifest_files {
        if manifest_path.exists() {
            let content = std::fs::read_to_string(manifest_path)?;
            if let Ok(manifest) = serde_json::from_str::<MarketplaceManifest>(&content) {
                let plugin_root = manifest.metadata
                    .as_ref()
                    .and_then(|m| m.plugin_root.as_deref())
                    .unwrap_or(".");

                for plugin in &manifest.plugins {
                    if let Some(ref skills) = plugin.skills {
                        for skill_path in skills {
                            let full = project_root.join(plugin_root).join(&plugin.source).join(skill_path);
                            if full.exists() {
                                paths.push(full);
                            }
                        }
                    }
                }
            }
        }
    }

    Ok(paths)
}