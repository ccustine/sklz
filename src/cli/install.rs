// Copyright 2026 Metastacks LLC
// SPDX-License-Identifier: Apache-2.0

use anyhow::Result;

use crate::cli::output;
use crate::core::lock::read_local_lock;

pub fn run_install_from_lock(global: bool, agent_filter: &[String], _yes: bool) -> Result<()> {
    let lock_path = std::path::PathBuf::from("skills-lock.json");

    if !lock_path.exists() {
        anyhow::bail!("No skills-lock.json found. Nothing to restore.");
    }

    let lock = read_local_lock(&lock_path)?;

    if lock.skills.is_empty() {
        println!("skills-lock.json is empty. Nothing to restore.");
        return Ok(());
    }

    println!("Restoring {} skill(s) from skills-lock.json...", lock.skills.len());
    println!();

    let exe = std::env::current_exe()?;

    for (name, entry) in &lock.skills {
        let source = if let Some(ref r) = entry.git_ref {
            format!("{}#{}", entry.source, r)
        } else {
            entry.source.clone()
        };

        println!("Restoring {}...", name);

        let mut cmd = std::process::Command::new(&exe);
        cmd.args(["add", &source, "-y", "--no-scan"]);

        if global {
            cmd.arg("-g");
        }

        for agent in agent_filter {
            cmd.args(["-a", agent]);
        }

        let status = cmd.status();

        match status {
            Ok(s) if s.success() => output::success(&format!("Restored {}", name)),
            Ok(_) => output::fail(&format!("Failed to restore {}", name)),
            Err(e) => output::fail(&format!("Failed to restore {}: {}", name, e)),
        }
    }

    Ok(())
}