// Copyright 2026 Metastacks LLC
// SPDX-License-Identifier: Apache-2.0

//! Read-only inventory of all Claude Code integrations across profiles.

use anyhow::Result;
use serde::Serialize;
use std::path::PathBuf;

use crate::cli::output;
use crate::core::claude_plugins;
use crate::core::lock;
use crate::core::plugin;

/// Summary of a single installed plugin
#[derive(Debug, Serialize)]
struct PluginSummary {
    name: String,
    version: Option<String>,
    marketplace: Option<String>,
    skill_count: usize,
    hook_count: usize,
    agent_count: usize,
    command_count: usize,
    mcp_server_count: usize,
    install_path: Option<String>,
}

/// Summary of a local plugin found in plugins/local/
#[derive(Debug, Serialize)]
struct LocalPluginSummary {
    name: String,
    version: Option<String>,
    skill_count: usize,
    hook_count: usize,
    agent_count: usize,
    command_count: usize,
    mcp_server_count: usize,
    path: String,
}

/// Summary of a standalone skill from the sklz lock file
#[derive(Debug, Serialize)]
struct StandaloneSkillSummary {
    name: String,
    source: String,
}

/// Summary of a known marketplace
#[derive(Debug, Serialize)]
struct MarketplaceSummary {
    name: String,
    repo: Option<String>,
    source_type: String,
}

/// Full inventory for a single profile
#[derive(Debug, Serialize)]
struct ProfileInventory {
    profile: String,
    config_dir: String,
    plugins: Vec<PluginSummary>,
    local_plugins: Vec<LocalPluginSummary>,
    standalone_skills: Vec<StandaloneSkillSummary>,
    marketplaces: Vec<MarketplaceSummary>,
}

/// Collect and display all Claude Code integrations across profiles.
pub fn run_inventory(profile_filter: Option<&str>, json: bool) -> Result<()> {
    let profiles = claude_plugins::discover_profiles();

    if profiles.is_empty() {
        println!("No Claude Code profiles found.");
        return Ok(());
    }

    let filtered: Vec<_> = if let Some(filter) = profile_filter {
        let f = filter.to_lowercase();
        profiles.into_iter().filter(|p| {
            p.name.to_lowercase() == f
                || p.name.to_lowercase().contains(&f)
                || p.config_dir.to_string_lossy().to_lowercase().contains(&f)
        }).collect()
    } else {
        profiles
    };

    if filtered.is_empty() {
        println!(
            "No profile matching '{}' found.",
            profile_filter.unwrap_or("")
        );
        return Ok(());
    }

    // Collect standalone skills from the sklz global lock file
    let global_lock_path = lock::global_lock_path();
    let global_lock = lock::read_global_lock(&global_lock_path).unwrap_or_else(|_| {
        lock::GlobalLockFile::new()
    });

    let mut inventories = Vec::new();

    for profile in &filtered {
        let inv = collect_profile_inventory(profile, &global_lock)?;
        inventories.push(inv);
    }

    if json {
        println!("{}", serde_json::to_string_pretty(&inventories)?);
    } else {
        for inv in &inventories {
            print_profile_inventory(inv);
        }
    }

    Ok(())
}

/// Collect all integration data for a single Claude Code profile.
fn collect_profile_inventory(
    profile: &claude_plugins::ClaudeProfile,
    global_lock: &lock::GlobalLockFile,
) -> Result<ProfileInventory> {
    // 1. Read installed plugins
    let installed = claude_plugins::read_installed_plugins(profile)
        .unwrap_or_else(|_| claude_plugins::InstalledPluginsFile {
            version: 2,
            plugins: std::collections::BTreeMap::new(),
        });

    let mut plugins = Vec::new();
    for (key, entries) in &installed.plugins {
        let (plugin_name, marketplace) = claude_plugins::parse_plugin_key(key);

        // Use the first (most recent) entry for version/path
        let first = entries.first();
        let version = first.map(|e| e.version.clone());
        let install_path = first.map(|e| e.install_path.clone());

        // Try to resolve the plugin to count components
        let (skill_count, hook_count, agent_count, command_count, mcp_server_count) =
            if let Some(ref path_str) = install_path {
                let path = PathBuf::from(path_str);
                if path.exists() {
                    match plugin::resolve_plugin(&path) {
                        Ok(resolved) => {
                            let hooks = resolved.hooks.as_ref()
                                .map(|h| count_hooks(h))
                                .unwrap_or(0);
                            (
                                resolved.skills.len(),
                                hooks,
                                resolved.agents.len(),
                                resolved.commands.len(),
                                resolved.mcp_server_names.len(),
                            )
                        }
                        Err(_) => (0, 0, 0, 0, 0),
                    }
                } else {
                    (0, 0, 0, 0, 0)
                }
            } else {
                (0, 0, 0, 0, 0)
            };

        plugins.push(PluginSummary {
            name: plugin_name,
            version,
            marketplace,
            skill_count,
            hook_count,
            agent_count,
            command_count,
            mcp_server_count,
            install_path: install_path.clone(),
        });
    }
    plugins.sort_by(|a, b| a.name.cmp(&b.name));

    // 2. Scan plugins/local/ for local plugins
    let mut local_plugins = Vec::new();
    let local_dir = profile.plugin_local_dir();
    if local_dir.is_dir() {
        if let Ok(entries) = std::fs::read_dir(&local_dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if !path.is_dir() {
                    continue;
                }
                if !plugin::is_plugin_dir(&path) {
                    continue;
                }
                match plugin::resolve_plugin(&path) {
                    Ok(resolved) => {
                        let hooks = resolved.hooks.as_ref()
                            .map(|h| count_hooks(h))
                            .unwrap_or(0);
                        local_plugins.push(LocalPluginSummary {
                            name: resolved.manifest.name.clone(),
                            version: resolved.manifest.version.clone(),
                            skill_count: resolved.skills.len(),
                            hook_count: hooks,
                            agent_count: resolved.agents.len(),
                            command_count: resolved.commands.len(),
                            mcp_server_count: resolved.mcp_server_names.len(),
                            path: path.to_string_lossy().to_string(),
                        });
                    }
                    Err(_) => {
                        // Best effort - just show the directory name
                        let dir_name = entry.file_name().to_string_lossy().to_string();
                        local_plugins.push(LocalPluginSummary {
                            name: dir_name,
                            version: None,
                            skill_count: 0,
                            hook_count: 0,
                            agent_count: 0,
                            command_count: 0,
                            mcp_server_count: 0,
                            path: path.to_string_lossy().to_string(),
                        });
                    }
                }
            }
        }
    }
    local_plugins.sort_by(|a, b| a.name.cmp(&b.name));

    // 3. Read known marketplaces
    let known_mp = claude_plugins::read_known_marketplaces(profile)
        .unwrap_or_else(|_| claude_plugins::KnownMarketplacesFile(std::collections::BTreeMap::new()));

    let mut marketplaces = Vec::new();
    for (name, entry) in &known_mp.0 {
        let repo = entry.source.repo.clone()
            .or_else(|| entry.source.path.clone())
            .or_else(|| entry.source.url.clone());
        marketplaces.push(MarketplaceSummary {
            name: name.clone(),
            repo,
            source_type: entry.source.source.clone(),
        });
    }
    marketplaces.sort_by(|a, b| a.name.cmp(&b.name));

    // 4. Standalone skills from global lock file
    let standalone_skills: Vec<StandaloneSkillSummary> = global_lock.skills.iter()
        .filter(|(_, entry)| entry.plugin_name.is_none())
        .map(|(name, entry)| StandaloneSkillSummary {
            name: name.clone(),
            source: entry.source.clone(),
        })
        .collect();

    Ok(ProfileInventory {
        profile: profile.name.clone(),
        config_dir: profile.config_dir.to_string_lossy().to_string(),
        plugins,
        local_plugins,
        standalone_skills,
        marketplaces,
    })
}

/// Count total hook actions across all event types in a hooks config.
fn count_hooks(hooks_config: &plugin::HooksConfig) -> usize {
    hooks_config.hooks.values()
        .flat_map(|events| events.iter())
        .map(|event| event.hooks.len())
        .sum()
}

/// Format a component summary like "[5 skills, 2 hooks]".
fn format_components(
    skill_count: usize,
    hook_count: usize,
    agent_count: usize,
    command_count: usize,
    mcp_server_count: usize,
) -> String {
    let mut parts = Vec::new();

    if skill_count > 0 {
        parts.push(format!(
            "{} {}",
            skill_count,
            if skill_count == 1 { "skill" } else { "skills" }
        ));
    }
    if hook_count > 0 {
        parts.push(format!(
            "{} {}",
            hook_count,
            if hook_count == 1 { "hook" } else { "hooks" }
        ));
    }
    if agent_count > 0 {
        parts.push(format!(
            "{} {}",
            agent_count,
            if agent_count == 1 { "agent" } else { "agents" }
        ));
    }
    if command_count > 0 {
        parts.push(format!(
            "{} {}",
            command_count,
            if command_count == 1 { "command" } else { "commands" }
        ));
    }
    if mcp_server_count > 0 {
        parts.push(format!(
            "{} {}",
            mcp_server_count,
            if mcp_server_count == 1 { "mcp server" } else { "mcp servers" }
        ));
    }

    if parts.is_empty() {
        // Nothing resolved - don't print brackets
        String::new()
    } else {
        format!("[{}]", parts.join(", "))
    }
}

/// Print formatted output for a single profile's inventory.
fn print_profile_inventory(inv: &ProfileInventory) {
    let total_plugins = inv.plugins.len() + inv.local_plugins.len();

    println!(
        "\n{}{}Claude Code Integrations ({}){}",
        output::BOLD, output::CYAN, inv.profile, output::RESET
    );
    println!();

    // -- Plugins section --
    if total_plugins > 0 {
        println!(
            "{}{}Plugins ({}):{}", output::BOLD, output::CYAN, total_plugins, output::RESET
        );

        // Marketplace-installed plugins
        for p in &inv.plugins {
            let version_str = p.version.as_deref().unwrap_or("?");
            let marketplace_str = p.marketplace.as_deref().unwrap_or("unknown");
            let components = format_components(
                p.skill_count,
                p.hook_count,
                p.agent_count,
                p.command_count,
                p.mcp_server_count,
            );

            print!(
                "  {}{} v{}{}",
                output::CYAN, p.name, version_str, output::RESET
            );
            // Pad to alignment column
            let name_col = format!("{} v{}", p.name, version_str);
            let padding = 30usize.saturating_sub(name_col.len());
            print!("{}", " ".repeat(padding));

            print!(
                "{}{}{}",
                output::DIM, marketplace_str, output::RESET
            );

            if !components.is_empty() {
                // Pad marketplace column
                let mp_padding = 28usize.saturating_sub(marketplace_str.len());
                print!("{}", " ".repeat(mp_padding));
                print!("{}{}{}", output::DIM, components, output::RESET);
            }

            println!();
        }

        // Local plugins
        for p in &inv.local_plugins {
            let version_str = p.version.as_deref()
                .map(|v| format!(" v{}", v))
                .unwrap_or_default();
            let components = format_components(
                p.skill_count,
                p.hook_count,
                p.agent_count,
                p.command_count,
                p.mcp_server_count,
            );

            print!(
                "  {}{}{}{}",
                output::CYAN, p.name, version_str, output::RESET
            );
            let name_col = format!("{}{}", p.name, version_str);
            let padding = 30usize.saturating_sub(name_col.len());
            print!("{}", " ".repeat(padding));

            print!("{}local{}", output::DIM, output::RESET);

            if !components.is_empty() {
                let mp_padding = 28usize.saturating_sub("local".len());
                print!("{}", " ".repeat(mp_padding));
                print!("{}{}{}", output::DIM, components, output::RESET);
            }

            println!();
        }

        println!();
    }

    // -- Standalone Skills section --
    if !inv.standalone_skills.is_empty() {
        println!(
            "{}{}Standalone Skills ({}):{}", output::BOLD, output::CYAN,
            inv.standalone_skills.len(), output::RESET
        );

        for s in &inv.standalone_skills {
            print!("  {}{}{}", output::CYAN, s.name, output::RESET);
            let padding = 30usize.saturating_sub(s.name.len());
            print!("{}", " ".repeat(padding));
            println!("{}{}{}", output::DIM, s.source, output::RESET);
        }

        println!();
    }

    // -- Marketplaces section --
    if !inv.marketplaces.is_empty() {
        println!(
            "{}{}Marketplaces ({}):{}", output::BOLD, output::CYAN,
            inv.marketplaces.len(), output::RESET
        );

        for m in &inv.marketplaces {
            let source_str = m.repo.as_deref().unwrap_or(&m.source_type);
            print!("  {}{}{}", output::CYAN, m.name, output::RESET);
            let padding = 30usize.saturating_sub(m.name.len());
            print!("{}", " ".repeat(padding));
            println!("{}{}{}", output::DIM, source_str, output::RESET);
        }

        println!();
    }

    // -- Empty state --
    if total_plugins == 0 && inv.standalone_skills.is_empty() && inv.marketplaces.is_empty() {
        println!("  {}No integrations found.{}", output::DIM, output::RESET);
        println!();
    }
}
