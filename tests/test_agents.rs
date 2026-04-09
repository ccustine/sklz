// Copyright 2026 Metastacks LLC
// SPDX-License-Identifier: Apache-2.0

use sklz::core::agents::{get_builtin_agents, get_all_agents};

#[test]
fn test_claude_code_agent_from_discovery() {
    // If ~/.claude exists, claude-code should appear in get_all_agents()
    let home = std::env::var("HOME").unwrap();
    let claude_dir = std::path::PathBuf::from(&home).join(".claude");
    if claude_dir.exists() {
        let agents = get_all_agents();
        let claude = agents.iter().find(|a| a.name == "claude-code");
        assert!(claude.is_some(), "~/.claude exists but claude-code not found in agents");
        let claude = claude.unwrap();
        assert_eq!(claude.display_name, "Claude Code");
        assert_eq!(claude.skills_dir, ".claude/skills");
    }
}

#[test]
fn test_universal_agent() {
    let agents = get_builtin_agents();
    let universal: Vec<_> = agents.iter().filter(|a| a.universal).collect();
    assert!(!universal.is_empty());
    for a in &universal {
        assert_eq!(a.skills_dir, ".agents/skills");
    }
}

#[test]
fn test_agent_count() {
    let agents = get_builtin_agents();
    assert!(agents.len() >= 40, "Expected at least 40 agents, got {}", agents.len());
}

#[test]
fn test_cursor_agent() {
    let agents = get_builtin_agents();
    let cursor = agents.iter().find(|a| a.name == "cursor").unwrap();
    assert_eq!(cursor.skills_dir, ".cursor/skills");
}

#[test]
fn test_detect_installed_uses_home_dir() {
    let home = std::env::var("HOME").unwrap();
    let claude_dir = std::path::PathBuf::from(&home).join(".claude");
    if claude_dir.exists() {
        let agents = get_all_agents();
        let claude = agents.iter().find(|a| a.name == "claude-code");
        assert!(claude.is_some());
    }
}

#[test]
fn test_agent_config_owned_strings() {
    let agents = get_builtin_agents();
    let cursor = agents.iter().find(|a| a.name == "cursor").unwrap();
    let name: String = cursor.name.clone();
    let display: String = cursor.display_name.clone();
    assert_eq!(name, "cursor");
    assert_eq!(display, "Cursor");
}