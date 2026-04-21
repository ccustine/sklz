// Copyright 2026 Metastacks LLC
// SPDX-License-Identifier: Apache-2.0

use anyhow::{Result, Context};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const GLOBAL_LOCK_VERSION: u64 = 4;
const LOCAL_LOCK_VERSION: u64 = 1;

// --- Global Lock File ---

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GlobalLockFile {
    pub version: u64,
    pub skills: BTreeMap<String, GlobalSkillEntry>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub plugins: BTreeMap<String, GlobalPluginEntry>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dismissed: Option<DismissedPrompts>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_selected_agents: Option<Vec<String>>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct GlobalSkillEntry {
    pub source: String,
    pub source_type: String,
    pub source_url: String,
    #[serde(rename = "ref", skip_serializing_if = "Option::is_none")]
    pub git_ref: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub skill_path: Option<String>,
    #[serde(rename = "skillFolderHash")]
    pub skill_folder_hash: String,
    pub installed_at: String,
    pub updated_at: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub plugin_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_scan_result: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct GlobalPluginEntry {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub marketplace: Option<String>,
    pub source: String,
    pub source_type: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    pub profile: String,
    pub install_path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub git_commit_sha: Option<String>,
    pub installed_at: String,
    pub updated_at: String,
    pub components: PluginComponents,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_scan_result: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone, Default)]
pub struct PluginComponents {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub skills: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hooks: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub agents: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mcp_servers: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub commands: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct DismissedPrompts {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub find_skills_prompt: Option<bool>,
}

impl GlobalLockFile {
    pub fn new() -> Self {
        Self {
            version: GLOBAL_LOCK_VERSION,
            skills: BTreeMap::new(),
            plugins: BTreeMap::new(),
            dismissed: None,
            last_selected_agents: None,
        }
    }
}

/// Read the global lock file from the given path.
/// If version < 3, returns a fresh empty lock (same as original).
pub fn read_global_lock(path: &Path) -> Result<GlobalLockFile> {
    if !path.exists() {
        return Ok(GlobalLockFile::new());
    }

    let content = std::fs::read_to_string(path)
        .context("Failed to read global lock file")?;

    // Check version first
    let raw: serde_json::Value = serde_json::from_str(&content)
        .context("Failed to parse global lock file")?;

    let version = raw.get("version").and_then(|v| v.as_u64()).unwrap_or(0);
    if version < 3 {
        // Wipe and return fresh (backward incompatible, same as original)
        return Ok(GlobalLockFile::new());
    }

    let lock: GlobalLockFile = serde_json::from_value(raw)
        .context("Failed to deserialize global lock file")?;

    Ok(lock)
}

/// Write the global lock file.
pub fn write_global_lock(path: &Path, lock: &GlobalLockFile) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let content = serde_json::to_string_pretty(lock)?;
    std::fs::write(path, content)?;
    Ok(())
}

/// Get the default global lock file path.
pub fn global_lock_path() -> PathBuf {
    if let Ok(xdg) = std::env::var("XDG_STATE_HOME") {
        PathBuf::from(xdg).join("skills").join(".skill-lock.json")
    } else {
        std::env::var("HOME").ok().map(PathBuf::from)
            .or_else(|| dirs::home_dir())
            .unwrap_or_else(|| PathBuf::from("~"))
            .join(".agents")
            .join(".skill-lock.json")
    }
}

// --- Local Lock File ---

#[derive(Debug, Serialize, Deserialize)]
pub struct LocalLockFile {
    pub version: u64,
    pub skills: BTreeMap<String, LocalSkillEntry>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct LocalSkillEntry {
    pub source: String,
    pub source_type: String,
    #[serde(rename = "ref", skip_serializing_if = "Option::is_none")]
    pub git_ref: Option<String>,
    pub hash: String,
}

impl LocalLockFile {
    pub fn new() -> Self {
        Self {
            version: LOCAL_LOCK_VERSION,
            skills: BTreeMap::new(),
        }
    }
}

pub fn read_local_lock(path: &Path) -> Result<LocalLockFile> {
    if !path.exists() {
        return Ok(LocalLockFile::new());
    }
    let content = std::fs::read_to_string(path)?;
    let lock: LocalLockFile = serde_json::from_str(&content)?;
    Ok(lock)
}

pub fn write_local_lock(path: &Path, lock: &LocalLockFile) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let content = serde_json::to_string_pretty(lock)?;
    std::fs::write(path, content)?;
    Ok(())
}

/// Compute SHA-256 hash of all files in a skill directory.
/// Excludes .git and node_modules. Files sorted by relative path for determinism.
pub fn compute_skill_folder_hash(skill_dir: &Path) -> Result<String> {
    let mut files: Vec<(String, Vec<u8>)> = Vec::new();
    collect_files(skill_dir, skill_dir, &mut files)?;
    files.sort_by(|a, b| a.0.cmp(&b.0));

    let mut hasher = Sha256::new();
    for (rel_path, content) in &files {
        hasher.update(rel_path.as_bytes());
        hasher.update(content);
    }

    let hash = hasher.finalize();
    Ok(hash.iter().map(|b| format!("{:02x}", b)).collect())
}

fn collect_files(
    base: &Path,
    dir: &Path,
    out: &mut Vec<(String, Vec<u8>)>,
) -> Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();

        if name == ".git" || name == "node_modules" {
            continue;
        }

        if path.is_dir() {
            collect_files(base, &path, out)?;
        } else {
            let rel = path.strip_prefix(base)?.to_string_lossy().to_string();
            let content = std::fs::read(&path)?;
            out.push((rel, content));
        }
    }
    Ok(())
}