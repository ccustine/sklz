// Copyright 2026 Metastacks LLC
// SPDX-License-Identifier: Apache-2.0

use anyhow::Result;

use crate::cli::output;
use crate::core::lock::{read_global_lock, global_lock_path};
use crate::core::providers::github;

pub async fn run_update() -> Result<()> {
    println!("Checking for skill updates...");
    println!();

    let lock = read_global_lock(&global_lock_path())?;

    if lock.skills.is_empty() {
        println!("No skills tracked in lock file.");
        println!("Install skills with sklz add <package>");
        return Ok(());
    }

    // Find outdated skills (same logic as check)
    let mut outdated = Vec::new();

    for (name, entry) in &lock.skills {
        if entry.source_type != "github" || entry.skill_folder_hash.is_empty() || entry.skill_path.is_none() {
            continue;
        }

        let parts: Vec<&str> = entry.source.split('/').collect();
        if parts.len() != 2 {
            continue;
        }

        match github::fetch_skill_folder_hash(
            parts[0],
            parts[1],
            entry.git_ref.as_deref(),
            entry.skill_path.as_deref().unwrap_or(""),
        ).await {
            Ok(latest_hash) => {
                if latest_hash != entry.skill_folder_hash {
                    outdated.push((name.clone(), entry.clone()));
                }
            }
            Err(_) => {} // Skip errors silently during update
        }
    }

    if outdated.is_empty() {
        output::success("All skills are up to date");
        return Ok(());
    }

    println!("Updating {} skill(s)...", outdated.len());
    println!();

    let exe = std::env::current_exe()?;

    for (name, entry) in &outdated {
        let source = if entry.git_ref.is_some() {
            format!("{}#{}", entry.source, entry.git_ref.as_deref().unwrap_or(""))
        } else {
            entry.source.clone()
        };

        println!("Updating {}...", name);

        let status = std::process::Command::new(&exe)
            .args(["add", &source, "-g", "-y"])
            .status();

        match status {
            Ok(s) if s.success() => output::success(&format!("Updated {}", name)),
            Ok(_) => output::fail(&format!("Failed to update {}", name)),
            Err(e) => output::fail(&format!("Failed to update {}: {}", name, e)),
        }
    }

    Ok(())
}