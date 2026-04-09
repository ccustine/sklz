// Copyright 2026 Metastacks LLC
// SPDX-License-Identifier: Apache-2.0

use sklz::core::lock::{
    GlobalLockFile, GlobalSkillEntry, LocalLockFile, LocalSkillEntry,
    read_global_lock, write_global_lock, read_local_lock, write_local_lock,
    compute_skill_folder_hash,
};
use tempfile::TempDir;

#[test]
fn test_global_lock_roundtrip() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join(".skill-lock.json");

    let mut lock = GlobalLockFile::new();
    lock.skills.insert("test-skill".to_string(), GlobalSkillEntry {
        source: "owner/repo".to_string(),
        source_type: "github".to_string(),
        source_url: "https://github.com/owner/repo.git".to_string(),
        git_ref: Some("main".to_string()),
        skill_path: Some("skills/test-skill/SKILL.md".to_string()),
        skill_folder_hash: "abc123".to_string(),
        installed_at: "2026-04-05T00:00:00Z".to_string(),
        updated_at: "2026-04-05T00:00:00Z".to_string(),
        plugin_name: None,
        last_scan_result: None,
    });

    write_global_lock(&path, &lock).unwrap();
    let loaded = read_global_lock(&path).unwrap();
    assert_eq!(loaded.version, 3);
    assert_eq!(loaded.skills.len(), 1);
    let entry = loaded.skills.get("test-skill").unwrap();
    assert_eq!(entry.source, "owner/repo");
    assert_eq!(entry.skill_folder_hash, "abc123");
}

#[test]
fn test_global_lock_version_mismatch_resets() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join(".skill-lock.json");

    // Write a v2 lock file (should be wiped on read)
    std::fs::write(&path, r#"{"version": 2, "skills": {"old": {}}}"#).unwrap();
    let loaded = read_global_lock(&path).unwrap();
    assert_eq!(loaded.version, 3);
    assert!(loaded.skills.is_empty());
}

#[test]
fn test_local_lock_roundtrip() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("skills-lock.json");

    let mut lock = LocalLockFile::new();
    lock.skills.insert("test-skill".to_string(), LocalSkillEntry {
        source: "owner/repo".to_string(),
        source_type: "github".to_string(),
        git_ref: Some("main".to_string()),
        hash: "deadbeef".to_string(),
    });

    write_local_lock(&path, &lock).unwrap();
    let loaded = read_local_lock(&path).unwrap();
    assert_eq!(loaded.version, 1);
    assert_eq!(loaded.skills.get("test-skill").unwrap().hash, "deadbeef");
}

#[test]
fn test_compute_skill_folder_hash() {
    let dir = TempDir::new().unwrap();
    let skill_dir = dir.path().join("my-skill");
    std::fs::create_dir_all(&skill_dir).unwrap();
    std::fs::write(skill_dir.join("SKILL.md"), "---\nname: my-skill\ndescription: test\n---\n").unwrap();
    std::fs::write(skill_dir.join("extra.txt"), "hello").unwrap();

    let hash = compute_skill_folder_hash(&skill_dir).unwrap();
    assert!(!hash.is_empty());

    // Hash should be deterministic
    let hash2 = compute_skill_folder_hash(&skill_dir).unwrap();
    assert_eq!(hash, hash2);

    // Changing content changes hash
    std::fs::write(skill_dir.join("extra.txt"), "changed").unwrap();
    let hash3 = compute_skill_folder_hash(&skill_dir).unwrap();
    assert_ne!(hash, hash3);
}

#[test]
fn test_local_lock_sorted_keys() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("skills-lock.json");

    let mut lock = LocalLockFile::new();
    lock.skills.insert("zebra".to_string(), LocalSkillEntry {
        source: "a/b".to_string(), source_type: "github".to_string(),
        git_ref: None, hash: "aaa".to_string(),
    });
    lock.skills.insert("alpha".to_string(), LocalSkillEntry {
        source: "c/d".to_string(), source_type: "github".to_string(),
        git_ref: None, hash: "bbb".to_string(),
    });

    write_local_lock(&path, &lock).unwrap();
    let content = std::fs::read_to_string(&path).unwrap();
    let alpha_pos = content.find("alpha").unwrap();
    let zebra_pos = content.find("zebra").unwrap();
    assert!(alpha_pos < zebra_pos, "Keys should be alphabetically sorted");
}