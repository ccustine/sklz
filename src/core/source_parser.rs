// Copyright 2026 Metastacks LLC
// SPDX-License-Identifier: Apache-2.0

use anyhow::{Result, bail};
use crate::core::types::{SourceInfo, SourceType};

/// Parse a CLI source argument into a structured SourceInfo.
///
/// Supported formats:
/// - GitHub shorthand: owner/repo, owner/repo@skill, owner/repo#branch, owner/repo/sub/path
/// - Full URLs: https://github.com/..., https://gitlab.com/...
/// - Git SSH: git@github.com:owner/repo.git
/// - Local paths: ./path, /absolute/path
/// - Well-known: https://example.com (non-GitHub/GitLab HTTPS URLs)
pub fn parse_source(input: &str) -> Result<SourceInfo> {
    let input = input.trim();

    if input.is_empty() {
        bail!("Empty source");
    }

    // Git SSH: git@host:owner/repo.git
    if input.starts_with("git@") {
        return Ok(SourceInfo {
            source_type: SourceType::Git,
            url: input.to_string(),
            owner: None,
            repo: None,
            git_ref: None,
            subpath: None,
            skill_filter: None,
            original: input.to_string(),
        });
    }

    // Local paths
    if input.starts_with("./") || input.starts_with("../") || input.starts_with('/') {
        return Ok(SourceInfo {
            source_type: SourceType::Local,
            url: input.to_string(),
            owner: None,
            repo: None,
            git_ref: None,
            subpath: None,
            skill_filter: None,
            original: input.to_string(),
        });
    }

    // Full URLs
    if input.starts_with("https://") || input.starts_with("http://") {
        return parse_url(input);
    }

    // GitHub shorthand: owner/repo[/subpath][#branch][@skill]
    parse_github_shorthand(input)
}

fn parse_url(input: &str) -> Result<SourceInfo> {
    let url = url_without_trailing_slash(input);

    if url.contains("github.com") {
        return parse_github_url(&url);
    }

    if url.contains("gitlab.com") {
        return parse_gitlab_url(&url);
    }

    // Non-GitHub/GitLab HTTPS URL - treat as well-known
    Ok(SourceInfo {
        source_type: SourceType::WellKnown,
        url: url.clone(),
        owner: None,
        repo: None,
        git_ref: None,
        subpath: None,
        skill_filter: None,
        original: input.to_string(),
    })
}

fn parse_github_url(url: &str) -> Result<SourceInfo> {
    // Remove .git suffix if present
    let url_clean = url.strip_suffix(".git").unwrap_or(url);

    // Parse: https://github.com/owner/repo[/tree/branch/path]
    let path = url_clean
        .strip_prefix("https://github.com/")
        .or_else(|| url_clean.strip_prefix("http://github.com/"))
        .unwrap_or("");

    let parts: Vec<&str> = path.splitn(4, '/').collect();
    if parts.len() < 2 {
        bail!("Invalid GitHub URL: {}", url);
    }

    let owner = parts[0].to_string();
    let repo = parts[1].to_string();

    let (git_ref, subpath) = if parts.len() >= 4 && (parts[2] == "tree" || parts[2] == "blob") {
        // https://github.com/owner/repo/tree/branch/path/to/skill
        let rest = parts[3];
        // The branch name is everything up to the first known path separator
        // Simple heuristic: take first segment as branch
        if let Some(slash_idx) = rest.find('/') {
            (
                Some(rest[..slash_idx].to_string()),
                Some(rest[slash_idx + 1..].to_string()),
            )
        } else {
            (Some(rest.to_string()), None)
        }
    } else {
        (None, None)
    };

    Ok(SourceInfo {
        source_type: SourceType::GitHub,
        url: format!("https://github.com/{}/{}.git", owner, repo),
        owner: Some(owner),
        repo: Some(repo),
        git_ref,
        subpath,
        skill_filter: None,
        original: url.to_string(),
    })
}

fn parse_gitlab_url(url: &str) -> Result<SourceInfo> {
    let url_clean = url.strip_suffix(".git").unwrap_or(url);
    let path = url_clean
        .strip_prefix("https://gitlab.com/")
        .or_else(|| url_clean.strip_prefix("http://gitlab.com/"))
        .unwrap_or("");

    let parts: Vec<&str> = path.splitn(3, '/').collect();
    if parts.len() < 2 {
        bail!("Invalid GitLab URL: {}", url);
    }

    Ok(SourceInfo {
        source_type: SourceType::GitLab,
        url: format!("https://gitlab.com/{}/{}.git", parts[0], parts[1]),
        owner: Some(parts[0].to_string()),
        repo: Some(parts[1].to_string()),
        git_ref: None,
        subpath: None,
        skill_filter: None,
        original: url.to_string(),
    })
}

fn parse_github_shorthand(input: &str) -> Result<SourceInfo> {
    // Split off #branch first
    let (main_part, fragment) = if let Some(hash_idx) = input.find('#') {
        (&input[..hash_idx], Some(&input[hash_idx + 1..]))
    } else {
        (input, None)
    };

    // Parse fragment for branch and optional @skill
    let (git_ref, fragment_skill) = match fragment {
        Some(frag) => {
            if let Some(at_idx) = frag.find('@') {
                (Some(frag[..at_idx].to_string()), Some(frag[at_idx + 1..].to_string()))
            } else {
                (Some(frag.to_string()), None)
            }
        }
        None => (None, None),
    };

    // Split off @skill from main part (only if no fragment skill)
    let (path_part, skill_filter) = if fragment_skill.is_some() {
        (main_part, fragment_skill)
    } else if let Some(at_idx) = main_part.rfind('@') {
        // Make sure @ is after owner/repo (at least one /)
        if main_part[..at_idx].contains('/') {
            (
                &main_part[..at_idx],
                Some(main_part[at_idx + 1..].to_string()),
            )
        } else {
            (main_part, None)
        }
    } else {
        (main_part, None)
    };

    // Split path: owner/repo[/subpath]
    let segments: Vec<&str> = path_part.split('/').collect();
    if segments.len() < 2 {
        bail!("Invalid source: '{}'. Expected owner/repo format.", input);
    }

    let owner = segments[0].to_string();
    let repo = segments[1].to_string();
    let subpath = if segments.len() > 2 {
        Some(segments[2..].join("/"))
    } else {
        None
    };

    Ok(SourceInfo {
        source_type: SourceType::GitHub,
        url: format!("https://github.com/{}/{}.git", owner, repo),
        owner: Some(owner),
        repo: Some(repo),
        git_ref,
        subpath,
        skill_filter,
        original: input.to_string(),
    })
}

fn url_without_trailing_slash(url: &str) -> String {
    url.trim_end_matches('/').to_string()
}