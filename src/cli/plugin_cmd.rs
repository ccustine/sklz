// Copyright 2026 Metastacks LLC
// SPDX-License-Identifier: Apache-2.0

use anyhow::{Context, Result};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::core::agents::discover_claude_profiles;

// ---------------------------------------------------------------------------
// ANSI color constants (matching cli/output.rs)
// ---------------------------------------------------------------------------

const CYAN: &str = "\x1b[36m";
const DIM: &str = "\x1b[2m";
const BOLD: &str = "\x1b[1m";
const GREEN: &str = "\x1b[32m";
const YELLOW: &str = "\x1b[33m";
const RESET: &str = "\x1b[0m";

// ---------------------------------------------------------------------------
// Plugin manifest types
// ---------------------------------------------------------------------------

/// A plugin.json manifest for an individual plugin.
#[derive(Debug, Clone, Deserialize)]
pub struct PluginManifest {
    pub name: String,
    #[serde(default)]
    pub version: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub author: Option<AuthorInfo>,
    #[serde(default)]
    pub license: Option<String>,
    #[serde(default, rename = "mcpServers")]
    pub mcp_servers: Option<BTreeMap<String, serde_json::Value>>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AuthorInfo {
    pub name: Option<String>,
}

/// A marketplace.json that lists plugins in a marketplace.
#[derive(Debug, Clone, Deserialize)]
struct MarketplaceManifest {
    #[serde(default)]
    _name: Option<String>,
    #[serde(default)]
    _plugins: Vec<MarketplacePluginRef>,
}

#[derive(Debug, Clone, Deserialize)]
#[allow(dead_code)]
struct MarketplacePluginRef {
    name: String,
    #[serde(default)]
    version: Option<String>,
    #[serde(default)]
    source: Option<String>,
    #[serde(default)]
    category: Option<String>,
}

/// Resolved information about an installed plugin.
#[derive(Debug)]
struct ResolvedPlugin {
    name: String,
    version: Option<String>,
    description: Option<String>,
    author: Option<String>,
    license: Option<String>,
    install_path: PathBuf,
    profile: String,
    marketplace: Option<String>,
    skills: Vec<String>,
    hooks: Vec<String>,
    mcp_servers: Vec<String>,
}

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

/// Derive the Claude config root directory from a profile name.
fn profile_config_root(profile_name: &str) -> Option<PathBuf> {
    let home = home_dir()?;
    let dir_name = if profile_name == "claude-code" {
        ".claude".to_string()
    } else if let Some(suffix) = profile_name.strip_prefix("claude-") {
        format!(".claude-{}", suffix)
    } else {
        return None;
    };

    let path = home.join(dir_name);
    if path.is_dir() { Some(path) } else { None }
}

/// Read a plugin.json manifest from a plugin directory.
fn read_plugin_manifest(plugin_dir: &Path) -> Result<PluginManifest> {
    let manifest_path = plugin_dir.join(".claude-plugin").join("plugin.json");
    let content = std::fs::read_to_string(&manifest_path).with_context(|| {
        format!(
            "Failed to read plugin manifest: {}",
            manifest_path.display()
        )
    })?;
    let manifest: PluginManifest = serde_json::from_str(&content).with_context(|| {
        format!(
            "Failed to parse plugin manifest: {}",
            manifest_path.display()
        )
    })?;
    Ok(manifest)
}

/// Read the marketplace name from a marketplace.json in the plugins/local dir.
fn read_marketplace_name(plugins_local: &Path) -> Option<String> {
    let manifest_path = plugins_local
        .join(".claude-plugin")
        .join("marketplace.json");
    let content = std::fs::read_to_string(&manifest_path).ok()?;
    let manifest: MarketplaceManifest = serde_json::from_str(&content).ok()?;
    manifest._name
}

/// Discover skill names within a plugin directory by scanning its skills/ subdirectory.
fn discover_plugin_skills(plugin_dir: &Path) -> Vec<String> {
    let skills_dir = plugin_dir.join("skills");
    let mut names = Vec::new();
    if !skills_dir.is_dir() {
        return names;
    }
    if let Ok(entries) = std::fs::read_dir(&skills_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() && path.join("SKILL.md").exists() {
                if let Some(name) = path.file_name() {
                    names.push(name.to_string_lossy().to_string());
                }
            }
        }
    }
    names.sort();
    names
}

/// Discover hook files within a plugin directory by scanning its hooks/ subdirectory.
fn discover_plugin_hooks(plugin_dir: &Path) -> Vec<String> {
    let hooks_dir = plugin_dir.join("hooks");
    let mut names = Vec::new();
    if !hooks_dir.is_dir() {
        return names;
    }
    if let Ok(entries) = std::fs::read_dir(&hooks_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if let Some(name) = path.file_name() {
                let name_str = name.to_string_lossy().to_string();
                // Include json hook configs and executable scripts
                if name_str.ends_with(".json")
                    || name_str.ends_with(".sh")
                    || name_str.ends_with(".py")
                {
                    names.push(name_str);
                }
            }
        }
    }
    names.sort();
    names
}

/// Discover MCP server names from the plugin manifest.
fn discover_mcp_servers(manifest: &PluginManifest) -> Vec<String> {
    match &manifest.mcp_servers {
        Some(servers) => {
            let mut names: Vec<String> = servers.keys().cloned().collect();
            names.sort();
            names
        }
        None => Vec::new(),
    }
}

/// Resolve full plugin information from its install directory and profile context.
fn resolve_plugin(
    plugin_dir: &Path,
    _profile_name: &str,
    profile_display: &str,
    marketplace_name: Option<String>,
) -> Option<ResolvedPlugin> {
    let manifest = read_plugin_manifest(plugin_dir).ok()?;
    let skills = discover_plugin_skills(plugin_dir);
    let hooks = discover_plugin_hooks(plugin_dir);
    let mcp_servers = discover_mcp_servers(&manifest);

    Some(ResolvedPlugin {
        name: manifest.name.clone(),
        version: manifest.version.clone(),
        description: manifest.description.clone(),
        author: manifest.author.as_ref().and_then(|a| a.name.clone()),
        license: manifest.license.clone(),
        install_path: plugin_dir.to_path_buf(),
        profile: profile_display.to_string(),
        marketplace: marketplace_name,
        skills,
        hooks,
        mcp_servers,
    })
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

/// Discover all installed plugins across all Claude Code profiles.
/// Returns a list of (profile_name, profile_display, marketplace_name, plugin_dir) tuples.
/// Reads both installed_plugins.json (marketplace plugins) and plugins/local/ (local plugins).
fn discover_installed_plugins() -> Vec<(String, String, Option<String>, PathBuf)> {
    let profiles = discover_claude_profiles();
    let mut results = Vec::new();
    let mut seen_paths = std::collections::HashSet::new();

    for profile in &profiles {
        let config_root = match profile_config_root(&profile.name) {
            Some(r) => r,
            None => continue,
        };

        let plugins_dir = config_root.join("plugins");

        // Read installed_plugins.json for marketplace-installed plugins
        let installed_path = plugins_dir.join("installed_plugins.json");
        if installed_path.exists() {
            if let Ok(content) = std::fs::read_to_string(&installed_path) {
                if let Ok(installed) = serde_json::from_str::<serde_json::Value>(&content) {
                    if let Some(plugins) = installed.get("plugins").and_then(|p| p.as_object()) {
                        for (key, entries) in plugins {
                            let (plugin_name, marketplace) = parse_plugin_key(key);
                            if let Some(entry) = entries.as_array().and_then(|a| a.first()) {
                                if let Some(install_path) = entry.get("installPath").and_then(|p| p.as_str()) {
                                    let path = PathBuf::from(install_path);
                                    if path.is_dir() && seen_paths.insert(path.clone()) {
                                        results.push((
                                            profile.name.clone(),
                                            profile.display_name.clone(),
                                            marketplace.or_else(|| Some(plugin_name.clone())),
                                            path,
                                        ));
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        // Also scan plugins/local/ for locally-managed plugins
        let plugins_local = plugins_dir.join("local");
        if plugins_local.is_dir() {
            let marketplace_name = read_marketplace_name(&plugins_local);
            if let Ok(entries) = std::fs::read_dir(&plugins_local) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if !path.is_dir() {
                        continue;
                    }
                    let dir_name = entry.file_name().to_string_lossy().to_string();
                    if dir_name.starts_with('.') {
                        continue;
                    }
                    if path.join(".claude-plugin").join("plugin.json").exists() && seen_paths.insert(path.clone()) {
                        results.push((
                            profile.name.clone(),
                            profile.display_name.clone(),
                            marketplace_name.clone().or_else(|| Some("local".to_string())),
                            path,
                        ));
                    }
                }
            }
        }
    }

    results
}

/// Parse a plugin key from installed_plugins.json (e.g. "name@marketplace")
fn parse_plugin_key(key: &str) -> (String, Option<String>) {
    if let Some(idx) = key.rfind('@') {
        let plugin = key[..idx].to_string();
        let marketplace = key[idx + 1..].to_string();
        (plugin, Some(marketplace))
    } else {
        (key.to_string(), None)
    }
}

// ---------------------------------------------------------------------------
// Public command handlers
// ---------------------------------------------------------------------------

/// List installed plugins across Claude Code profiles.
pub fn run_plugin_list(profile_filter: Option<&str>, json: bool) -> Result<()> {
    let all = discover_installed_plugins();

    // Filter by profile if specified
    let filtered: Vec<_> = if let Some(filter) = profile_filter {
        all.into_iter()
            .filter(|(name, display, _, _)| name == filter || display.eq_ignore_ascii_case(filter))
            .collect()
    } else {
        all
    };

    if filtered.is_empty() {
        if profile_filter.is_some() {
            println!(
                "No plugins found for profile '{}'.",
                profile_filter.unwrap()
            );
        } else {
            println!("No plugins found across Claude Code profiles.");
        }
        println!();
        println!(
            "{}Tip:{} Plugins are installed via Claude Code's /plugin command.",
            DIM, RESET
        );
        return Ok(());
    }

    if json {
        let entries: Vec<serde_json::Value> = filtered
            .iter()
            .filter_map(|(_, display, marketplace, dir)| {
                let manifest = read_plugin_manifest(dir).ok()?;
                let skills = discover_plugin_skills(dir);
                let hooks = discover_plugin_hooks(dir);
                let mcp_servers = discover_mcp_servers(&manifest);
                Some(serde_json::json!({
                    "name": manifest.name,
                    "version": manifest.version,
                    "description": manifest.description,
                    "profile": display,
                    "marketplace": marketplace,
                    "path": dir.to_string_lossy(),
                    "skills": skills,
                    "hooks": hooks,
                    "mcpServers": mcp_servers,
                }))
            })
            .collect();
        println!("{}", serde_json::to_string_pretty(&entries)?);
        return Ok(());
    }

    // Group by profile
    let mut by_profile: BTreeMap<String, Vec<(&str, &Option<String>, &Path)>> = BTreeMap::new();
    for (_, display, marketplace, dir) in &filtered {
        by_profile.entry(display.clone()).or_default().push((
            display.as_str(),
            marketplace,
            dir.as_path(),
        ));
    }

    println!("{}Installed Plugins{}", BOLD, RESET);
    println!();

    for (profile_display, plugins) in &by_profile {
        println!("  {}{}{}:", BOLD, profile_display, RESET);
        println!();

        for (_, marketplace, dir) in plugins {
            let manifest = match read_plugin_manifest(dir) {
                Ok(m) => m,
                Err(_) => continue,
            };

            let version_str = manifest.version.as_deref().unwrap_or("?");
            let skills = discover_plugin_skills(dir);
            let hooks = discover_plugin_hooks(dir);
            let mcp_servers = discover_mcp_servers(&manifest);

            // Plugin name and version
            println!(
                "    {}{}{} {}v{}{}",
                CYAN, manifest.name, RESET, DIM, version_str, RESET,
            );

            // Description
            if let Some(ref desc) = manifest.description {
                // Truncate long descriptions for list view
                let short = if desc.len() > 80 {
                    format!("{}...", &desc[..77])
                } else {
                    desc.clone()
                };
                println!("      {}{}{}", DIM, short, RESET);
            }

            // Marketplace source
            if let Some(mp) = marketplace {
                println!("      {}marketplace: {}{}", DIM, mp, RESET);
            }

            // Component summary
            let mut components = Vec::new();
            if !skills.is_empty() {
                components.push(format!(
                    "{} skill{}",
                    skills.len(),
                    if skills.len() == 1 { "" } else { "s" }
                ));
            }
            if !hooks.is_empty() {
                components.push(format!(
                    "{} hook{}",
                    hooks.len(),
                    if hooks.len() == 1 { "" } else { "s" }
                ));
            }
            if !mcp_servers.is_empty() {
                components.push(format!(
                    "{} MCP server{}",
                    mcp_servers.len(),
                    if mcp_servers.len() == 1 { "" } else { "s" }
                ));
            }
            if !components.is_empty() {
                println!(
                    "      {}components: {}{}",
                    DIM,
                    components.join(", "),
                    RESET
                );
            }
            println!();
        }
    }

    Ok(())
}

/// Show detailed info about an installed plugin.
pub fn run_plugin_info(name: &str, profile_filter: Option<&str>) -> Result<()> {
    let all = discover_installed_plugins();

    // Find matching plugins
    let matches: Vec<_> = all
        .iter()
        .filter(|(prof_name, prof_display, _, dir)| {
            // Check plugin name matches
            let plugin_name_match = dir
                .file_name()
                .map(|n| n.to_string_lossy().eq_ignore_ascii_case(name))
                .unwrap_or(false)
                || read_plugin_manifest(dir)
                    .map(|m| m.name.eq_ignore_ascii_case(name))
                    .unwrap_or(false);

            if !plugin_name_match {
                return false;
            }

            // Apply profile filter if specified
            if let Some(filter) = profile_filter {
                return prof_name == filter || prof_display.eq_ignore_ascii_case(filter);
            }

            true
        })
        .collect();

    if matches.is_empty() {
        println!("Plugin '{}' not found.", name);
        println!();

        // Show available plugins
        let all_plugins: Vec<String> = discover_installed_plugins()
            .iter()
            .filter_map(|(_, _, _, dir)| read_plugin_manifest(dir).ok().map(|m| m.name))
            .collect();

        if !all_plugins.is_empty() {
            println!("Available plugins:");
            for pname in &all_plugins {
                println!("  {}{}{}", CYAN, pname, RESET);
            }
        }
        return Ok(());
    }

    for (_, prof_display, marketplace, dir) in matches {
        let resolved = match resolve_plugin(dir, "", prof_display, marketplace.clone()) {
            Some(r) => r,
            None => {
                println!(
                    "{}Could not resolve plugin '{}' at {}{}",
                    YELLOW,
                    name,
                    dir.display(),
                    RESET
                );
                continue;
            }
        };

        println!("{}Plugin: {}{}{}", BOLD, CYAN, resolved.name, RESET);
        println!();

        // Basic info
        if let Some(ref version) = resolved.version {
            println!("  Version:     {}v{}{}", GREEN, version, RESET);
        }
        if let Some(ref desc) = resolved.description {
            println!("  Description: {}", desc);
        }
        if let Some(ref author) = resolved.author {
            println!("  Author:      {}", author);
        }
        if let Some(ref license) = resolved.license {
            println!("  License:     {}", license);
        }
        println!("  Profile:     {}", resolved.profile);
        if let Some(ref mp) = resolved.marketplace {
            println!("  Marketplace: {}", mp);
        }
        println!(
            "  Path:        {}{}{}",
            DIM,
            shorten_path(&resolved.install_path),
            RESET
        );

        // Skills
        if !resolved.skills.is_empty() {
            println!();
            println!("  {}Skills ({}):{}", BOLD, resolved.skills.len(), RESET);
            for skill_name in &resolved.skills {
                // Try to read skill metadata
                let skill_dir = resolved.install_path.join("skills").join(skill_name);
                let skill_md = skill_dir.join("SKILL.md");
                let desc = if skill_md.exists() {
                    read_skill_description(&skill_md).unwrap_or_default()
                } else {
                    String::new()
                };

                if desc.is_empty() {
                    println!("    {}{}{}", CYAN, skill_name, RESET);
                } else {
                    println!(
                        "    {}{}{} - {}{}{}",
                        CYAN, skill_name, RESET, DIM, desc, RESET
                    );
                }
            }
        }

        // Hooks
        if !resolved.hooks.is_empty() {
            println!();
            println!("  {}Hooks ({}):{}", BOLD, resolved.hooks.len(), RESET);
            for hook in &resolved.hooks {
                println!("    {}{}{}", DIM, hook, RESET);
            }
        }

        // MCP Servers
        if !resolved.mcp_servers.is_empty() {
            println!();
            println!(
                "  {}MCP Servers ({}):{}",
                BOLD,
                resolved.mcp_servers.len(),
                RESET
            );
            for server_name in &resolved.mcp_servers {
                println!("    {}{}{}", CYAN, server_name, RESET);
            }
        }

        // Summary line
        println!();
        let mut component_parts = Vec::new();
        if !resolved.skills.is_empty() {
            component_parts.push(format!(
                "{} skill{}",
                resolved.skills.len(),
                if resolved.skills.len() == 1 { "" } else { "s" }
            ));
        }
        if !resolved.hooks.is_empty() {
            component_parts.push(format!(
                "{} hook{}",
                resolved.hooks.len(),
                if resolved.hooks.len() == 1 { "" } else { "s" }
            ));
        }
        if !resolved.mcp_servers.is_empty() {
            component_parts.push(format!(
                "{} MCP server{}",
                resolved.mcp_servers.len(),
                if resolved.mcp_servers.len() == 1 {
                    ""
                } else {
                    "s"
                }
            ));
        }
        if component_parts.is_empty() {
            println!("  {}No components found{}", DIM, RESET);
        } else {
            println!("  {}Total: {}{}", DIM, component_parts.join(", "), RESET);
        }

        println!();
    }

    Ok(())
}

/// Read the description line from a SKILL.md frontmatter.
fn read_skill_description(skill_md: &Path) -> Option<String> {
    let content = std::fs::read_to_string(skill_md).ok()?;
    // Quick parse: look for description in YAML frontmatter
    if !content.starts_with("---") {
        return None;
    }
    let end = content[3..].find("---")?;
    let frontmatter = &content[3..3 + end];
    for line in frontmatter.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("description:") {
            let desc = rest.trim().trim_matches('"').trim_matches('\'');
            if !desc.is_empty() {
                return Some(desc.to_string());
            }
        }
    }
    None
}

/// Install a plugin (stub for now - full implementation comes later).
pub async fn run_plugin_add(
    source: &str,
    _profile: Option<&str>,
    _yes: bool,
    _no_scan: bool,
) -> Result<()> {
    println!(
        "Plugin installation from '{}' is not yet implemented.",
        source
    );
    println!();
    println!("For now, install plugins using Claude Code's built-in command:");
    println!("  /plugin add {}", source);
    println!();
    println!("After installing, use `sklz plugin list` to see installed plugins.");
    todo!("Plugin installation not yet implemented")
}

/// Remove an installed plugin (stub).
pub fn run_plugin_remove(name: &str, _profile: Option<&str>, _yes: bool) -> Result<()> {
    println!("Plugin removal for '{}' is not yet implemented.", name);
    println!();
    println!("For now, remove plugins using Claude Code's built-in command:");
    println!("  /plugin remove {}", name);
    todo!("Plugin removal not yet implemented")
}

/// Update plugins (stub).
pub async fn run_plugin_update(name: Option<&str>, _profile: Option<&str>) -> Result<()> {
    match name {
        Some(n) => println!("Plugin update for '{}' is not yet implemented.", n),
        None => println!("Plugin update (all) is not yet implemented."),
    }
    todo!("Plugin update not yet implemented")
}

/// Scan a plugin for security issues (stub).
pub fn run_plugin_scan(name: Option<&str>, _profile: Option<&str>) -> Result<()> {
    match name {
        Some(n) => println!("Plugin security scan for '{}' is not yet implemented.", n),
        None => println!("Plugin security scan (all) is not yet implemented."),
    }
    todo!("Plugin scanning not yet implemented")
}
