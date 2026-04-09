// Copyright 2026 Metastacks LLC
// SPDX-License-Identifier: Apache-2.0

use anyhow::{Result, bail};
use serde::Deserialize;

#[derive(Deserialize)]
struct WellKnownIndex {
    skills: Vec<WellKnownSkill>,
}

#[derive(Deserialize)]
pub struct WellKnownSkill {
    pub name: String,
    pub description: Option<String>,
    pub files: Vec<String>,
}

/// Discover skills from a well-known endpoint.
/// Tries /.well-known/agent-skills/index.json first, then /.well-known/skills/index.json.
pub async fn discover_wellknown(base_url: &str) -> Result<Vec<WellKnownSkill>> {
    let client = reqwest::Client::new();
    let base = base_url.trim_end_matches('/');

    let preferred = format!("{}/.well-known/agent-skills/index.json", base);
    let legacy = format!("{}/.well-known/skills/index.json", base);

    for url in &[preferred, legacy] {
        let resp = client.get(url)
            .header("User-Agent", "sklz")
            .send()
            .await;

        if let Ok(resp) = resp {
            if resp.status().is_success() {
                let index: WellKnownIndex = resp.json().await?;
                return Ok(index.skills);
            }
        }
    }

    bail!(
        "No skills found at this URL. Make sure the server has a \
         /.well-known/agent-skills/index.json or /.well-known/skills/index.json file."
    );
}

/// Fetch a single skill's files from a well-known endpoint.
pub async fn fetch_wellknown_skill(
    base_url: &str,
    skill: &WellKnownSkill,
    target_dir: &std::path::Path,
) -> Result<()> {
    let client = reqwest::Client::new();
    let base = base_url.trim_end_matches('/');

    std::fs::create_dir_all(target_dir)?;

    let paths = [
        format!("{}/.well-known/agent-skills/{}", base, skill.name),
        format!("{}/.well-known/skills/{}", base, skill.name),
    ];

    for file_name in &skill.files {
        let mut fetched = false;
        for base_path in &paths {
            let url = format!("{}/{}", base_path, file_name);
            let resp = client.get(&url)
                .header("User-Agent", "sklz")
                .send()
                .await;

            if let Ok(resp) = resp {
                if resp.status().is_success() {
                    let content = resp.bytes().await?;
                    let file_path = target_dir.join(file_name);
                    if let Some(parent) = file_path.parent() {
                        std::fs::create_dir_all(parent)?;
                    }
                    std::fs::write(&file_path, &content)?;
                    fetched = true;
                    break;
                }
            }
        }
        if !fetched {
            anyhow::bail!("Failed to fetch file '{}' for skill '{}'", file_name, skill.name);
        }
    }

    Ok(())
}