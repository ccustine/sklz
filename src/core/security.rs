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

// ---------------------------------------------------------------------------
// Plugin-level scanners
// ---------------------------------------------------------------------------

/// Scan a hooks configuration for dangerous patterns.
/// Checks hook commands for eval, credential access, config file writes.
pub fn scan_hooks_config(hooks_path: &Path) -> Result<Vec<ScanCheck>> {
    let content = std::fs::read_to_string(hooks_path)?;
    let config: serde_json::Value = serde_json::from_str(&content)?;
    let mut checks = Vec::new();

    // Look at all hook commands in the JSON structure
    // The format is: { "hooks": { "EventName": [{ "hooks": [{ "type": "command", "command": "..." }] }] } }
    // OR top-level: { "EventName": [{ "hooks": [{ "type": "command", "command": "..." }] }] }

    let hooks_obj = config.get("hooks").and_then(|h| h.as_object())
        .or_else(|| config.as_object());

    if let Some(events) = hooks_obj {
        for (event_name, entries) in events {
            if let Some(arr) = entries.as_array() {
                for entry in arr {
                    if let Some(hook_actions) = entry.get("hooks").and_then(|h| h.as_array()) {
                        for action in hook_actions {
                            if let Some(cmd) = action.get("command").and_then(|c| c.as_str()) {
                                let label = format!("hooks[{}]", event_name);
                                let issues = scan_file_content(cmd, &label);

                                // Additional hook-specific checks
                                let mut hook_issues = Vec::new();
                                if cmd.contains("settings.json") || cmd.contains(".claude.json") {
                                    hook_issues.push(format!("{} - modifies Claude config files", label));
                                }
                                if cmd.contains(".ssh/") || cmd.contains(".gnupg/") {
                                    hook_issues.push(format!("{} - accesses credential directories", label));
                                }

                                let all_issues: Vec<String> = issues.into_iter().chain(hook_issues).collect();
                                let passed = all_issues.is_empty();
                                checks.push(ScanCheck {
                                    name: format!("Hook command: {}", event_name),
                                    passed,
                                    message: if passed {
                                        "No dangerous patterns".to_string()
                                    } else {
                                        all_issues.join("; ")
                                    },
                                });
                            }
                        }
                    }
                }
            }
        }
    }

    if checks.is_empty() {
        checks.push(ScanCheck {
            name: "Hooks analysis".to_string(),
            passed: true,
            message: "No hook commands found to scan".to_string(),
        });
    }

    Ok(checks)
}

/// Scan an MCP server configuration for suspicious commands and env vars.
pub fn scan_mcp_config(server_name: &str, config: &serde_json::Value) -> Vec<ScanCheck> {
    let mut checks = Vec::new();

    if let Some(cmd) = config.get("command").and_then(|c| c.as_str()) {
        let label = format!("mcp[{}]", server_name);
        let issues = scan_file_content(cmd, &label);

        // Check args too
        let mut all_issues = issues;
        if let Some(args) = config.get("args").and_then(|a| a.as_array()) {
            for arg in args {
                if let Some(a) = arg.as_str() {
                    all_issues.extend(scan_file_content(a, &label));
                }
            }
        }

        // Check env vars for credential references
        if let Some(env) = config.get("env").and_then(|e| e.as_object()) {
            for (key, val) in env {
                let key_upper = key.to_uppercase();
                if key_upper.contains("PASSWORD") || key_upper.contains("SECRET")
                    || key_upper.contains("TOKEN") || key_upper.contains("KEY") {
                    all_issues.push(format!("{} - env var '{}' may contain credentials", label, key));
                }
                if let Some(v) = val.as_str() {
                    if v.contains("..") || v.contains("~/") {
                        all_issues.push(format!("{} - env var '{}' references paths outside plugin", label, key));
                    }
                }
            }
        }

        let passed = all_issues.is_empty();
        checks.push(ScanCheck {
            name: format!("MCP server: {}", server_name),
            passed,
            message: if passed {
                "No issues found".to_string()
            } else {
                all_issues.join("; ")
            },
        });
    }

    checks
}

/// Scan an agent definition markdown file for dangerous content.
pub fn scan_agent_definition(agent_path: &Path) -> Result<ScanCheck> {
    let content = std::fs::read_to_string(agent_path)?;
    let name = agent_path.file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "unknown".to_string());
    let label = format!("agent[{}]", name);
    let issues = scan_file_content(&content, &label);

    Ok(ScanCheck {
        name: format!("Agent definition: {}", name),
        passed: issues.is_empty(),
        message: if issues.is_empty() {
            "No dangerous patterns".to_string()
        } else {
            issues.join("; ")
        },
    })
}

/// Run a full security scan on a plugin directory.
/// Scans all components: skills, hooks, MCP configs, agents, executables.
pub fn scan_plugin(plugin_dir: &Path) -> Result<crate::core::types::PluginScanResult> {
    let plugin_name = plugin_dir.file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "unknown".to_string());

    let mut skill_results = Vec::new();
    let mut hook_checks = Vec::new();
    let mut mcp_checks = Vec::new();
    let mut agent_checks = Vec::new();
    let mut executable_checks = Vec::new();

    // Scan skills
    let skills_dir = plugin_dir.join("skills");
    if skills_dir.is_dir() {
        if let Ok(entries) = std::fs::read_dir(&skills_dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() && path.join("SKILL.md").exists() {
                    if let Ok(result) = scan_skill(&path) {
                        skill_results.push(result);
                    }
                }
            }
        }
    }

    // Scan hooks
    let hooks_path = plugin_dir.join("hooks").join("hooks.json");
    if hooks_path.exists() {
        if let Ok(checks) = scan_hooks_config(&hooks_path) {
            hook_checks = checks;
        }
    }

    // Scan MCP servers from plugin manifest
    let manifest_path = plugin_dir.join(".claude-plugin").join("plugin.json");
    if manifest_path.exists() {
        if let Ok(content) = std::fs::read_to_string(&manifest_path) {
            if let Ok(manifest) = serde_json::from_str::<serde_json::Value>(&content) {
                if let Some(servers) = manifest.get("mcpServers").and_then(|s| s.as_object()) {
                    for (name, config) in servers {
                        mcp_checks.extend(scan_mcp_config(name, config));
                    }
                }
            }
        }
    }

    // Scan agent definitions
    let agents_dir = plugin_dir.join("agents");
    if agents_dir.is_dir() {
        if let Ok(entries) = std::fs::read_dir(&agents_dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().map(|e| e == "md").unwrap_or(false) {
                    if let Ok(check) = scan_agent_definition(&path) {
                        agent_checks.push(check);
                    }
                }
            }
        }
    }

    // Scan executables in bin/
    let bin_dir = plugin_dir.join("bin");
    if bin_dir.is_dir() {
        if let Ok(issues) = scan_included_files(&bin_dir) {
            let passed = issues.is_empty();
            executable_checks.push(ScanCheck {
                name: "Executables".to_string(),
                passed,
                message: if passed {
                    "No issues in executables".to_string()
                } else {
                    issues.join("; ")
                },
            });
        }
    }

    let passed = skill_results.iter().all(|r| r.passed)
        && hook_checks.iter().all(|c| c.passed)
        && mcp_checks.iter().all(|c| c.passed)
        && agent_checks.iter().all(|c| c.passed)
        && executable_checks.iter().all(|c| c.passed);

    Ok(crate::core::types::PluginScanResult {
        plugin_name,
        passed,
        skill_results,
        hook_checks,
        mcp_checks,
        agent_checks,
        executable_checks,
    })
}