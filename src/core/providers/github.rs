// Copyright 2026 Metastacks LLC
// SPDX-License-Identifier: Apache-2.0

use anyhow::{Result, bail};
use serde::Deserialize;

#[derive(Deserialize)]
struct TreeResponse {
    tree: Vec<TreeEntry>,
}

#[derive(Deserialize)]
struct TreeEntry {
    path: String,
    #[serde(rename = "type")]
    entry_type: String,
    sha: String,
}

/// Fetch the tree SHA for a specific folder in a GitHub repo.
/// Uses GitHub Trees API: GET /repos/{owner}/{repo}/git/trees/{branch}?recursive=1
pub async fn fetch_skill_folder_hash(
    owner: &str,
    repo: &str,
    branch: Option<&str>,
    skill_folder_path: &str,
) -> Result<String> {
    let client = reqwest::Client::new();
    let token = get_github_token();

    // Try main first, then master
    let branches = if let Some(b) = branch {
        vec![b.to_string()]
    } else {
        vec!["main".to_string(), "master".to_string()]
    };

    for branch_name in &branches {
        let url = format!(
            "https://api.github.com/repos/{}/{}/git/trees/{}?recursive=1",
            owner, repo, branch_name
        );

        let mut req = client.get(&url)
            .header("User-Agent", "sklz")
            .header("Accept", "application/vnd.github.v3+json");

        if let Some(ref t) = token {
            req = req.header("Authorization", format!("Bearer {}", t));
        }

        let resp = req.send().await?;

        if resp.status() == 404 {
            continue;
        }

        if !resp.status().is_success() {
            continue;
        }

        let tree_resp: TreeResponse = resp.json().await?;

        // Find the folder's tree SHA
        // The skill_folder_path might be like "skills/react-best-practices/SKILL.md"
        // We want the parent folder's SHA
        let folder_path = skill_folder_path
            .strip_suffix("/SKILL.md")
            .unwrap_or(skill_folder_path);

        for entry in &tree_resp.tree {
            if entry.path == folder_path && entry.entry_type == "tree" {
                return Ok(entry.sha.clone());
            }
        }

        bail!("Skill folder '{}' not found in repo tree", folder_path);
    }

    bail!("Could not access repository {}/{}", owner, repo)
}

/// Fetch tree SHAs for multiple skill folders in a single API call.
/// Returns a map of folder_path -> tree SHA.
pub async fn fetch_skill_folder_hashes_batch(
    owner: &str,
    repo: &str,
    branch: Option<&str>,
    skill_folder_paths: &[&str],
) -> Result<std::collections::HashMap<String, String>> {
    let client = reqwest::Client::new();
    let token = get_github_token();

    let branches = if let Some(b) = branch {
        vec![b.to_string()]
    } else {
        vec!["main".to_string(), "master".to_string()]
    };

    for branch_name in &branches {
        let url = format!(
            "https://api.github.com/repos/{}/{}/git/trees/{}?recursive=1",
            owner, repo, branch_name
        );

        let mut req = client.get(&url)
            .header("User-Agent", "sklz")
            .header("Accept", "application/vnd.github.v3+json");

        if let Some(ref t) = token {
            req = req.header("Authorization", format!("Bearer {}", t));
        }

        let resp = req.send().await?;

        if resp.status() == 404 {
            continue;
        }
        if !resp.status().is_success() {
            continue;
        }

        let tree_resp: TreeResponse = resp.json().await?;

        let mut result = std::collections::HashMap::new();
        for folder_path in skill_folder_paths {
            let clean_path = folder_path
                .strip_suffix("/SKILL.md")
                .unwrap_or(folder_path);

            for entry in &tree_resp.tree {
                if entry.path == clean_path && entry.entry_type == "tree" {
                    result.insert(clean_path.to_string(), entry.sha.clone());
                    break;
                }
            }
        }

        return Ok(result);
    }

    bail!("Could not access repository {}/{}", owner, repo)
}

/// Get GitHub token from environment or gh CLI.
pub fn get_github_token() -> Option<String> {
    std::env::var("GITHUB_TOKEN").ok()
        .or_else(|| std::env::var("GH_TOKEN").ok())
        .or_else(|| {
            std::process::Command::new("gh")
                .args(["auth", "token"])
                .output()
                .ok()
                .and_then(|o| {
                    if o.status.success() {
                        Some(String::from_utf8_lossy(&o.stdout).trim().to_string())
                    } else {
                        None
                    }
                })
        })
}