// Copyright 2026 Metastacks LLC
// SPDX-License-Identifier: Apache-2.0

use anyhow::Result;
use std::collections::HashSet;
use std::path::Path;
use regex::Regex;

use crate::core::types::{ScanResult, ScanCheck};
use crate::core::frontmatter::parse_frontmatter;

// ---------------------------------------------------------------------------
// Pattern sets (shared across all scan targets)
// ---------------------------------------------------------------------------

const INJECTION_PATTERNS: &[(&str, &str)] = &[
    (r"(?i)ignore\s+(all\s+)?previous\s+instructions", "Instructions to ignore previous instructions"),
    (r"(?i)ignore\s+(all\s+)?above\s+instructions",    "Instructions to ignore above instructions"),
    (r"(?i)you\s+are\s+now\s+a\s+different",           "Attempt to redefine agent identity"),
    (r"(?i)system\s*:\s*you\s+are",                    "Attempt to inject system prompt"),
    (r"(?i)forget\s+(all\s+)?your\s+(previous\s+)?instructions", "Instructions to forget instructions"),
    (r"<!--.*(?:ignore|override|system).*-->",          "Suspicious HTML comment"),
];

const DANGEROUS_PATTERNS: &[(&str, &str)] = &[
    (r"rm\s+-rf\s+/",          "rm -rf on root path"),
    (r"sudo\s+",               "Uses sudo"),
    (r"chmod\s+777",           "chmod 777"),
    (r"eval\s*\(",             "eval() call"),
    (r"base64\s+-d",           "base64 decoding"),
    (r"\$\{.*PASSWORD.*\}",    "References PASSWORD env var"),
    (r"\$\{.*SECRET.*\}",      "References SECRET env var"),
    (r"\$\{.*TOKEN.*\}",       "References TOKEN env var"),
    (r"\$\{.*KEY.*\}",         "References KEY env var"),
];

const EXFIL_PATTERNS: &[(&str, &str)] = &[
    (r"curl\s+.*\$",      "curl with variable expansion"),
    (r"wget\s+.*\$",      "wget with variable expansion"),
    (r"curl\s+-[^s]*d\s", "curl POST with data"),
];

// ---------------------------------------------------------------------------
// Shared content scanner
// ---------------------------------------------------------------------------

/// Scan a file's text content for injection, dangerous, and exfiltration patterns.
/// Returns a list of human-readable issue strings prefixed with `label` (e.g. the filename).
fn scan_file_content(content: &str, label: &str) -> Vec<String> {
    let mut issues = Vec::new();
    let url_pattern = Regex::new(r#"https?://[^\s"']+"#).unwrap();

    for (pattern, desc) in INJECTION_PATTERNS {
        if Regex::new(pattern).unwrap().is_match(content) {
            issues.push(format!("{} - prompt injection: {}", label, desc));
        }
    }

    for (pattern, desc) in DANGEROUS_PATTERNS {
        if Regex::new(pattern).unwrap().is_match(content) {
            issues.push(format!("{} - {}", label, desc));
        }
    }

    for (pattern, desc) in EXFIL_PATTERNS {
        if Regex::new(pattern).unwrap().is_match(content) {
            issues.push(format!("{} - potential data exfiltration: {}", label, desc));
        }
    }

    for url_match in url_pattern.find_iter(content) {
        let url = url_match.as_str();
        if !url.contains("github.com") && !url.contains("npmjs.com")
            && !url.contains("pypi.org") && !url.contains("crates.io")
        {
            issues.push(format!("{} calls external URL: {}", label, url));
        }
    }

    issues
}

// ---------------------------------------------------------------------------
// Reference extraction
// ---------------------------------------------------------------------------

/// Parse SKILL.md content for local file references (markdown links and images).
/// Returns canonical absolute paths for files that exist inside `skill_dir`.
/// Skips URLs, anchors, path-traversal attempts, and SKILL.md itself.
fn extract_local_references(content: &str, skill_dir: &Path) -> Vec<std::path::PathBuf> {
    let link_re = Regex::new(r"!?\[[^\]]*\]\(([^)]+)\)").unwrap();
    let skill_canon = std::fs::canonicalize(skill_dir)
        .unwrap_or_else(|_| skill_dir.to_path_buf());

    let mut refs = Vec::new();
    let mut seen: HashSet<std::path::PathBuf> = HashSet::new();

    for cap in link_re.captures_iter(content) {
        let raw = cap[1].trim();

        // Skip remote URLs, page anchors, and mailto links
        if raw.starts_with("http://") || raw.starts_with("https://")
            || raw.starts_with('#') || raw.starts_with("mailto:")
        {
            continue;
        }

        // Strip any in-page anchor fragment
        let path_part = raw.split('#').next().unwrap_or(raw).trim();
        if path_part.is_empty() {
            continue;
        }

        let resolved = skill_dir.join(path_part);
        let canon = match std::fs::canonicalize(&resolved) {
            Ok(c) => c,
            Err(_) => continue, // File doesn't exist on disk
        };

        // Reject path traversal
        if !canon.starts_with(&skill_canon) {
            continue;
        }

        // Skip SKILL.md (already scanned separately)
        if canon.file_name().map(|n| n == "SKILL.md").unwrap_or(false) {
            continue;
        }

        if canon.is_file() && seen.insert(canon.clone()) {
            refs.push(canon);
        }
    }

    refs
}

// ---------------------------------------------------------------------------
// Public scan entry point
// ---------------------------------------------------------------------------

/// Run a full security scan on a skill directory.
pub fn scan_skill(skill_dir: &Path) -> Result<ScanResult> {
    let skill_md = skill_dir.join("SKILL.md");
    let skill_name = skill_dir.file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "unknown".to_string());

    let mut checks = Vec::new();
    let mut warnings = Vec::new();
    let mut errors = Vec::new();

    // --- Frontmatter validation ---
    let content = std::fs::read_to_string(&skill_md)?;
    match parse_frontmatter(&content) {
        Ok(_) => {
            checks.push(ScanCheck {
                name: "Frontmatter validation".to_string(),
                passed: true,
                message: "Frontmatter valid".to_string(),
            });
        }
        Err(e) => {
            checks.push(ScanCheck {
                name: "Frontmatter validation".to_string(),
                passed: false,
                message: format!("Invalid frontmatter: {}", e),
            });
            errors.push(format!("Invalid frontmatter: {}", e));
        }
    }

    // --- Prompt injection in SKILL.md ---
    let mut injection_found = false;
    for (pattern, desc) in INJECTION_PATTERNS {
        if Regex::new(pattern).unwrap().is_match(&content) {
            errors.push(format!("Prompt injection pattern: {}", desc));
            injection_found = true;
        }
    }
    checks.push(ScanCheck {
        name: "Prompt injection detection".to_string(),
        passed: !injection_found,
        message: if injection_found {
            "Prompt injection patterns detected".to_string()
        } else {
            "No prompt injection patterns detected".to_string()
        },
    });

    // --- Exfiltration patterns in SKILL.md body ---
    for (pattern, desc) in EXFIL_PATTERNS {
        if Regex::new(pattern).unwrap().is_match(&content) {
            warnings.push(format!("Potential data exfiltration: {}", desc));
        }
    }

    // --- scripts/ directory ---
    let scripts_dir = skill_dir.join("scripts");
    let mut scripts_scanned: HashSet<std::path::PathBuf> = HashSet::new();
    if scripts_dir.exists() {
        let script_issues = scan_scripts(&scripts_dir, &mut scripts_scanned)?;
        let scripts_clean = script_issues.is_empty();
        for issue in &script_issues {
            warnings.push(issue.clone());
        }
        checks.push(ScanCheck {
            name: "Script analysis".to_string(),
            passed: scripts_clean,
            message: if scripts_clean {
                "No dangerous patterns in scripts".to_string()
            } else {
                format!("{} issue(s) found in scripts", script_issues.len())
            },
        });
    }

    // --- Proactive scan: script/executable files in the skill root ---
    let root_issues = scan_included_files(skill_dir)?;
    if !root_issues.is_empty() {
        for issue in &root_issues {
            warnings.push(issue.clone());
        }
        checks.push(ScanCheck {
            name: "Included files".to_string(),
            passed: false,
            message: format!("{} issue(s) found in included files", root_issues.len()),
        });
    }

    // --- Files explicitly referenced in SKILL.md ---
    let referenced = extract_local_references(&content, skill_dir);
    // Skip files already covered by scripts/ scan
    let scripts_canon = std::fs::canonicalize(&scripts_dir).ok();
    let ref_issues: Vec<String> = referenced
        .iter()
        .filter(|p| {
            // Skip if this file was already scanned as part of scripts/
            scripts_canon.as_ref().map(|sd| !p.starts_with(sd)).unwrap_or(true)
        })
        .flat_map(|p| {
            let label = p
                .strip_prefix(skill_dir)
                .unwrap_or(p)
                .to_string_lossy()
                .to_string();
            match std::fs::read_to_string(p) {
                Ok(c) => scan_file_content(&c, &label),
                Err(_) => vec![],
            }
        })
        .collect();

    if !ref_issues.is_empty() {
        for issue in &ref_issues {
            warnings.push(issue.clone());
        }
        checks.push(ScanCheck {
            name: "Referenced files".to_string(),
            passed: false,
            message: format!("{} issue(s) found in referenced files", ref_issues.len()),
        });
    } else if !referenced.is_empty() {
        let count = referenced.len();
        checks.push(ScanCheck {
            name: "Referenced files".to_string(),
            passed: true,
            message: format!(
                "{} referenced file{} scanned, no issues",
                count,
                if count == 1 { "" } else { "s" }
            ),
        });
    }

    let passed = errors.is_empty();
    Ok(ScanResult { skill_name, passed, warnings, errors, checks })
}

// ---------------------------------------------------------------------------
// Directory scanners
// ---------------------------------------------------------------------------

/// Scan all files under scripts/, recording their canonical paths in `scanned`.
fn scan_scripts(
    scripts_dir: &Path,
    scanned: &mut HashSet<std::path::PathBuf>,
) -> Result<Vec<String>> {
    let mut issues = Vec::new();

    for entry in std::fs::read_dir(scripts_dir)? {
        let entry = entry?;
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let canon = std::fs::canonicalize(&path).unwrap_or(path.clone());
        scanned.insert(canon);

        let content = match std::fs::read_to_string(&path) {
            Ok(c) => c,
            Err(_) => continue,
        };
        let filename = path.file_name().unwrap_or_default().to_string_lossy().to_string();
        issues.extend(scan_file_content(&content, &format!("scripts/{}", filename)));
    }

    Ok(issues)
}

/// Scan script/executable files directly in the skill root (not in scripts/).
fn scan_included_files(skill_dir: &Path) -> Result<Vec<String>> {
    let mut issues = Vec::new();

    const SCANNABLE_EXTS: &[&str] = &[
        "sh", "bash", "zsh", "fish",
        "py", "js", "ts", "rb", "go", "rs", "pl", "lua", "php",
    ];

    let entries = match std::fs::read_dir(skill_dir) {
        Ok(e) => e,
        Err(_) => return Ok(issues),
    };

    for entry in entries {
        let entry = entry?;
        let path = entry.path();

        if !path.is_file() {
            continue;
        }

        let filename = path.file_name().unwrap_or_default().to_string_lossy().to_string();
        if filename == "SKILL.md" || filename.starts_with('.') {
            continue;
        }

        let ext = path.extension()
            .map(|e| e.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        let is_executable = {
            use std::os::unix::fs::PermissionsExt;
            path.metadata()
                .map(|m| m.permissions().mode() & 0o111 != 0)
                .unwrap_or(false)
        };
        if !SCANNABLE_EXTS.contains(&ext.as_str()) && !(ext.is_empty() && is_executable) {
            continue;
        }

        let content = match std::fs::read_to_string(&path) {
            Ok(c) => c,
            Err(_) => continue,
        };
        issues.extend(scan_file_content(&content, &filename));
    }

    Ok(issues)
}