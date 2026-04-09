// Copyright 2026 Metastacks LLC
// SPDX-License-Identifier: Apache-2.0

use anyhow::Result;

use crate::cli::output;
use crate::core::lock::{read_global_lock, global_lock_path};
use crate::core::providers::github;

pub async fn run_check() -> Result<()> {
    println!("Checking for skill updates...");
    println!();

    let lock = read_global_lock(&global_lock_path())?;

    if lock.skills.is_empty() {
        println!("No skills tracked in lock file.");
        println!("Install skills with sklz add <package>");
        return Ok(());
    }

    // Categorize skills
    let mut checkable = Vec::new();
    let mut skipped = Vec::new();

    for (name, entry) in &lock.skills {
        if entry.source_type != "github" {
            skipped.push((name.clone(), entry.source.clone(), skip_reason(&entry.source_type)));
            continue;
        }
        if entry.skill_folder_hash.is_empty() {
            skipped.push((name.clone(), entry.source.clone(), "No version hash available".to_string()));
            continue;
        }
        if entry.skill_path.is_none() {
            skipped.push((name.clone(), entry.source.clone(), "No skill path recorded".to_string()));
            continue;
        }
        checkable.push((name.clone(), entry.clone()));
    }

    if checkable.is_empty() && !skipped.is_empty() {
        println!("{} skill(s) cannot be checked automatically:", skipped.len());
        for (name, source, reason) in &skipped {
            println!("  \u{2022} {} ({})", name, reason);
            println!("    To update: sklz add {} -g -y", source);
        }
        return Ok(());
    }

    println!("Checking {} skill(s) for updates...", checkable.len());
    println!();

    let mut updates_available = Vec::new();
    let mut errors = Vec::new();

    for (name, entry) in &checkable {
        let parts: Vec<&str> = entry.source.split('/').collect();
        if parts.len() != 2 {
            errors.push((name.clone(), entry.source.clone()));
            continue;
        }

        let owner = parts[0];
        let repo = parts[1];
        let skill_path = entry.skill_path.as_deref().unwrap_or("");

        match github::fetch_skill_folder_hash(
            owner,
            repo,
            entry.git_ref.as_deref(),
            skill_path,
        ).await {
            Ok(latest_hash) => {
                if latest_hash != entry.skill_folder_hash {
                    updates_available.push((name.clone(), entry.source.clone()));
                }
            }
            Err(_) => {
                errors.push((name.clone(), entry.source.clone()));
            }
        }
    }

    // Display results
    if updates_available.is_empty() && errors.is_empty() {
        output::success("All skills are up to date");
    }

    if !updates_available.is_empty() {
        println!("{} update(s) available:", updates_available.len());
        println!();
        for (name, source) in &updates_available {
            println!("  \u{2191} {}", name);
            println!("    source: {}", source);
            println!();
        }
        println!("Run sklz update to update all skills");
    }

    if !errors.is_empty() {
        println!();
        println!("Could not check {} skill(s) (may need reinstall)", errors.len());
        println!();
        for (name, source) in &errors {
            output::fail(name);
            println!("    source: {}", source);
        }
    }

    if !skipped.is_empty() {
        println!();
        println!("{} skill(s) cannot be checked automatically:", skipped.len());
        for (name, source, reason) in &skipped {
            println!("  \u{2022} {} ({})", name, reason);
            println!("    To update: sklz add {} -g -y", source);
        }
    }

    Ok(())
}

fn skip_reason(source_type: &str) -> String {
    match source_type {
        "local" => "Local path".to_string(),
        "git" => "Git URL (hash tracking not supported)".to_string(),
        "well-known" => "No version tracking".to_string(),
        _ => "No version tracking".to_string(),
    }
}