// Copyright 2026 Metastacks LLC
// SPDX-License-Identifier: Apache-2.0

use anyhow::{Result, bail};
use std::io::{self, IsTerminal, Write};

use crate::cli::output;
use crate::core::agents::{get_all_agents, detect_installed_agents, validate_agent_names, is_universal_agent};
use crate::core::git;
use crate::core::installer::{copy_skill_dir, install_skill_for_agent, sanitize_name};
use crate::core::lock::{
    read_global_lock, write_global_lock, read_local_lock, write_local_lock,
    global_lock_path, compute_skill_folder_hash, GlobalSkillEntry,
    LocalSkillEntry,
};
use crate::core::skills::{discover_skills, filter_skills};
use crate::core::source_parser::parse_source;
use crate::core::types::SourceType;

pub struct AddOptions {
    pub source: String,
    pub global: bool,
    pub agent_filter: Vec<String>,
    pub skill_filter: Vec<String>,
    pub list_only: bool,
    pub yes: bool,
    pub copy: bool,
    pub all: bool,
    pub full_depth: bool,
    pub no_scan: bool,
}

pub async fn run_add(opts: AddOptions) -> Result<()> {
    output::intro("sklz");

    // 1. Parse source
    let source = parse_source(&opts.source)?;
    let ref_display = source.git_ref.as_deref().unwrap_or("");
    let mut source_line = format!("Source: {}", source.original);
    if !ref_display.is_empty() {
        source_line.push_str(&format!(" @ {}{}{}", output::YELLOW, ref_display, output::RESET));
    }
    if let Some(ref sub) = source.subpath {
        source_line.push_str(&format!(" ({})", sub));
    }
    if let Some(ref filter) = source.skill_filter {
        source_line.push_str(&format!(" @{}{}{}", output::CYAN, filter, output::RESET));
    }
    output::step(&source_line);

    // 2. Validate agent filter
    if !opts.agent_filter.is_empty() {
        let (_, invalid) = validate_agent_names(&opts.agent_filter);
        if !invalid.is_empty() {
            let all = get_all_agents();
            let valid_names: Vec<&str> = all.iter().map(|a| a.name.as_str()).collect();
            output::error(
                &format!("Invalid agents: {}", invalid.join(", ")),
                &format!("Valid agents: {}", valid_names.join(", ")),
            );
            std::process::exit(1);
        }
    }

    // 3. Get skills from source
    // Keep temp_dir alive until end of function so skill paths remain valid
    let mut _temp_dir_handle: Option<tempfile::TempDir> = None;
    let mut clone_root: Option<std::path::PathBuf> = None;

    let skills = match source.source_type {
        SourceType::Local => {
            let path = std::path::PathBuf::from(&source.url);
            discover_skills(&path, opts.full_depth)?
        }
        SourceType::GitHub | SourceType::GitLab | SourceType::Git => {
            let temp_dir = git::create_temp_clone_dir()?;
            git::clone_repo(&source.url, temp_dir.path(), source.git_ref.as_deref())?;

            clone_root = Some(temp_dir.path().to_path_buf());

            let search_root = if let Some(ref sub) = source.subpath {
                temp_dir.path().join(sub)
            } else {
                temp_dir.path().to_path_buf()
            };

            let found = discover_skills(&search_root, opts.full_depth)?;
            _temp_dir_handle = Some(temp_dir); // Keep alive
            found
        }
        SourceType::WellKnown => {
            // TODO: implement well-known provider
            bail!("Well-known provider not yet implemented");
        }
    };

    // 4. Apply filters
    let include_internal = std::env::var("INSTALL_INTERNAL_SKILLS")
        .map(|v| v == "1" || v == "true")
        .unwrap_or(false);

    let skill_name_filter = opts.skill_filter.first().map(|s| s.as_str())
        .or(source.skill_filter.as_deref());

    let filtered = filter_skills(skills, skill_name_filter, include_internal);

    if filtered.is_empty() {
        output::step("No skills found");
        bail!("No valid skills found. Skills require a SKILL.md with name and description.");
    }

    output::step(&format!("Found {} skill{}", filtered.len(), if filtered.len() == 1 { "" } else { "s" }));

    // 5. List-only mode
    if opts.list_only {
        for skill in &filtered {
            let desc_oneline = skill.meta.description.lines().next().unwrap_or("").trim();
            println!(
                "  {}{}{} - {}",
                output::CYAN, skill.meta.name, output::RESET,
                desc_oneline
            );
        }
        return Ok(());
    }

    // 6. Skill selection - interactive picker when multiple skills and no filter
    let has_skill_filter = skill_name_filter.is_some();
    let filtered = if filtered.len() == 1 || has_skill_filter || opts.yes || opts.all {
        // Single skill, explicit filter, or non-interactive: use as-is
        if filtered.len() == 1 {
            let s = &filtered[0];
            println!(
                "Skill: {}{}{}",
                output::CYAN, s.meta.name, output::RESET
            );
            let desc_oneline = s.meta.description.lines().next().unwrap_or("").trim();
            println!("  {}{}{}", output::DIM, desc_oneline, output::RESET);
        } else {
            println!("Installing {} skills", filtered.len());
        }
        filtered
    } else if std::io::stdin().is_terminal() {
        // Interactive: show multi-select skill picker
        use dialoguer::MultiSelect;

        let display_items: Vec<String> = filtered.iter().map(|s| {
            let desc_oneline = s.meta.description.lines().next().unwrap_or("").trim();
            let truncated = if desc_oneline.len() > 70 {
                format!("{}...", &desc_oneline[..67])
            } else {
                desc_oneline.to_string()
            };
            format!("{:<30} {}", s.meta.name, truncated)
        }).collect();

        // Pre-select the first skill (root skill when present)
        let defaults: Vec<bool> = filtered.iter().enumerate().map(|(i, _)| i == 0).collect();

        let selections = MultiSelect::new()
            .with_prompt("Select skills to install")
            .items(&display_items)
            .defaults(&defaults)
            .interact()
            .unwrap_or_else(|_| {
                println!("Selection cancelled");
                std::process::exit(0);
            });

        if selections.is_empty() {
            bail!("No skills selected.");
        }

        let selected: Vec<_> = selections.into_iter().map(|i| filtered[i].clone()).collect();
        output::step(&format!("Selected {} skill{}", selected.len(), if selected.len() == 1 { "" } else { "s" }));
        selected
    } else {
        // Non-interactive, no -y: install all found
        println!("Installing all {} skills", filtered.len());
        filtered
    };

    // 7. Determine target agents
    let detected = detect_installed_agents();
    let agents = if opts.all {
        detected.clone()
    } else if !opts.agent_filter.is_empty() {
        detected.iter()
            .filter(|a| opts.agent_filter.contains(&a.name.to_string()))
            .cloned()
            .collect()
    } else if opts.yes {
        // Non-interactive: default to claude-shared or claude-code
        match crate::core::agents::resolve_default_agent(&detected) {
            Some(default) => vec![default.clone()],
            None => detected.clone(),
        }
    } else if std::io::stdin().is_terminal() {
        // Interactive: show multi-select checklist
        use dialoguer::MultiSelect;

        let display_items: Vec<String> = detected.iter().map(|a| {
            let path_hint = a.global_skills_path()
                .map(|p| {
                    let display = p.display().to_string();
                    display.strip_suffix("/skills")
                        .unwrap_or(&display)
                        .to_string()
                })
                .unwrap_or_default();
            format!("{:<30} {}", a.display_name, path_hint)
        }).collect();

        // Pre-select claude-shared (or claude-code as fallback)
        let defaults: Vec<bool> = detected.iter().map(|a| {
            if detected.iter().any(|d| d.name == "claude-shared") {
                a.name == "claude-shared"
            } else {
                a.name == "claude-code"
            }
        }).collect();

        let selections = MultiSelect::new()
            .with_prompt("Select target agents")
            .items(&display_items)
            .defaults(&defaults)
            .interact()
            .unwrap_or_else(|_| {
                println!("Selection cancelled");
                std::process::exit(0);
            });

        if selections.is_empty() {
            bail!("No agents selected.");
        }

        selections.iter().map(|&i| detected[i].clone()).collect()
    } else {
        // Non-interactive, no -y: use default
        match crate::core::agents::resolve_default_agent(&detected) {
            Some(default) => vec![default.clone()],
            None => detected.clone(),
        }
    };

    output::step(&format!("{} agents", agents.len()));

    if agents.is_empty() {
        bail!("No agents detected. Install an AI agent first.");
    }

    // Show agent names
    let agent_names: Vec<&str> = agents.iter().map(|a| a.display_name.as_str()).collect();
    if agent_names.len() <= 5 {
        println!(
            "Installing to: {}",
            agent_names.iter().map(|n| format!("{}{}{}", output::CYAN, n, output::RESET)).collect::<Vec<_>>().join(", ")
        );
    } else {
        println!("Installing to all {} agents", agent_names.len());
    }

    // 8. Confirmation
    if !opts.yes && !opts.all {
        print!("\nProceed with installation? [Y/n] ");
        io::stdout().flush()?;
        let mut input = String::new();
        io::stdin().read_line(&mut input)?;
        let input = input.trim().to_lowercase();
        if input == "n" || input == "no" {
            println!("Installation cancelled");
            return Ok(());
        }
    }

    // 9. Install each skill
    let canonical_base = if opts.global {
        std::env::var("HOME").ok().map(std::path::PathBuf::from)
            .or_else(|| dirs::home_dir())
            .unwrap_or_else(|| std::path::PathBuf::from("~"))
            .join(".agents/skills")
    } else {
        // Use absolute path so symlinks created later resolve correctly.
        // Symlink targets are resolved by the OS relative to the symlink's
        // parent directory, not CWD — a relative ".agents/skills" would
        // resolve to "<agent_skills_dir>/.agents/skills" which doesn't exist.
        std::env::current_dir()?.join(".agents/skills")
    };

    let mut global_lock = read_global_lock(&global_lock_path())?;
    let local_lock_path = std::path::PathBuf::from("skills-lock.json");
    let mut local_lock = read_local_lock(&local_lock_path)?;

    let now = chrono::Utc::now().to_rfc3339();
    let mut _installed_count = 0;

    // Pre-fetch all GitHub tree SHAs in a single API call
    let tree_sha_map: std::collections::HashMap<String, String> =
        if source.source_type == SourceType::GitHub {
            if let (Some(owner), Some(repo)) = (&source.owner, &source.repo) {
                // Collect all skill folder paths relative to repo root
                let skill_paths: Vec<String> = filtered.iter().filter_map(|s| {
                    if let Some(ref root) = clone_root {
                        s.path.strip_prefix(root)
                            .ok()
                            .map(|p| p.to_string_lossy().to_string())
                    } else {
                        None
                    }
                }).collect();
                let path_refs: Vec<&str> = skill_paths.iter().map(|s| s.as_str()).collect();

                match crate::core::providers::github::fetch_skill_folder_hashes_batch(
                    owner, repo, source.git_ref.as_deref(), &path_refs
                ).await {
                    Ok(map) => map,
                    Err(e) => {
                        eprintln!("{}Warning: Could not fetch tree SHAs: {}{}", output::DIM, e, output::RESET);
                        std::collections::HashMap::new()
                    }
                }
            } else {
                std::collections::HashMap::new()
            }
        } else {
            std::collections::HashMap::new()
        };

    for skill in &filtered {
        let safe_name = sanitize_name(&skill.meta.name);
        let canonical_dir = canonical_base.join(&safe_name);

        // Copy to canonical location
        std::fs::create_dir_all(&canonical_base)?;
        if canonical_dir.exists() {
            std::fs::remove_dir_all(&canonical_dir)?;
        }
        copy_skill_dir(&skill.path, &canonical_dir)?;

        // Install for each agent
        let mut symlinked_agents = Vec::new();
        let mut copied_agents = Vec::new();

        for agent in &agents {
            if is_universal_agent(&agent.name) {
                // Universal agents use .agents/skills directly - already installed
                continue;
            }

            let agent_dir = if opts.global {
                match agent.global_skills_path() {
                    Some(p) => p,
                    None => continue,
                }
            } else {
                agent.project_skills_dir()
            };

            let used_symlink = install_skill_for_agent(
                &canonical_dir,
                &agent_dir,
                &safe_name,
                opts.copy,
            )?;

            if used_symlink {
                symlinked_agents.push(agent.display_name.as_str());
            } else {
                copied_agents.push(agent.display_name.as_str());
            }
        }

        // Update lock files
        // Compute skill_path relative to repo root (not search root)
        let skill_path_relative = if let Some(ref root) = clone_root {
            skill.skill_md_path
                .strip_prefix(root)
                .map(|p| p.to_string_lossy().to_string())
                .ok()
        } else {
            skill.skill_md_path
                .strip_prefix(skill.path.parent().unwrap_or(skill.path.as_path()))
                .map(|p| p.to_string_lossy().to_string())
                .ok()
        };

        // Look up the GitHub tree SHA from the pre-fetched map
        let folder_hash = if source.source_type == SourceType::GitHub {
            let skill_folder = skill_path_relative.as_deref()
                .unwrap_or("")
                .strip_suffix("/SKILL.md")
                .unwrap_or("");
            tree_sha_map.get(skill_folder)
                .cloned()
                .unwrap_or_else(|| compute_skill_folder_hash(&canonical_dir).unwrap_or_default())
        } else {
            compute_skill_folder_hash(&canonical_dir).unwrap_or_default()
        };

        global_lock.skills.insert(safe_name.clone(), GlobalSkillEntry {
            source: source.owner.as_ref()
                .zip(source.repo.as_ref())
                .map(|(o, r)| format!("{}/{}", o, r))
                .unwrap_or_else(|| source.original.clone()),
            source_type: source.source_type.to_string(),
            source_url: source.url.clone(),
            git_ref: source.git_ref.clone(),
            skill_path: skill_path_relative,
            skill_folder_hash: folder_hash.clone(),
            installed_at: now.clone(),
            updated_at: now.clone(),
            plugin_name: None,
            last_scan_result: None,
        });

        local_lock.skills.insert(safe_name.clone(), LocalSkillEntry {
            source: source.owner.as_ref()
                .zip(source.repo.as_ref())
                .map(|(o, r)| format!("{}/{}", o, r))
                .unwrap_or_else(|| source.original.clone()),
            source_type: source.source_type.to_string(),
            git_ref: source.git_ref.clone(),
            hash: folder_hash,
        });

        // Display result
        let canonical_display = output::shorten_path(&canonical_dir);
        output::success(&canonical_display);

        let universal_agents: Vec<&str> = agents.iter()
            .filter(|a| is_universal_agent(&a.name))
            .map(|a| a.display_name.as_str())
            .collect();

        if !universal_agents.is_empty() {
            let display = if universal_agents.len() > 5 {
                format!("{} +{} more", universal_agents[..5].join(", "), universal_agents.len() - 5)
            } else {
                universal_agents.join(", ")
            };
            println!("  {}universal:{} {}", output::GREEN, output::RESET, display);
        }

        if !symlinked_agents.is_empty() {
            println!("  {}symlink \u{2192}{} {}", output::DIM, output::RESET, symlinked_agents.join(", "));
        }
        if !copied_agents.is_empty() {
            println!("  {}copy \u{2192}{} {}", output::DIM, output::RESET, copied_agents.join(", "));
        }

        _installed_count += 1;
    }

    // Write lock files
    write_global_lock(&global_lock_path(), &global_lock)?;
    if !opts.global {
        write_local_lock(&local_lock_path, &local_lock)?;
    }

    // Check for skill-plugin overlap: warn if a just-installed skill name
    // matches a skill already provided by an installed plugin
    let installed_skill_names: Vec<String> = filtered.iter()
        .map(|s| sanitize_name(&s.meta.name))
        .collect();

    // First check the global lock's plugin registry
    for (_, plugin_entry) in &global_lock.plugins {
        for plugin_skill in &plugin_entry.components.skills {
            if installed_skill_names.contains(plugin_skill) {
                output::warn(&format!(
                    "Skill '{}' is also provided by plugin '{}'. The plugin version may take precedence.",
                    plugin_skill, plugin_entry.name
                ));
            }
        }
    }

    // Also scan Claude Code profiles for plugin-provided skills on the filesystem
    {
        let profiles = crate::core::claude_plugins::discover_profiles();
        for profile in &profiles {
            let local_dir = profile.plugin_local_dir();
            let cache_dir = profile.plugin_cache_dir();

            for plugins_dir in [&local_dir, &cache_dir] {
                if !plugins_dir.exists() {
                    continue;
                }
                if let Ok(entries) = std::fs::read_dir(plugins_dir) {
                    for entry in entries.flatten() {
                        let plugin_path = entry.path();
                        if !plugin_path.is_dir() {
                            continue;
                        }
                        let plugin_name = entry.file_name().to_string_lossy().to_string();
                        let skills_subdir = plugin_path.join("skills");
                        if !skills_subdir.is_dir() {
                            continue;
                        }
                        if let Ok(skill_entries) = std::fs::read_dir(&skills_subdir) {
                            for skill_entry in skill_entries.flatten() {
                                let skill_name = skill_entry.file_name().to_string_lossy().to_string();
                                // Only warn if not already warned via lock file check above
                                if installed_skill_names.contains(&skill_name)
                                    && !global_lock.plugins.values().any(|p| {
                                        p.name == plugin_name && p.components.skills.contains(&skill_name)
                                    })
                                {
                                    output::warn(&format!(
                                        "Skill '{}' is also provided by plugin '{}'. The plugin version may take precedence.",
                                        skill_name, plugin_name
                                    ));
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    println!();
    output::outro("Review skills before use; they run with full agent permissions.");

    Ok(())
}