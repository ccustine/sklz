// Copyright 2026 Metastacks LLC
// SPDX-License-Identifier: Apache-2.0

use anyhow::{Result, bail};
use std::path::{Path, PathBuf};
use std::fs;

/// Files to exclude when copying skill contents.
const EXCLUDED_FILES: &[&str] = &["metadata.json"];
const EXCLUDED_DIRS: &[&str] = &[".git", "__pycache__", "__pypackages__"];

/// Sanitize a skill name for safe filesystem use.
/// Lowercase, replace non-[a-z0-9._] with hyphens, strip leading/trailing dots/hyphens.
/// Max 255 chars. Falls back to "unnamed-skill".
pub fn sanitize_name(name: &str) -> String {
    let lower = name.to_lowercase();
    let sanitized: String = lower.chars().map(|c| {
        if c.is_ascii_alphanumeric() || c == '.' || c == '_' {
            c
        } else if c == '/' || c == '\\' {
            // Path separators become nothing (strip traversal)
            '\0'
        } else {
            '-'
        }
    }).filter(|c| *c != '\0').collect();

    // Strip leading/trailing dots and hyphens
    let trimmed = sanitized.trim_matches(|c: char| c == '.' || c == '-');
    if trimmed.is_empty() {
        return "unnamed-skill".to_string();
    }

    let mut result = trimmed.to_string();
    if result.len() > 255 {
        result.truncate(255);
    }
    result
}

/// Check if a target path is safely within a base directory.
/// Both paths are canonicalized. Target must be strictly inside base (not equal).
pub fn is_path_safe(target: &Path, base: &Path) -> bool {
    // Use dunce or manual normalization for paths that may not exist yet
    let norm_base = normalize_path(base);
    let norm_target = normalize_path(target);

    // Target must start with base and be longer (strictly inside)
    norm_target.starts_with(&norm_base) && norm_target != norm_base
}

fn normalize_path(path: &Path) -> PathBuf {
    let mut components = Vec::new();
    for comp in path.components() {
        match comp {
            std::path::Component::ParentDir => { components.pop(); }
            std::path::Component::CurDir => {}
            other => components.push(other),
        }
    }
    components.iter().collect()
}

/// Copy a skill directory to the canonical location, excluding dotfiles and excluded dirs.
pub fn copy_skill_dir(src: &Path, dst: &Path) -> Result<()> {
    fs::create_dir_all(dst)?;

    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().to_string();

        // Skip dotfiles
        if name.starts_with('.') {
            continue;
        }
        // Skip excluded files
        if EXCLUDED_FILES.contains(&name.as_str()) {
            continue;
        }
        // Skip excluded dirs
        if entry.path().is_dir() && EXCLUDED_DIRS.contains(&name.as_str()) {
            continue;
        }

        let dst_path = dst.join(&name);
        if entry.path().is_dir() {
            copy_skill_dir(&entry.path(), &dst_path)?;
        } else {
            fs::copy(entry.path(), &dst_path)?;
        }
    }

    Ok(())
}

/// Create a symlink from agent_skill_dir to canonical_dir.
/// Falls back to copy if symlink creation fails.
/// Returns true if symlink was created, false if copy was used.
pub fn install_skill_for_agent(
    canonical_dir: &Path,
    agent_skills_dir: &Path,
    skill_name: &str,
    force_copy: bool,
) -> Result<bool> {
    let target = agent_skills_dir.join(skill_name);
    fs::create_dir_all(agent_skills_dir)?;

    // Remove existing if present
    if target.exists() || target.is_symlink() {
        if target.is_dir() && !target.is_symlink() {
            fs::remove_dir_all(&target)?;
        } else {
            fs::remove_file(&target).or_else(|_| fs::remove_dir_all(&target))?;
        }
    }

    if force_copy {
        copy_skill_dir(canonical_dir, &target)?;
        return Ok(false);
    }

    // Try symlink first
    #[cfg(unix)]
    {
        match std::os::unix::fs::symlink(canonical_dir, &target) {
            Ok(()) => return Ok(true),
            Err(_) => {
                // Fallback to copy
                copy_skill_dir(canonical_dir, &target)?;
                return Ok(false);
            }
        }
    }

    #[cfg(windows)]
    {
        match std::os::windows::fs::symlink_dir(canonical_dir, &target) {
            Ok(()) => return Ok(true),
            Err(_) => {
                copy_skill_dir(canonical_dir, &target)?;
                return Ok(false);
            }
        }
    }

    #[cfg(not(any(unix, windows)))]
    {
        copy_skill_dir(canonical_dir, &target)?;
        Ok(false)
    }
}

/// List all installed skills in a directory (looks for subdirs containing SKILL.md).
pub fn list_installed_skills(skills_dir: &Path) -> Result<Vec<PathBuf>> {
    let mut result = Vec::new();
    if !skills_dir.exists() {
        return Ok(result);
    }
    for entry in fs::read_dir(skills_dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.is_dir() && path.join("SKILL.md").exists() {
            result.push(path);
        } else if path.is_symlink() {
            // Follow symlink
            let real = fs::read_link(&path)?;
            let resolved = if real.is_relative() {
                skills_dir.join(&real)
            } else {
                real
            };
            if resolved.join("SKILL.md").exists() {
                result.push(path);
            }
        }
    }
    result.sort();
    Ok(result)
}

/// List skills installed via plugins in an agent's config directory.
/// Scans `<config_root>/plugins/local/*/skills/*/SKILL.md`.
/// The `skills_dir` should be the agent's skills path (e.g. ~/.claude-shared/skills);
/// the config root is derived by stripping the trailing `/skills` component.
pub fn list_plugin_skills(skills_dir: &Path) -> Result<Vec<PathBuf>> {
    let mut result = Vec::new();

    // Derive config root from skills_dir (strip trailing "skills" component)
    let config_root = match skills_dir.parent() {
        Some(p) => p,
        None => return Ok(result),
    };

    let plugins_local = config_root.join("plugins").join("local");
    if !plugins_local.exists() {
        return Ok(result);
    }

    // Iterate plugins/local/<plugin>/skills/<skill>/
    for plugin_entry in fs::read_dir(&plugins_local)? {
        let plugin_entry = plugin_entry?;
        let plugin_skills = plugin_entry.path().join("skills");
        if !plugin_skills.is_dir() {
            continue;
        }
        for skill_entry in fs::read_dir(&plugin_skills)? {
            let skill_entry = skill_entry?;
            let skill_path = skill_entry.path();
            if skill_path.is_dir() && skill_path.join("SKILL.md").exists() {
                result.push(skill_path);
            }
        }
    }

    result.sort();
    Ok(result)
}

/// Remove a skill from an agent's skills directory.
pub fn remove_skill(agent_skills_dir: &Path, skill_name: &str) -> Result<()> {
    let target = agent_skills_dir.join(skill_name);
    if !target.exists() && !target.is_symlink() {
        bail!("Skill '{}' not found at {}", skill_name, target.display());
    }

    if target.is_symlink() {
        fs::remove_file(&target)?;
    } else if target.is_dir() {
        fs::remove_dir_all(&target)?;
    } else {
        fs::remove_file(&target)?;
    }

    Ok(())
}