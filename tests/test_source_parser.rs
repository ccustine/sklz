// Copyright 2026 Metastacks LLC
// SPDX-License-Identifier: Apache-2.0

use sklz::core::source_parser::parse_source;
use sklz::core::types::SourceType;

#[test]
fn test_github_shorthand() {
    let s = parse_source("vercel-labs/agent-skills").unwrap();
    assert_eq!(s.source_type, SourceType::GitHub);
    assert_eq!(s.owner.as_deref(), Some("vercel-labs"));
    assert_eq!(s.repo.as_deref(), Some("agent-skills"));
    assert_eq!(s.url, "https://github.com/vercel-labs/agent-skills.git");
    assert!(s.git_ref.is_none());
    assert!(s.skill_filter.is_none());
}

#[test]
fn test_github_shorthand_with_skill_filter() {
    let s = parse_source("vercel-labs/agent-skills@react").unwrap();
    assert_eq!(s.source_type, SourceType::GitHub);
    assert_eq!(s.skill_filter.as_deref(), Some("react"));
}

#[test]
fn test_github_shorthand_with_branch() {
    let s = parse_source("vercel-labs/agent-skills#develop").unwrap();
    assert_eq!(s.git_ref.as_deref(), Some("develop"));
}

#[test]
fn test_github_shorthand_with_branch_and_skill() {
    let s = parse_source("vercel-labs/agent-skills#develop@react").unwrap();
    assert_eq!(s.git_ref.as_deref(), Some("develop"));
    assert_eq!(s.skill_filter.as_deref(), Some("react"));
}

#[test]
fn test_github_full_url() {
    let s = parse_source("https://github.com/vercel-labs/agent-skills").unwrap();
    assert_eq!(s.source_type, SourceType::GitHub);
    assert_eq!(s.owner.as_deref(), Some("vercel-labs"));
    assert_eq!(s.repo.as_deref(), Some("agent-skills"));
}

#[test]
fn test_github_url_with_subpath() {
    let s = parse_source("https://github.com/vercel-labs/agent-skills/tree/main/skills/react").unwrap();
    assert_eq!(s.source_type, SourceType::GitHub);
    assert_eq!(s.subpath.as_deref(), Some("skills/react"));
}

#[test]
fn test_gitlab_url() {
    let s = parse_source("https://gitlab.com/owner/repo").unwrap();
    assert_eq!(s.source_type, SourceType::GitLab);
}

#[test]
fn test_git_ssh() {
    let s = parse_source("git@github.com:owner/repo.git").unwrap();
    assert_eq!(s.source_type, SourceType::Git);
    assert_eq!(s.url, "git@github.com:owner/repo.git");
}

#[test]
fn test_local_path() {
    let s = parse_source("./my-skills").unwrap();
    assert_eq!(s.source_type, SourceType::Local);
}

#[test]
fn test_local_absolute_path() {
    let s = parse_source("/tmp/my-skills").unwrap();
    assert_eq!(s.source_type, SourceType::Local);
}

#[test]
fn test_wellknown_url() {
    let s = parse_source("https://example.com").unwrap();
    assert_eq!(s.source_type, SourceType::WellKnown);
}

#[test]
fn test_github_shorthand_with_subpath() {
    let s = parse_source("vercel-labs/agent-skills/skills/react").unwrap();
    assert_eq!(s.source_type, SourceType::GitHub);
    assert_eq!(s.owner.as_deref(), Some("vercel-labs"));
    assert_eq!(s.repo.as_deref(), Some("agent-skills"));
    assert_eq!(s.subpath.as_deref(), Some("skills/react"));
}