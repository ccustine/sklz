// Copyright 2026 Metastacks LLC
// SPDX-License-Identifier: Apache-2.0

use anyhow::Result;
use std::io::{self, Write};

use crate::cli::output;
use crate::core::agents::{get_all_agents, validate_agent_names};
use crate::core::installer::{list_installed_skills, remove_skill};
use crate::core::lock::{read_global_lock, write_global_lock, global_lock_path};

pub fn run_remove(
    global: bool,
    agent_filter: &[String],
    skill_filter: &[String],
    yes: bool,
    all: bool,
) -> Result<()> {
    let effective_yes = yes || all;
    let effective_skill_filter: Vec<String> = if all {
        vec!["*".to_string()]
    } else {
        skill_filter.to_vec()
    };
    let effective_agent_filter: Vec<String> = if all {
        vec![] // all agents
    } else {
        agent_filter.to_vec()
    };

    // Validate agent names
    if !effective_agent_filter.is_empty() {
        let (_, invalid) = validate_agent_names(&effective_agent_filter);
        if !invalid.is_empty() {
            output::error(
                &format!("Invalid agents: {}", invalid.join(", ")),
                "",
            );
            std::process::exit(1);
        }
    }

    let all_agents = get_all_agents();
    let agents: Vec<_> = if !effective_agent_filter.is_empty() {
        all_agents.iter()
            .filter(|a| effective_agent_filter.contains(&a.name.to_string()))
            .collect()
    } else if effective_yes {
        // Non-interactive: default to claude-shared or claude-code
        match crate::core::agents::resolve_default_agent(&all_agents) {
            Some(default) => all_agents.iter().filter(|a| a.name == default.name).collect(),
            None => all_agents.iter().collect(),
        }
    } else {
        // Default to claude-shared or claude-code
        match crate::core::agents::resolve_default_agent(&all_agents) {
            Some(default) => all_agents.iter().filter(|a| a.name == default.name).collect(),
            None => all_agents.iter().collect(),
        }
    };

    // Find skills to remove
    let mut to_remove: Vec<(String, std::path::PathBuf)> = Vec::new();

    for agent in &agents {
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
            let name = skill_path.file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default();

            let matches = effective_skill_filter.is_empty()
                || effective_skill_filter.contains(&"*".to_string())
                || effective_skill_filter.contains(&name);

            if matches {
                to_remove.push((name, skill_path));
            }
        }
    }

    // Also check canonical .agents/skills/
    let canonical_base = if global {
        std::env::var("HOME").ok().map(std::path::PathBuf::from)
            .or_else(|| dirs::home_dir())
            .unwrap_or_else(|| std::path::PathBuf::from("~"))
            .join(".agents/skills")
    } else {
        std::path::PathBuf::from(".agents/skills")
    };

    if canonical_base.exists() {
        let installed = list_installed_skills(&canonical_base)?;
        for skill_path in installed {
            let name = skill_path.file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default();

            let matches = effective_skill_filter.is_empty()
                || effective_skill_filter.contains(&"*".to_string())
                || effective_skill_filter.contains(&name);

            if matches && !to_remove.iter().any(|(n, _)| n == &name) {
                to_remove.push((name, skill_path));
            }
        }
    }

    // Deduplicate by name
    to_remove.sort_by(|a, b| a.0.cmp(&b.0));
    to_remove.dedup_by(|a, b| a.0 == b.0);

    if to_remove.is_empty() {
        println!("No skills found to remove.");
        return Ok(());
    }

    // Show what will be removed
    println!("Skills to remove:");
    for (name, _) in &to_remove {
        println!("  {}{}{}", output::CYAN, name, output::RESET);
    }

    // Confirmation
    if !effective_yes {
        print!("\nProceed? [Y/n] ");
        io::stdout().flush()?;
        let mut input = String::new();
        io::stdin().read_line(&mut input)?;
        if input.trim().to_lowercase() == "n" {
            println!("Removal cancelled");
            return Ok(());
        }
    }

    // Remove skills
    let mut removed = 0;
    let mut failed = 0;

    for (name, _path) in &to_remove {
        // Remove from all agent directories
        for agent in &agents {
            let skills_dir = if global {
                match agent.global_skills_path() {
                    Some(p) => p,
                    None => continue,
                }
            } else {
                agent.project_skills_dir()
            };

            let agent_skill = skills_dir.join(name);
            if agent_skill.exists() || agent_skill.is_symlink() {
                let _ = remove_skill(&skills_dir, name);
            }
        }

        // Remove from canonical
        let canonical = canonical_base.join(name);
        if canonical.exists() {
            match std::fs::remove_dir_all(&canonical) {
                Ok(()) => {}
                Err(e) => {
                    output::fail(&format!("{}: {}", name, e));
                    failed += 1;
                    continue;
                }
            }
        }

        removed += 1;
    }

    // Update lock file
    let mut lock = read_global_lock(&global_lock_path())?;
    for (name, _) in &to_remove {
        lock.skills.remove(name);
    }
    write_global_lock(&global_lock_path(), &lock)?;

    if removed > 0 {
        output::success(&format!("Successfully removed {} skill(s)", removed));
    }
    if failed > 0 {
        output::fail(&format!("Failed to remove {} skill(s)", failed));
    }

    Ok(())
}