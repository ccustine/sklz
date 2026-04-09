// Copyright 2026 Metastacks LLC
// SPDX-License-Identifier: Apache-2.0

use std::fs;
use tempfile::TempDir;

use sklz::core::agents::{is_valid_claude_profile, derive_claude_profile_name, resolve_default_agent, get_all_agents};

#[test]
fn test_derive_profile_name_base() {
    let (name, display) = derive_claude_profile_name(".claude");
    assert_eq!(name, "claude-code");
    assert_eq!(display, "Claude Code");
}

#[test]
fn test_derive_profile_name_suffixed() {
    let (name, display) = derive_claude_profile_name(".claude-redhat");
    assert_eq!(name, "claude-redhat");
    assert_eq!(display, "Claude Code (redhat)");
}

#[test]
fn test_derive_profile_name_shared() {
    let (name, display) = derive_claude_profile_name(".claude-shared");
    assert_eq!(name, "claude-shared");
    assert_eq!(display, "Claude Code (shared)");
}

#[test]
fn test_valid_claude_profile_with_settings() {
    let tmp = TempDir::new().unwrap();
    let profile = tmp.path().join(".claude-test");
    fs::create_dir(&profile).unwrap();
    fs::write(profile.join("settings.json"), "{}").unwrap();
    assert!(is_valid_claude_profile(&profile));
}

#[test]
fn test_valid_claude_profile_with_projects_dir() {
    let tmp = TempDir::new().unwrap();
    let profile = tmp.path().join(".claude-test");
    fs::create_dir(&profile).unwrap();
    fs::create_dir(profile.join("projects")).unwrap();
    assert!(is_valid_claude_profile(&profile));
}

#[test]
fn test_valid_claude_profile_with_plugins_dir() {
    let tmp = TempDir::new().unwrap();
    let profile = tmp.path().join(".claude-test");
    fs::create_dir(&profile).unwrap();
    fs::create_dir(profile.join("plugins")).unwrap();
    assert!(is_valid_claude_profile(&profile));
}

#[test]
fn test_valid_claude_profile_with_claude_md() {
    let tmp = TempDir::new().unwrap();
    let profile = tmp.path().join(".claude-test");
    fs::create_dir(&profile).unwrap();
    fs::write(profile.join("CLAUDE.md"), "# test").unwrap();
    assert!(is_valid_claude_profile(&profile));
}

#[test]
fn test_valid_claude_profile_with_claude_json() {
    let tmp = TempDir::new().unwrap();
    let profile = tmp.path().join(".claude-test");
    fs::create_dir(&profile).unwrap();
    fs::write(profile.join(".claude.json"), "{}").unwrap();
    assert!(is_valid_claude_profile(&profile));
}

#[test]
fn test_invalid_claude_profile_empty_dir() {
    let tmp = TempDir::new().unwrap();
    let profile = tmp.path().join(".claude-test");
    fs::create_dir(&profile).unwrap();
    assert!(!is_valid_claude_profile(&profile));
}

#[test]
fn test_invalid_claude_profile_not_a_dir() {
    let tmp = TempDir::new().unwrap();
    let profile = tmp.path().join(".claude-test");
    fs::write(&profile, "not a directory").unwrap();
    assert!(!is_valid_claude_profile(&profile));
}

#[test]
fn test_resolve_default_prefers_shared() {
    let all = get_all_agents();
    let default = resolve_default_agent(&all);
    if all.iter().any(|a| a.name == "claude-shared") {
        assert_eq!(default.unwrap().name, "claude-shared");
    }
}

#[test]
fn test_resolve_default_falls_back_to_claude_code() {
    let all = get_all_agents();
    let has_shared = all.iter().any(|a| a.name == "claude-shared");
    let has_claude = all.iter().any(|a| a.name == "claude-code");
    if !has_shared && has_claude {
        let default = resolve_default_agent(&all);
        assert_eq!(default.unwrap().name, "claude-code");
    }
}