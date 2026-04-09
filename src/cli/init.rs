// Copyright 2026 Metastacks LLC
// SPDX-License-Identifier: Apache-2.0

use anyhow::{Result, bail};
use std::path::PathBuf;

use crate::cli::output;

/// Run the `sklz init [name]` command.
pub fn run_init(name: Option<&str>) -> Result<()> {
    output::print_banner();

    let (skill_name, skill_md_path) = if let Some(name) = name {
        let dir = PathBuf::from(name);
        (name.to_string(), dir.join("SKILL.md"))
    } else {
        let cwd_name = std::env::current_dir()?
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "my-skill".to_string());
        (cwd_name, PathBuf::from("SKILL.md"))
    };

    if skill_md_path.exists() {
        bail!("Skill already exists at {}", skill_md_path.display());
    }

    // Create parent directory if needed
    if let Some(parent) = skill_md_path.parent() {
        if parent != PathBuf::from("") && parent != PathBuf::from(".") {
            std::fs::create_dir_all(parent)?;
        }
    }

    let template = format!(
        r#"---
name: {}
description: A brief description of what this skill does
---

# {}

Instructions for the agent to follow when this skill is activated.

## When to use

Describe when this skill should be used.

## Instructions

1. First step
2. Second step
3. Additional steps as needed
"#,
        skill_name, skill_name
    );

    std::fs::write(&skill_md_path, template)?;

    println!("Initialized skill: {}{}{}", output::CYAN, skill_name, output::RESET);
    println!();
    println!("Created:");
    println!("  {}", skill_md_path.display());
    println!();
    println!("Next steps:");
    println!("  1. Edit {} to define your skill instructions", skill_md_path.display());
    println!("  2. Update the name and description in the frontmatter");
    println!();
    println!("Publishing:");
    println!("  GitHub:  Push to a repo, then sklz add <owner>/<repo>");
    println!("  URL:     Host the file, then sklz add https://example.com/{}/SKILL.md", skill_name);
    println!();
    println!("Browse existing skills for inspiration at https://skills.sh/");

    Ok(())
}