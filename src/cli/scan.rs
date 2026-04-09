// Copyright 2026 Metastacks LLC
// SPDX-License-Identifier: Apache-2.0

use anyhow::Result;
use std::collections::HashSet;
use std::path::PathBuf;
use std::time::Duration;

use indicatif::{MultiProgress, ProgressBar, ProgressStyle};

use crate::cli::output;
use crate::core::agents::get_all_agents;
use crate::core::frontmatter::parse_frontmatter;
use crate::core::installer::sanitize_name;
use crate::core::security::scan_skill;
use crate::core::types::ScanResult;

// ---------------------------------------------------------------------------
// Candidate collection
// ---------------------------------------------------------------------------

/// Collect all skills from all known agent locations (global + project-local).
/// Deduplicates by canonical path. Returns (label, path) pairs.
fn collect_all_skills() -> Vec<(String, PathBuf)> {
    let mut all: Vec<(String, PathBuf)> = Vec::new();
    let mut seen_canonical: HashSet<PathBuf> = HashSet::new();

    // Project-local .agents/skills/*
    if let Ok(cwd) = std::env::current_dir() {
        let local_skills = cwd.join(".agents").join("skills");
        if let Ok(entries) = std::fs::read_dir(&local_skills) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.join("SKILL.md").exists() {
                    let canon = std::fs::canonicalize(&path).unwrap_or(path.clone());
                    if seen_canonical.insert(canon) {
                        all.push(("project".to_string(), path));
                    }
                }
            }
        }
    }

    // Global skills dirs for every known agent
    for agent in get_all_agents() {
        let Some(global_skills) = agent.global_skills_path() else { continue };
        let Ok(entries) = std::fs::read_dir(&global_skills) else { continue };
        for entry in entries.flatten() {
            let path = entry.path();
            // Follow symlinks when checking for SKILL.md
            let has_skill_md = if path.is_symlink() {
                std::fs::read_link(&path).ok()
                    .map(|t| if t.is_absolute() { t } else {
                        path.parent().map(|p| p.join(t)).unwrap_or(path.clone())
                    })
                    .map(|resolved| resolved.join("SKILL.md").exists())
                    .unwrap_or(false)
            } else {
                path.join("SKILL.md").exists()
            };

            if has_skill_md {
                let canon = std::fs::canonicalize(&path).unwrap_or(path.clone());
                if seen_canonical.insert(canon) {
                    all.push((agent.display_name.clone(), path));
                }
            }
        }
    }

    all.sort_by(|a, b| {
        // Sort by skill name (last path component), then by label
        let name_a = a.1.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let name_b = b.1.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        name_a.cmp(&name_b).then(a.0.cmp(&b.0))
    });

    all
}

/// Collect all instances of a specific skill by name across all known locations.
fn collect_candidates(safe_name: &str) -> Vec<(String, PathBuf)> {
    let mut candidates: Vec<(String, PathBuf)> = Vec::new();
    let mut seen_canonical: HashSet<PathBuf> = HashSet::new();

    // Project-local canonical store
    if let Ok(cwd) = std::env::current_dir() {
        let local = cwd.join(".agents").join("skills").join(safe_name);
        if local.join("SKILL.md").exists() {
            let canon = std::fs::canonicalize(&local).unwrap_or(local.clone());
            if seen_canonical.insert(canon) {
                candidates.push(("project (.agents/skills)".to_string(), local));
            }
        }
    }

    // Global paths from every discovered agent
    for agent in get_all_agents() {
        let Some(global_skills) = agent.global_skills_path() else { continue };
        let skill_path = global_skills.join(safe_name);
        if skill_path.join("SKILL.md").exists() {
            let canon = std::fs::canonicalize(&skill_path).unwrap_or(skill_path.clone());
            if seen_canonical.insert(canon) {
                candidates.push((agent.display_name.clone(), skill_path));
            }
        }
    }

    candidates
}

// ---------------------------------------------------------------------------
// Progress bar styles and message helpers
// ---------------------------------------------------------------------------

fn pending_style() -> ProgressStyle {
    ProgressStyle::with_template("  {msg}").unwrap()
}

fn spinner_style() -> ProgressStyle {
    ProgressStyle::with_template("  {spinner:.cyan} {msg}")
        .unwrap()
        .tick_strings(&["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏", "⠋"])
}

fn finding_style() -> ProgressStyle {
    ProgressStyle::with_template("{msg}").unwrap()
}

fn pending_msg(short: &str, label: &str) -> String {
    format!(
        "{}-{} {}  {}{}{}",
        output::DIM, output::RESET, short, output::DIM, label, output::RESET
    )
}

fn running_msg(short: &str, label: &str) -> String {
    format!("{}  {}{}{}", short, output::DIM, label, output::RESET)
}

fn pass_msg(short: &str, label: &str) -> String {
    format!(
        "{}✓{} {}  {}{}{}",
        output::GREEN, output::RESET, short, output::DIM, label, output::RESET
    )
}

fn fail_msg(short: &str, label: &str) -> String {
    format!(
        "{}✗{} {}  {}{}{}",
        output::RED, output::RESET, short, output::DIM, label, output::RESET
    )
}

// ---------------------------------------------------------------------------
// Parallel multi-progress scan engine
// ---------------------------------------------------------------------------

/// Scan all candidates in parallel, displaying a live spinner list.
/// Each skill is scanned on its own thread; findings are applied after all
/// threads complete so `insert_after` ordering stays deterministic.
fn run_multi_scan(candidates: &[(String, PathBuf)], title: &str) -> Result<()> {
    println!("{}", title);
    println!();

    let mp = MultiProgress::new();

    // Pre-create all bars in pending state so the full list is visible immediately.
    let bars: Vec<ProgressBar> = candidates
        .iter()
        .map(|(label, path)| {
            let short = output::shorten_path(path);
            let pb = mp.add(ProgressBar::new_spinner());
            pb.set_style(pending_style());
            pb.set_message(pending_msg(&short, label));
            pb
        })
        .collect();

    // Spawn one thread per candidate. Each thread owns a clone of its bar
    // (ProgressBar is Arc-backed and Send+Sync) and updates it independently.
    let handles: Vec<std::thread::JoinHandle<Result<ScanResult>>> = candidates
        .iter()
        .enumerate()
        .map(|(i, (label, path))| {
            let bar = bars[i].clone();
            let label = label.clone();
            let path = path.clone();
            std::thread::spawn(move || {
                let short = output::shorten_path(&path);
                bar.set_style(spinner_style());
                bar.set_message(running_msg(&short, &label));
                bar.enable_steady_tick(Duration::from_millis(80));
                let result = scan_skill(&path);
                // Stop the spinner glyph; the main thread will call finish_with_message.
                bar.set_style(pending_style());
                result
            })
        })
        .collect();

    // Collect results in original order (join preserves ordering).
    let results: Vec<Result<ScanResult>> = handles
        .into_iter()
        .map(|h| h.join().unwrap_or_else(|_| Err(anyhow::anyhow!("scan thread panicked"))))
        .collect();

    // Apply results sequentially so insert_after ordering is deterministic.
    let mut fail_count = 0usize;

    for (i, result) in results.into_iter().enumerate() {
        let (label, path) = &candidates[i];
        let short = output::shorten_path(path);

        match result {
            Err(e) => {
                fail_count += 1;
                bars[i].finish_with_message(fail_msg(&short, label));
                let fb = mp.insert_after(&bars[i], ProgressBar::new(0));
                fb.set_style(finding_style());
                fb.finish_with_message(format!(
                    "      {}[ERROR]{} {}",
                    output::RED, output::RESET, e
                ));
            }
            Ok(r) => {
                if r.passed {
                    bars[i].finish_with_message(pass_msg(&short, label));
                } else {
                    fail_count += 1;
                    bars[i].finish_with_message(fail_msg(&short, label));
                }

                if !r.errors.is_empty() {
                    let mut prev = bars[i].clone();
                    for error in &r.errors {
                        let fb = mp.insert_after(&prev, ProgressBar::new(0));
                        fb.set_style(finding_style());
                        fb.finish_with_message(format!(
                            "      {}[FAIL]{} {}",
                            output::RED, output::RESET, error
                        ));
                        prev = fb;
                    }
                }
            }
        }
    }

    drop(mp);

    println!();
    if fail_count == 0 {
        println!(
            "  Overall: {}PASS{} ({} skill{})",
            output::GREEN, output::RESET,
            candidates.len(),
            if candidates.len() == 1 { "" } else { "s" }
        );
    } else {
        println!(
            "  Overall: {}FAIL{} ({} of {} skill{} failed)",
            output::RED, output::RESET,
            fail_count, candidates.len(),
            if candidates.len() == 1 { "" } else { "s" }
        );
    }

    Ok(())
}

// ---------------------------------------------------------------------------
// No-arg auto-detection helper
// ---------------------------------------------------------------------------

/// Walk up from CWD looking for the nearest directory containing a SKILL.md.
fn find_skill_in_ancestors() -> Option<PathBuf> {
    let mut dir = std::env::current_dir().ok()?;
    loop {
        if dir.join("SKILL.md").exists() {
            return Some(dir);
        }
        if !dir.pop() {
            break;
        }
    }
    None
}

/// Parse the skill name from a SKILL.md in the given directory.
fn read_skill_name(skill_dir: &PathBuf) -> Result<String> {
    let content = std::fs::read_to_string(skill_dir.join("SKILL.md"))?;
    let (meta, _) = parse_frontmatter(&content)?;
    Ok(meta.name)
}

// ---------------------------------------------------------------------------
// Public entry points
// ---------------------------------------------------------------------------

/// `sklz scan` - scan ALL installed skills across every known location in parallel.
/// If CWD is inside a skill directory, narrows the scan to all instances of that skill.
pub fn run_scan(path: Option<&str>) -> Result<()> {
    match path {
        Some(p) => {
            // Explicit path: single-skill plain-text output.
            let skill_dir = {
                let p = PathBuf::from(p);
                if p.file_name().map(|n| n == "SKILL.md").unwrap_or(false) && p.is_file() {
                    p.parent().map(|d| d.to_path_buf()).unwrap_or(p)
                } else {
                    p
                }
            };
            if !skill_dir.join("SKILL.md").exists() {
                eprintln!(
                    "{}Tip:{} Use `sklz scan` to scan all known locations, or `sklz scan --name <skill>`.",
                    output::DIM, output::RESET
                );
                anyhow::bail!("No SKILL.md found at {}", skill_dir.display());
            }
            run_single_scan(&skill_dir)
        }
        None => {
            // No args: if inside a skill dir, narrow to that skill's instances.
            // Otherwise scan every installed skill across all known locations.
            if let Some(skill_dir) = find_skill_in_ancestors() {
                let name = read_skill_name(&skill_dir)?;
                let candidates = collect_candidates(&sanitize_name(&name));
                if candidates.is_empty() {
                    println!("No installed instances of '{}' found.", name);
                    return Ok(());
                }
                let title = format!(
                    "Scanning {} instance{} of '{}'",
                    candidates.len(),
                    if candidates.len() == 1 { "" } else { "s" },
                    name
                );
                run_multi_scan(&candidates, &title)
            } else {
                let all = collect_all_skills();
                if all.is_empty() {
                    println!("No installed skills found across any known location.");
                    println!("Use `sklz add <source>` to install a skill.");
                    return Ok(());
                }
                let title = format!(
                    "Scanning {} skill{} across all known locations",
                    all.len(),
                    if all.len() == 1 { "" } else { "s" }
                );
                run_multi_scan(&all, &title)
            }
        }
    }
}

/// `sklz scan --name <name>` - scan all instances of a named skill.
pub fn run_scan_by_name(name: &str) -> Result<()> {
    let candidates = collect_candidates(&sanitize_name(name));
    if candidates.is_empty() {
        println!("No installed instances of '{}' found.", name);
        println!("Searched global agent skill directories and the local project store.");
        return Ok(());
    }
    let title = format!(
        "Scanning {} instance{} of '{}'",
        candidates.len(),
        if candidates.len() == 1 { "" } else { "s" },
        name
    );
    run_multi_scan(&candidates, &title)
}

/// Scan a single explicit skill directory with plain (non-spinner) output.
fn run_single_scan(skill_dir: &PathBuf) -> Result<()> {
    let result = scan_skill(skill_dir)?;

    println!("Scanning skill: {}", result.skill_name);

    for check in &result.checks {
        if check.passed {
            println!("  {}[PASS]{} {}", output::GREEN, output::RESET, check.message);
        } else {
            println!("  {}[FAIL]{} {}", output::RED, output::RESET, check.message);
        }
    }
    for error in &result.errors {
        println!("  {}[FAIL]{} {}", output::RED, output::RESET, error);
    }

    println!();
    if result.passed {
        println!("  Result: {}PASS{}", output::GREEN, output::RESET);
    } else {
        let e = result.errors.len();
        println!(
            "  Result: {}FAIL{} ({} error{})",
            output::RED, output::RESET, e, if e == 1 { "" } else { "s" }
        );
    }

    Ok(())
}