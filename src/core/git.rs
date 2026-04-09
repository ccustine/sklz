// Copyright 2026 Metastacks LLC
// SPDX-License-Identifier: Apache-2.0

use anyhow::{Result, bail, Context};
use std::path::Path;
use std::time::Duration;

const CLONE_TIMEOUT_SECS: u64 = 60;

/// Clone a git repository to the target directory.
/// Uses shell `git` for reliability with SSH keys and credential helpers.
pub fn clone_repo(url: &str, target: &Path, git_ref: Option<&str>) -> Result<()> {
    let mut cmd = std::process::Command::new("git");
    cmd.arg("clone")
        .arg("--depth").arg("1");

    if let Some(r) = git_ref {
        cmd.arg("--branch").arg(r);
    }

    cmd.arg(url).arg(target);

    let output = run_with_timeout(cmd, Duration::from_secs(CLONE_TIMEOUT_SECS))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        if stderr.contains("timed out") || stderr.contains("timeout") {
            bail!(
                "Clone timed out after {}s. This often happens with private repos \
                 that require authentication.\n\
                 Ensure you have access and your SSH keys or credentials are configured:\n\
                 - For SSH: ssh-add -l (to check loaded keys)\n\
                 - For HTTPS: gh auth status (if using GitHub CLI)",
                CLONE_TIMEOUT_SECS
            );
        }
        if stderr.contains("Authentication failed") || stderr.contains("Permission denied")
            || stderr.contains("could not read Username")
        {
            bail!(
                "Authentication failed for {}.\n\
                 - For private repos, ensure you have access\n\
                 - For SSH: Check your keys with 'ssh -T git@github.com'\n\
                 - For HTTPS: Run 'gh auth login' or configure git credentials",
                url
            );
        }
        bail!("Failed to clone {}: {}", url, stderr.trim());
    }

    Ok(())
}

fn run_with_timeout(
    mut cmd: std::process::Command,
    timeout: Duration,
) -> Result<std::process::Output> {
    let mut child = cmd.stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .context("Failed to spawn git")?;

    let start = std::time::Instant::now();

    loop {
        match child.try_wait()? {
            Some(status) => {
                let stdout = child.stdout.take().map(|mut s| {
                    let mut buf = Vec::new();
                    std::io::Read::read_to_end(&mut s, &mut buf).ok();
                    buf
                }).unwrap_or_default();
                let stderr = child.stderr.take().map(|mut s| {
                    let mut buf = Vec::new();
                    std::io::Read::read_to_end(&mut s, &mut buf).ok();
                    buf
                }).unwrap_or_default();

                return Ok(std::process::Output { status, stdout, stderr });
            }
            None => {
                if start.elapsed() > timeout {
                    let _ = child.kill();
                    bail!(
                        "Clone timed out after {}s. This often happens with private repos \
                         that require authentication.\n\
                         Ensure you have access and your SSH keys or credentials are configured:\n\
                         - For SSH: ssh-add -l (to check loaded keys)\n\
                         - For HTTPS: gh auth status (if using GitHub CLI)",
                        timeout.as_secs()
                    );
                }
                std::thread::sleep(Duration::from_millis(100));
            }
        }
    }
}

/// Create a temporary directory for cloning.
pub fn create_temp_clone_dir() -> Result<tempfile::TempDir> {
    tempfile::TempDir::new().context("Failed to create temporary directory for clone")
}