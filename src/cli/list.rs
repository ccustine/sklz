// Copyright 2026 Metastacks LLC
// SPDX-License-Identifier: Apache-2.0

use anyhow::Result;
use std::path::PathBuf;

use crate::cli::output;
use crate::core::agents::{get_all_agents, validate_agent_names, AgentConfig};
use crate::core::installer::{list_installed_skills, list_plugin_skills};
use crate::core::lock::{read_global_lock, global_lock_path};

#[derive(Debug)]
struct InstalledSkill {
    name: String,
    canonical_path: PathBuf,
    agents: Vec<String>,
    plugin_name: Option<String>,
}

pub fn run_list(global: bool, agent_filter: &[String], json: bool) -> Result<()> {
    // Validate agent names if provided
    if !agent_filter.is_empty() {
        let (_, invalid) = validate_agent_names(agent_filter);
        if !invalid.is_empty() {
            let all = get_all_agents();
            let valid_names: Vec<&str> = all.iter().map(|a| a.name.as_str()).collect();
            eprintln!(
                "{}Invalid agents: {}{}",
                output::YELLOW, invalid.join(", "), output::RESET
            );
            eprintln!(
                "{}Valid agents: {}{}",
                output::DIM, valid_names.join(", "), output::RESET
            );
            std::process::exit(1);
        }
    }

    let all_agents = get_all_agents();
    let agents_to_check: Vec<&AgentConfig> = if !agent_filter.is_empty() {
        all_agents.iter().filter(|a| agent_filter.contains(&a.name.to_string())).collect()
    } else {
        // Default to claude-shared or claude-code
        match crate::core::agents::resolve_default_agent(&all_agents) {
            Some(default) => all_agents.iter().filter(|a| a.name == default.name).collect(),
            None => all_agents.iter().collect(),
        }
    };

    // Collect installed skills across all agents
    let mut skills_map: std::collections::HashMap<String, InstalledSkill> =
        std::collections::HashMap::new();

    for agent in &agents_to_check {
        let skills_dir = if global {
            match agent.global_skills_path() {
                Some(p) => p,
                None => continue,
            }
        } else {
            agent.project_skills_dir()
        };

        let installed = list_installed_skills(&skills_dir)?;
        for skill_path in installed {
            let skill_name = skill_path
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default();

            let entry = skills_map.entry(skill_name.clone()).or_insert_with(|| {
                // Resolve to absolute canonical path
                let canonical = if skill_path.is_symlink() {
                    // read_link returns the target; resolve relative symlinks
                    let link_target = std::fs::read_link(&skill_path)
                        .unwrap_or_else(|_| skill_path.clone());
                    if link_target.is_relative() {
                        skill_path.parent()
                            .map(|p| p.join(&link_target))
                            .and_then(|p| std::fs::canonicalize(p).ok())
                            .unwrap_or_else(|| skill_path.clone())
                    } else {
                        std::fs::canonicalize(&link_target).unwrap_or(link_target)
                    }
                } else {
                    std::fs::canonicalize(&skill_path).unwrap_or_else(|_| skill_path.clone())
                };

                InstalledSkill {
                    name: skill_name.clone(),
                    canonical_path: canonical,
                    agents: Vec::new(),
                    plugin_name: None,
                }
            });

            entry.agents.push(agent.display_name.to_string());
        }

        // Also scan plugins/local/*/skills/ for plugin-installed skills
        let plugin_skills = list_plugin_skills(&skills_dir)?;
        for skill_path in plugin_skills {
            let skill_name = skill_path
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default();

            // Derive plugin name from path: .../plugins/local/<plugin>/skills/<skill>
            let plugin_name = skill_path.parent()  // skills/
                .and_then(|p| p.parent())           // <plugin>/
                .and_then(|p| p.file_name())
                .map(|n| n.to_string_lossy().to_string());

            let entry = skills_map.entry(skill_name.clone()).or_insert_with(|| {
                let canonical = std::fs::canonicalize(&skill_path)
                    .unwrap_or_else(|_| skill_path.clone());
                InstalledSkill {
                    name: skill_name.clone(),
                    canonical_path: canonical,
                    agents: Vec::new(),
                    plugin_name: plugin_name.clone(),
                }
            });

            entry.agents.push(agent.display_name.to_string());
        }
    }

    // Enrich plugin_name from the global lock file for skills that don't
    // already have it set from filesystem discovery
    if let Ok(global_lock) = read_global_lock(&global_lock_path()) {
        for (skill_name, entry) in &mut skills_map {
            if entry.plugin_name.is_none() {
                if let Some(lock_entry) = global_lock.skills.get(skill_name) {
                    if lock_entry.plugin_name.is_some() {
                        entry.plugin_name = lock_entry.plugin_name.clone();
                    }
                }
            }
        }
    }

    if skills_map.is_empty() {
        if global {
            println!("No global skills found.");
            println!("Try listing project skills without -g");
        } else {
            println!("No project skills found.");
            println!("Try listing global skills with -g");
        }
        return Ok(());
    }

    let mut skills: Vec<InstalledSkill> = skills_map.into_values().collect();
    skills.sort_by(|a, b| a.name.cmp(&b.name));

    if json {
        print_json(&skills, global)?;
    } else {
        print_table(&skills, global)?;
    }

    Ok(())
}

fn print_table(skills: &[InstalledSkill], global: bool) -> Result<()> {
    let scope = if global { "Global" } else { "Project" };
    println!("{} Skills", scope);
    println!();

    for skill in skills {
        let short_path = output::shorten_path(&skill.canonical_path);
        let plugin_badge = match &skill.plugin_name {
            Some(name) => format!(" {}[plugin: {}]{}", output::DIM, name, output::RESET),
            None => String::new(),
        };
        println!(
            "{}{}{}{} {}{}{}",
            output::CYAN, skill.name, output::RESET,
            plugin_badge,
            output::DIM, short_path, output::RESET
        );

        let agents_str = if skill.agents.len() > 5 {
            let shown: Vec<&str> = skill.agents[..5].iter().map(|s| s.as_str()).collect();
            format!("{} +{} more", shown.join(", "), skill.agents.len() - 5)
        } else if skill.agents.is_empty() {
            format!("{}not linked{}", output::YELLOW, output::RESET)
        } else {
            skill.agents.join(", ")
        };

        println!("  Agents: {}", agents_str);
        println!();
    }

    Ok(())
}

fn print_json(skills: &[InstalledSkill], global: bool) -> Result<()> {
    let scope = if global { "global" } else { "project" };
    let json_skills: Vec<serde_json::Value> = skills.iter().map(|s| {
        let mut obj = serde_json::json!({
            "name": s.name,
            "path": s.canonical_path.to_string_lossy(),
            "scope": scope,
            "agents": s.agents,
        });
        if let Some(ref plugin) = s.plugin_name {
            obj["plugin_name"] = serde_json::json!(plugin);
        }
        obj
    }).collect();

    println!("{}", serde_json::to_string_pretty(&json_skills)?);
    Ok(())
}