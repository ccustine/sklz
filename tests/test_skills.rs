// Copyright 2026 Metastacks LLC
// SPDX-License-Identifier: Apache-2.0

use sklz::core::skills::discover_skills;
use tempfile::TempDir;
use std::fs;

#[test]
fn test_discover_root_skill() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("SKILL.md"),
        "---\nname: root-skill\ndescription: A root skill\n---\n",
    ).unwrap();

    let skills = discover_skills(dir.path(), false).unwrap();
    assert_eq!(skills.len(), 1);
    assert_eq!(skills[0].meta.name, "root-skill");
}

#[test]
fn test_discover_skills_subdir() {
    let dir = TempDir::new().unwrap();
    let skills_dir = dir.path().join("skills").join("my-skill");
    fs::create_dir_all(&skills_dir).unwrap();
    fs::write(
        skills_dir.join("SKILL.md"),
        "---\nname: my-skill\ndescription: test\n---\n",
    ).unwrap();

    let skills = discover_skills(dir.path(), false).unwrap();
    assert_eq!(skills.len(), 1);
    assert_eq!(skills[0].meta.name, "my-skill");
}

#[test]
fn test_discover_deduplicates_by_name() {
    let dir = TempDir::new().unwrap();

    // Same skill in two locations
    let loc1 = dir.path().join("skills").join("dup");
    let loc2 = dir.path().join(".agents").join("skills").join("dup");
    fs::create_dir_all(&loc1).unwrap();
    fs::create_dir_all(&loc2).unwrap();
    fs::write(loc1.join("SKILL.md"), "---\nname: dup\ndescription: test\n---\n").unwrap();
    fs::write(loc2.join("SKILL.md"), "---\nname: dup\ndescription: test\n---\n").unwrap();

    let skills = discover_skills(dir.path(), false).unwrap();
    assert_eq!(skills.len(), 1);
}

#[test]
fn test_discover_full_depth() {
    let dir = TempDir::new().unwrap();
    // Root has SKILL.md
    fs::write(dir.path().join("SKILL.md"), "---\nname: root\ndescription: root\n---\n").unwrap();
    // Nested also has one (deep, no immediate sub-skills)
    let nested = dir.path().join("sub").join("nested");
    fs::create_dir_all(&nested).unwrap();
    fs::write(nested.join("SKILL.md"), "---\nname: nested\ndescription: nested\n---\n").unwrap();

    // Both found: root + recursive fallback finds nested (no immediate sub-skills)
    let skills = discover_skills(dir.path(), false).unwrap();
    assert_eq!(skills.len(), 2);
    assert_eq!(skills[0].meta.name, "root");

    // With full_depth, same result
    let skills = discover_skills(dir.path(), true).unwrap();
    assert_eq!(skills.len(), 2);
}

#[test]
fn test_discover_skips_deep_scan_when_immediate_skills_found() {
    let dir = TempDir::new().unwrap();
    // Root has SKILL.md
    fs::write(dir.path().join("SKILL.md"), "---\nname: root\ndescription: root\n---\n").unwrap();
    // Immediate child with SKILL.md
    let child = dir.path().join("child-skill");
    fs::create_dir_all(&child).unwrap();
    fs::write(child.join("SKILL.md"), "---\nname: child-skill\ndescription: child\n---\n").unwrap();
    // Deeply nested skill
    let deep = dir.path().join("deep").join("nested").join("skill");
    fs::create_dir_all(&deep).unwrap();
    fs::write(deep.join("SKILL.md"), "---\nname: deep-skill\ndescription: deep\n---\n").unwrap();

    // Without full_depth: root + immediate child found, deep is skipped
    let skills = discover_skills(dir.path(), false).unwrap();
    assert_eq!(skills.len(), 2);

    // With full_depth: all three found
    let skills = discover_skills(dir.path(), true).unwrap();
    assert_eq!(skills.len(), 3);
}