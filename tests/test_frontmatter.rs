// Copyright 2026 Metastacks LLC
// SPDX-License-Identifier: Apache-2.0

use sklz::core::frontmatter::parse_frontmatter;

#[test]
fn test_minimal_frontmatter() {
    let input = "---\nname: my-skill\ndescription: A test skill\n---\n\n# Body here";
    let (meta, body) = parse_frontmatter(input).unwrap();
    assert_eq!(meta.name, "my-skill");
    assert_eq!(meta.description, "A test skill");
    assert_eq!(body.trim(), "# Body here");
}

#[test]
fn test_full_frontmatter() {
    let input = r#"---
name: pdf-processing
description: Extract PDF text, fill forms, merge files. Use when handling PDFs.
license: Apache-2.0
compatibility: Requires Python 3.14+ and uv
metadata:
  author: example-org
  version: "1.0"
  internal: "true"
allowed-tools: Bash(git:*) Read
---

# PDF Processing
"#;
    let (meta, body) = parse_frontmatter(input).unwrap();
    assert_eq!(meta.name, "pdf-processing");
    assert_eq!(meta.license.as_deref(), Some("Apache-2.0"));
    assert_eq!(meta.compatibility.as_deref(), Some("Requires Python 3.14+ and uv"));
    assert_eq!(meta.metadata.as_ref().unwrap().get("author").unwrap(), "example-org");
    assert_eq!(meta.metadata.as_ref().unwrap().get("internal").unwrap(), "true");
    assert_eq!(meta.allowed_tools.as_deref(), Some("Bash(git:*) Read"));
    assert!(body.contains("# PDF Processing"));
}

#[test]
fn test_allowed_tools_as_list() {
    let input = "---\nname: my-skill\ndescription: A test skill.\nallowed-tools:\n  - Bash\n  - Read\n  - AskUserQuestion\n---\n";
    let (meta, _) = parse_frontmatter(input).unwrap();
    assert_eq!(meta.allowed_tools.as_deref(), Some("Bash Read AskUserQuestion"));
}

#[test]
fn test_allowed_tools_empty_list() {
    let input = "---\nname: my-skill\ndescription: A test skill.\nallowed-tools: []\n---\n";
    let (meta, _) = parse_frontmatter(input).unwrap();
    assert_eq!(meta.allowed_tools, None);
}

#[test]
fn test_no_frontmatter() {
    let input = "# Just markdown\nNo frontmatter here.";
    let result = parse_frontmatter(input);
    assert!(result.is_err());
}

#[test]
fn test_empty_name_fails() {
    let input = "---\nname: \ndescription: A test skill\n---\n";
    let result = parse_frontmatter(input);
    assert!(result.is_err());
}

#[test]
fn test_missing_description_fails() {
    let input = "---\nname: my-skill\n---\n";
    let result = parse_frontmatter(input);
    assert!(result.is_err());
}

#[test]
fn test_name_validation_no_uppercase() {
    let input = "---\nname: MySkill\ndescription: test\n---\n";
    let result = parse_frontmatter(input);
    assert!(result.is_err());
}

#[test]
fn test_name_validation_no_leading_hyphen() {
    let input = "---\nname: -my-skill\ndescription: test\n---\n";
    let result = parse_frontmatter(input);
    assert!(result.is_err());
}

#[test]
fn test_name_validation_no_consecutive_hyphens() {
    let input = "---\nname: my--skill\ndescription: test\n---\n";
    let result = parse_frontmatter(input);
    assert!(result.is_err());
}

#[test]
fn test_description_max_length() {
    let long_desc = "a".repeat(1025);
    let input = format!("---\nname: my-skill\ndescription: {}\n---\n", long_desc);
    let result = parse_frontmatter(&input);
    assert!(result.is_err());
}