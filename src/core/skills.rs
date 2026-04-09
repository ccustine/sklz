// Copyright 2026 Metastacks LLC
// SPDX-License-Identifier: Apache-2.0

use anyhow::Result;
use std::collections::HashSet;
use std::path::Path;

use crate::core::frontmatter::parse_frontmatter;
use crate::core::types::SkillInfo;

/// Priority directories to scan for skills (relative to search root).
const PRIORITY_DIRS: &[&str] = &[
    "skills",
    "skills/.curated",
    "skills/.experimental",
    "skills/.system",
    ".agents/skills",
    ".claude/skills",
    ".cursor/skills",
    ".cline/skills",
    ".roo/skills",
    ".windsurf/skills",
    ".gemini/skills",
    ".codex/skills",
    ".kiro/skills",
    ".junie/skills",
    ".augment/skills",
    ".trae/skills",
    ".zed/skills",
    ".github/skills",
];

const MAX_RECURSIVE_DEPTH: usize = 5;

/// Discover all skills in a directory following the priority order.
/// Returns deduplicated skills (by name, first-found wins).
///
/// When a root SKILL.md exists, it is included as the first skill but scanning
/// continues into subdirectories and priority dirs to find nested skills.
/// The `full_depth` flag controls whether a recursive fallback scan is performed
/// when priority dirs don't yield additional results.
pub fn discover_skills(root: &Path, full_depth: bool) -> Result<Vec<SkillInfo>> {
    let mut found: Vec<SkillInfo> = Vec::new();
    let mut seen_names: HashSet<String> = HashSet::new();

    // 1. Check root for SKILL.md (added first but does not short-circuit)
    if root.join("SKILL.md").exists() {
        if let Ok(skill) = parse_skill_at(root) {
            seen_names.insert(skill.meta.name.clone());
            found.push(skill);
        }
    }

    // 2. Scan immediate subdirectories for skills (catches repos like gstack
    //    where each top-level subdir has its own SKILL.md)
    scan_dir_for_skills(root, &mut found, &mut seen_names)?;

    // 3. Scan priority directories
    for dir_name in PRIORITY_DIRS {
        let dir = root.join(dir_name);
        if dir.is_dir() {
            scan_dir_for_skills(&dir, &mut found, &mut seen_names)?;
        }
    }

    // 4. Recursive fallback if nothing found beyond root (or full_depth)
    let non_root_count = found.len().saturating_sub(
        if root.join("SKILL.md").exists() { 1 } else { 0 }
    );
    if non_root_count == 0 || full_depth {
        recursive_scan(root, 0, &mut found, &mut seen_names)?;
    }

    Ok(found)
}

/// Parse a SKILL.md at the given directory path.
pub fn parse_skill_at(skill_dir: &Path) -> Result<SkillInfo> {
    let skill_md = skill_dir.join("SKILL.md");
    let content = std::fs::read_to_string(&skill_md)?;
    let (meta, _body) = parse_frontmatter(&content)?;

    Ok(SkillInfo {
        meta,
        path: skill_dir.to_path_buf(),
        skill_md_path: skill_md,
    })
}

/// Scan a directory's immediate subdirectories for SKILL.md files.
fn scan_dir_for_skills(
    dir: &Path,
    found: &mut Vec<SkillInfo>,
    seen: &mut HashSet<String>,
) -> Result<()> {
    if !dir.exists() {
        return Ok(());
    }

    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.is_dir() && path.join("SKILL.md").exists() {
            if let Ok(skill) = parse_skill_at(&path) {
                if seen.insert(skill.meta.name.clone()) {
                    found.push(skill);
                }
            }
        }
    }

    Ok(())
}

/// Recursively scan for SKILL.md up to MAX_RECURSIVE_DEPTH.
fn recursive_scan(
    dir: &Path,
    depth: usize,
    found: &mut Vec<SkillInfo>,
    seen: &mut HashSet<String>,
) -> Result<()> {
    if depth >= MAX_RECURSIVE_DEPTH {
        return Ok(());
    }

    let entries = match std::fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => return Ok(()),
    };

    for entry in entries {
        let entry = entry?;
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();

        // Skip hidden dirs and common excludes
        if name.starts_with('.') || name == "node_modules" || name == "__pycache__" {
            continue;
        }

        if path.is_dir() {
            if path.join("SKILL.md").exists() {
                if let Ok(skill) = parse_skill_at(&path) {
                    if seen.insert(skill.meta.name.clone()) {
                        found.push(skill);
                    }
                }
            }
            recursive_scan(&path, depth + 1, found, seen)?;
        }
    }

    Ok(())
}

/// Filter skills, optionally excluding internal ones.
pub fn filter_skills(
    skills: Vec<SkillInfo>,
    skill_filter: Option<&str>,
    include_internal: bool,
) -> Vec<SkillInfo> {
    skills.into_iter().filter(|s| {
        // Filter by name if specified
        if let Some(filter) = skill_filter {
            if s.meta.name != filter {
                return false;
            }
        }
        // Filter internal skills
        if !include_internal {
            if let Some(ref metadata) = s.meta.metadata {
                if metadata.get("internal").map(|v| v == "true").unwrap_or(false) {
                    return false;
                }
            }
        }
        true
    }).collect()
}