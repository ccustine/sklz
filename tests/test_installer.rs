// Copyright 2026 Metastacks LLC
// SPDX-License-Identifier: Apache-2.0

use sklz::core::installer::{sanitize_name, is_path_safe};
use std::path::Path;

#[test]
fn test_sanitize_normal_name() {
    assert_eq!(sanitize_name("my-skill"), "my-skill");
}

#[test]
fn test_sanitize_uppercase() {
    assert_eq!(sanitize_name("MySkill"), "myskill");
}

#[test]
fn test_sanitize_special_chars() {
    // Special chars become hyphens, trailing hyphens are stripped
    assert_eq!(sanitize_name("my skill!@#"), "my-skill");
}

#[test]
fn test_sanitize_path_traversal() {
    // Path separators are stripped, dots trimmed from leading position
    assert_eq!(sanitize_name("../../../etc/passwd"), "etcpasswd");
}

#[test]
fn test_sanitize_empty() {
    assert_eq!(sanitize_name(""), "unnamed-skill");
}

#[test]
fn test_sanitize_dots_only() {
    assert_eq!(sanitize_name("..."), "unnamed-skill");
}

#[test]
fn test_sanitize_max_length() {
    let long_name = "a".repeat(300);
    let result = sanitize_name(&long_name);
    assert!(result.len() <= 255);
}

#[test]
fn test_path_safe_valid() {
    let base = Path::new("/home/user/.agents/skills");
    let target = Path::new("/home/user/.agents/skills/my-skill");
    assert!(is_path_safe(target, base));
}

#[test]
fn test_path_safe_traversal() {
    let base = Path::new("/home/user/.agents/skills");
    let target = Path::new("/home/user/.agents/skills/../../../etc/passwd");
    assert!(!is_path_safe(target, base));
}

#[test]
fn test_path_safe_exact_base() {
    let base = Path::new("/home/user/.agents/skills");
    let target = Path::new("/home/user/.agents/skills");
    // Target IS the base - not safe (needs to be inside)
    assert!(!is_path_safe(target, base));
}