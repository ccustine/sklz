// Copyright 2026 Metastacks LLC
// SPDX-License-Identifier: Apache-2.0

use anyhow::{Context, Result};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::core::agents::discover_claude_profiles;

// ---------------------------------------------------------------------------
// Types for marketplace and plugin manifests
// ---------------------------------------------------------------------------

/// Entry in the top-level marketplace.json (the marketplace manifest).
#[derive(Debug, Clone, Deserialize)]
pub struct MarketplacePluginEntry {
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub version: Option<String>,
    #[serde(default)]
    pub source: Option<String>,
    #[serde(default)]
    pub category: Option<String>,
    #[serde(default)]
    pub author: Option<AuthorInfo>,
    #[serde(default)]
    pub strict: Option<bool>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AuthorInfo {
    pub name: Option<String>,
}

/// A parsed marketplace.json manifest file.
#[derive(Debug, Clone, Deserialize)]
pub struct MarketplaceManifest {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub owner: Option<AuthorInfo>,
    #[serde(default)]
    pub plugins: Vec<MarketplacePluginEntry>,
}

/// A known marketplace with its location and profile origin.
#[derive(Debug, Clone)]
struct KnownMarketplace {
    name: String,
    install_path: PathBuf,
    profile: String,
}

// ---------------------------------------------------------------------------
// ANSI color constants (matching cli/output.rs)
// ---------------------------------------------------------------------------

const CYAN: &str = "\x1b[36m";
const DIM: &str = "\x1b[2m";
const BOLD: &str = "\x1b[1m";
const _GREEN: &str = "\x1b[32m";
const YELLOW: &str = "\x1b[33m";
const RESET: &str = "\x1b[0m";

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// Get home directory, respecting $HOME env var.
fn home_dir() -> Option<PathBuf> {
    std::env::var("HOME")
        .ok()
        .map(PathBuf::from)
        .or_else(dirs::home_dir)
}

/// Derive the Claude config root directory from a profile's AgentConfig.
/// For a profile with global_skills_dir like "~/.claude-shared/skills",
/// the config root is the parent of the skills path.
fn profile_config_root(profile_name: &str) -> Option<PathBuf> {
    let home = home_dir()?;

    // Map profile name back to the directory name
    let dir_name = if profile_name == "claude-code" {
        ".claude".to_string()
    } else if let Some(suffix) = profile_name.strip_prefix("claude-") {
        format!(".claude-{}", suffix)
    } else {
        return None;
    };

    let path = home.join(dir_name);
    if path.is_dir() {
        Some(path)
    } else {
        None
    }
}

/// Discover all marketplaces across all Claude Code profiles.
/// A "marketplace" in Claude Code is the plugins/local directory with
/// its .claude-plugin/marketplace.json manifest.
fn discover_marketplaces() -> Vec<KnownMarketplace> {
    let profiles = discover_claude_profiles();
    let mut marketplaces = Vec::new();

    for profile in &profiles {
        let config_root = match profile_config_root(&profile.name) {
            Some(r) => r,
            None => continue,
        };

        let plugins_local = config_root.join("plugins").join("local");
        if !plugins_local.is_dir() {
            continue;
        }

        // Check for the marketplace manifest at plugins/local/.claude-plugin/marketplace.json
        let manifest_path = plugins_local
            .join(".claude-plugin")
            .join("marketplace.json");
        if manifest_path.exists() {
            let name = read_marketplace_name(&manifest_path).unwrap_or_else(|| "local".to_string());
            marketplaces.push(KnownMarketplace {
                name,
                install_path: plugins_local.clone(),
                profile: profile.display_name.clone(),
            });
        }
    }

    marketplaces
}

/// Read just the marketplace name from a marketplace.json file.
fn read_marketplace_name(path: &Path) -> Option<String> {
    let content = std::fs::read_to_string(path).ok()?;
    let manifest: MarketplaceManifest = serde_json::from_str(&content).ok()?;
    manifest.name
}

/// Read and parse a marketplace.json manifest.
fn read_marketplace_manifest(path: &Path) -> Result<MarketplaceManifest> {
    let content = std::fs::read_to_string(path)
        .with_context(|| format!("Failed to read marketplace manifest: {}", path.display()))?;
    let manifest: MarketplaceManifest = serde_json::from_str(&content)
        .with_context(|| format!("Failed to parse marketplace manifest: {}", path.display()))?;
    Ok(manifest)
}

/// Shorten a path for display (replace home with ~).
fn shorten_path(path: &Path) -> String {
    let path_str = path.to_string_lossy();
    if let Some(home) = home_dir() {
        let home_str = home.to_string_lossy();
        if path_str.starts_with(home_str.as_ref()) {
            return format!("~{}", &path_str[home_str.len()..]);
        }
    }
    path_str.to_string()
}

// ---------------------------------------------------------------------------
// Public command handlers
// ---------------------------------------------------------------------------

/// List all known marketplaces across all Claude Code profiles.
pub fn run_marketplace_list(json: bool) -> Result<()> {
    let all = discover_marketplaces();

    // Deduplicate by marketplace name (first occurrence wins).
    let mut deduped: BTreeMap<String, KnownMarketplace> = BTreeMap::new();
    for mp in all {
        deduped.entry(mp.name.clone()).or_insert(mp);
    }

    if deduped.is_empty() {
        println!("No marketplaces found across Claude Code profiles.");
        println!();
        println!(
            "{}Tip:{} Marketplaces are discovered from Claude Code plugin directories.",
            DIM, RESET
        );
        println!("Use Claude Code's /plugin command to add a marketplace.");
        return Ok(());
    }

    if json {
        let entries: Vec<serde_json::Value> = deduped
            .values()
            .map(|mp| {
                serde_json::json!({
                    "name": mp.name,
                    "path": mp.install_path.to_string_lossy(),
                    "profile": mp.profile,
                })
            })
            .collect();
        println!("{}", serde_json::to_string_pretty(&entries)?);
        return Ok(());
    }

    println!("{}Marketplaces{}", BOLD, RESET);
    println!();

    for mp in deduped.values() {
        println!(
            "  {}{}{} {}{}{}",
            CYAN,
            mp.name,
            RESET,
            DIM,
            shorten_path(&mp.install_path),
            RESET
        );
        println!("    Profile: {}", mp.profile);

        // Try to read the manifest for additional info
        let manifest_path = mp
            .install_path
            .join(".claude-plugin")
            .join("marketplace.json");
        if let Ok(manifest) = read_marketplace_manifest(&manifest_path) {
            if let Some(ref desc) = manifest.description {
                println!("    {}{}{}", DIM, desc, RESET);
            }
            let plugin_count = manifest.plugins.len();
            println!(
                "    {} plugin{}",
                plugin_count,
                if plugin_count == 1 { "" } else { "s" }
            );
        }
        println!();
    }

    Ok(())
}

/// Browse plugins available in a marketplace.
pub fn run_marketplace_browse(
    marketplace_name: Option<&str>,
    category: Option<&str>,
) -> Result<()> {
    let all = discover_marketplaces();

    if all.is_empty() {
        println!("No marketplaces found across Claude Code profiles.");
        return Ok(());
    }

    // Find the target marketplace(s)
    let targets: Vec<&KnownMarketplace> = if let Some(name) = marketplace_name {
        let matches: Vec<_> = all.iter().filter(|mp| mp.name == name).collect();
        if matches.is_empty() {
            println!("Marketplace '{}' not found.", name);
            println!();
            println!("Available marketplaces:");
            for mp in &all {
                println!("  {}{}{}", CYAN, mp.name, RESET);
            }
            return Ok(());
        }
        matches
    } else {
        all.iter().collect()
    };

    for mp in targets {
        let manifest_path = mp
            .install_path
            .join(".claude-plugin")
            .join("marketplace.json");
        if !manifest_path.exists() {
            println!(
                "{}No manifest found for marketplace '{}'{}",
                DIM, mp.name, RESET
            );
            continue;
        }

        let manifest = read_marketplace_manifest(&manifest_path)?;

        println!(
            "{}{}{}  {}{}{}",
            BOLD, mp.name, RESET, DIM, mp.profile, RESET,
        );
        if let Some(ref desc) = manifest.description {
            println!("  {}{}{}", DIM, desc, RESET);
        }
        println!();

        let plugins: Vec<&MarketplacePluginEntry> = if let Some(cat) = category {
            manifest
                .plugins
                .iter()
                .filter(|p| {
                    p.category
                        .as_deref()
                        .map(|c| c.eq_ignore_ascii_case(cat))
                        .unwrap_or(false)
                })
                .collect()
        } else {
            manifest.plugins.iter().collect()
        };

        if plugins.is_empty() {
            if category.is_some() {
                println!(
                    "  {}No plugins found in category '{}'{}",
                    YELLOW,
                    category.unwrap(),
                    RESET
                );
                // Show available categories
                let mut categories: Vec<String> = manifest
                    .plugins
                    .iter()
                    .filter_map(|p| p.category.clone())
                    .collect();
                categories.sort();
                categories.dedup();
                if !categories.is_empty() {
                    println!("  Available categories: {}", categories.join(", "));
                }
            } else {
                println!("  {}No plugins listed in this marketplace{}", DIM, RESET);
            }
            println!();
            continue;
        }

        for plugin in &plugins {
            let version_str = plugin.version.as_deref().unwrap_or("?");
            let cat_str = plugin.category.as_deref().unwrap_or("");

            println!(
                "  {}{}{} {}v{}{}",
                CYAN, plugin.name, RESET, DIM, version_str, RESET,
            );

            if let Some(ref desc) = plugin.description {
                println!("    {}", desc);
            }

            if !cat_str.is_empty() {
                println!("    {}[{}]{}", DIM, cat_str, RESET);
            }

            if let Some(ref author) = plugin.author {
                if let Some(ref name) = author.name {
                    println!("    {}by {}{}", DIM, name, RESET);
                }
            }
            println!();
        }
    }

    Ok(())
}

/// Add a marketplace (informational - tells user to use Claude Code's /plugin command).
pub fn run_marketplace_add(source: &str) -> Result<()> {
    println!("To add a marketplace, use Claude Code's built-in command:");
    println!("  /plugin marketplace add {}", source);
    println!();
    println!("After adding, sklz will automatically detect it.");
    Ok(())
}

/// Remove a marketplace (informational).
pub fn run_marketplace_remove(name: &str) -> Result<()> {
    println!("To remove a marketplace, use Claude Code's built-in command:");
    println!("  /plugin marketplace remove {}", name);
    println!();
    println!("After removing, sklz will no longer list it.");
    Ok(())
}
