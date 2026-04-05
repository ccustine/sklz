# sklz Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build `sklz`, a Rust CLI+TUI tool that faithfully reimplements the vercel-labs/skills npm package for managing Agent Skills across 45+ AI agent products.

**Architecture:** Single-crate monolith following the slmrs pattern. No args + TTY launches Ratatui TUI; subcommands dispatch to CLI handlers. Core module provides shared types, parsing, installation, and lock file management used by both CLI and TUI.

**Tech Stack:** Rust 2024 edition, clap 4 (CLI), ratatui 0.30 (TUI), tokio (async), reqwest (HTTP), serde/serde_json (serialization), git2 or shell git (clone), sha2 (hashing), dirs (paths), atty (TTY detection)

---

## File Structure

```
sklz/
  Cargo.toml                    # Single crate, all deps
  build.rs                      # Git info + build timestamp for version string
  src/
    main.rs                     # Entry: no args+tty -> TUI, subcommands -> CLI dispatch
    lib.rs                      # Module declarations, build_version()
    cli/
      mod.rs                    # SklzCli struct (clap), Command enum, all subcommands
      add.rs                    # add command handler
      remove.rs                 # remove command handler
      list.rs                   # list command handler
      find.rs                   # find/search command handler
      check.rs                  # check for updates handler
      update.rs                 # update command handler
      init.rs                   # init command handler
      install.rs                # restore from lock file handler
      scan.rs                   # standalone scan command handler
      output.rs                 # Shared CLI output formatting (colors, clack-style boxes)
    core/
      mod.rs                    # Re-exports
      types.rs                  # SourceInfo, SkillInfo, SkillMeta, ScanResult, etc.
      agents.rs                 # 45 agent defs + user-configurable + detection
      config.rs                 # ~/.config/sklz/config.toml loading
      skills.rs                 # Skill discovery (find SKILL.md, parse, filter)
      frontmatter.rs            # YAML frontmatter parser (secure, no eval)
      source_parser.rs          # URL/path/shorthand parsing into SourceInfo
      git.rs                    # Git clone with timeout
      installer.rs              # Symlink/copy, path safety, sanitize_name, list_installed
      lock.rs                   # Global + local lock file read/write (v3 format)
      security.rs               # 3-layer security scanning
      providers/
        mod.rs                  # ProviderRegistry, HostProvider trait
        github.rs               # GitHub Trees API, token sourcing
        gitlab.rs               # GitLab provider
        wellknown.rs            # RFC 8615 well-known provider
      plugin_manifest.rs        # .claude-plugin/marketplace.json parsing
    tui/
      mod.rs                    # pub async fn run() entry point
      app.rs                    # App struct, event loop, render dispatch
      sidebar.rs                # Collapsible navigation tree
      theme.rs                  # GitHub Dark color palette
      help.rs                   # Help overlay (? key)
      command_palette.rs        # Command palette (/ key)
      status_bar.rs             # Footer status line
      views/
        mod.rs                  # ActiveView enum
        installed.rs            # Browse installed skills + detail pane
        add.rs                  # Search + install
        updates.rs              # Check/apply updates
        security.rs             # Scan results view
        agents.rs               # Agent browser
      widgets/
        mod.rs
        skill_detail.rs         # Reusable skill detail renderer
  tests/
    integration/
      mod.rs
      test_frontmatter.rs
      test_source_parser.rs
      test_lock.rs
      test_agents.rs
      test_installer.rs
      test_security.rs
      test_skills.rs
```

---

## Phase 1: Project Scaffold & Core Types

### Task 1: Project scaffold and build infrastructure

**Files:**
- Create: `Cargo.toml`
- Create: `build.rs`
- Create: `src/main.rs`
- Create: `src/lib.rs`

- [ ] **Step 1: Create Cargo.toml**

```toml
[package]
name = "sklz"
version = "0.1.0"
edition = "2024"

[dependencies]
# Core
serde = { version = "1", features = ["derive"] }
serde_json = "1"
anyhow = "1"
tokio = { version = "1", features = ["full"] }
chrono = { version = "0.4", features = ["serde"] }
dirs = "6"
sha2 = "0.10"
regex = "1"

# CLI
clap = { version = "4", features = ["derive"] }
atty = "0.2"

# TUI
ratatui = "0.30"

# HTTP
reqwest = { version = "0.12", features = ["json"] }

# YAML
serde_yaml = "0.9"

# Git
git2 = "0.20"

# Config
toml = "0.8"
```

- [ ] **Step 2: Create build.rs**

```rust
use std::process::Command;

fn main() {
    // Git info
    let git_info = Command::new("git")
        .args(["describe", "--always", "--dirty"])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_else(|_| "unknown".to_string());

    let build_time = chrono::Utc::now().format("%Y-%m-%d").to_string();

    println!("cargo:rustc-env=SKLZ_GIT_INFO={git_info}");
    println!("cargo:rustc-env=SKLZ_BUILD_TIME={build_time}");
    println!("cargo:rerun-if-changed=.git/HEAD");
}
```

Note: build.rs uses chrono at build time. Add `chrono` to `[build-dependencies]` in Cargo.toml:

```toml
[build-dependencies]
chrono = "0.4"
```

- [ ] **Step 3: Create src/lib.rs**

```rust
pub mod core;
pub mod cli;
pub mod tui;

/// Full version string including git hash and build timestamp.
pub fn build_version() -> String {
    format!(
        "{} ({} {})",
        env!("CARGO_PKG_VERSION"),
        env!("SKLZ_GIT_INFO"),
        env!("SKLZ_BUILD_TIME"),
    )
}
```

- [ ] **Step 4: Create src/main.rs**

```rust
use clap::Parser;
use std::process;

use sklz::cli::SklzCli;

fn main() {
    let cli = SklzCli::parse();

    // No subcommand: launch TUI if interactive, print help otherwise
    if cli.command.is_none() {
        if atty::is(atty::Stream::Stdout) {
            let rt = tokio::runtime::Runtime::new().expect("failed to create tokio runtime");
            if let Err(e) = rt.block_on(sklz::tui::run()) {
                eprintln!("TUI error: {:#}", e);
                process::exit(1);
            }
        } else {
            use clap::CommandFactory;
            SklzCli::command().print_help().unwrap();
        }
        return;
    }

    let rt = tokio::runtime::Runtime::new().expect("failed to create tokio runtime");
    if let Err(e) = rt.block_on(sklz::cli::dispatch(cli)) {
        eprintln!("Error: {:#}", e);
        process::exit(1);
    }
}
```

- [ ] **Step 5: Create minimal module stubs so it compiles**

Create `src/core/mod.rs`:
```rust
pub mod types;
pub mod agents;
pub mod config;
pub mod skills;
pub mod frontmatter;
pub mod source_parser;
pub mod git;
pub mod installer;
pub mod lock;
pub mod security;
pub mod providers;
pub mod plugin_manifest;
```

Create `src/core/types.rs`:
```rust
use serde::{Deserialize, Serialize};

/// Parsed source information from a CLI argument like "owner/repo@skill#branch".
#[derive(Debug, Clone)]
pub struct SourceInfo {
    pub source_type: SourceType,
    pub url: String,
    pub owner: Option<String>,
    pub repo: Option<String>,
    pub git_ref: Option<String>,
    pub subpath: Option<String>,
    pub skill_filter: Option<String>,
    pub original: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SourceType {
    GitHub,
    GitLab,
    Git,
    Local,
    WellKnown,
}

impl std::fmt::Display for SourceType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SourceType::GitHub => write!(f, "github"),
            SourceType::GitLab => write!(f, "gitlab"),
            SourceType::Git => write!(f, "git"),
            SourceType::Local => write!(f, "local"),
            SourceType::WellKnown => write!(f, "well-known"),
        }
    }
}

/// Parsed SKILL.md metadata.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkillMeta {
    pub name: String,
    pub description: String,
    pub license: Option<String>,
    pub compatibility: Option<String>,
    pub metadata: Option<std::collections::HashMap<String, String>>,
    pub allowed_tools: Option<String>,
}

/// A discovered skill on disk.
#[derive(Debug, Clone)]
pub struct SkillInfo {
    pub meta: SkillMeta,
    pub path: std::path::PathBuf,
    pub skill_md_path: std::path::PathBuf,
}

/// Result of a security scan.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanResult {
    pub skill_name: String,
    pub passed: bool,
    pub warnings: Vec<String>,
    pub errors: Vec<String>,
    pub checks: Vec<ScanCheck>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanCheck {
    pub name: String,
    pub passed: bool,
    pub message: String,
}
```

Create stubs for all other core modules (`src/core/agents.rs`, `src/core/config.rs`, `src/core/skills.rs`, `src/core/frontmatter.rs`, `src/core/source_parser.rs`, `src/core/git.rs`, `src/core/installer.rs`, `src/core/lock.rs`, `src/core/security.rs`, `src/core/plugin_manifest.rs`, `src/core/providers/mod.rs`, `src/core/providers/github.rs`, `src/core/providers/gitlab.rs`, `src/core/providers/wellknown.rs`) - each as an empty file with a single line comment:

```rust
// TODO: implement
```

Create `src/cli/mod.rs`:
```rust
pub mod output;

use clap::{Parser, Subcommand};
use std::sync::LazyLock;
use anyhow::Result;

static VERSION: LazyLock<String> = LazyLock::new(crate::build_version);

#[derive(Debug, Parser)]
#[command(
    name = "sklz",
    about = "Agent Skills Manager - The open agent skills ecosystem",
    version = VERSION.as_str(),
)]
pub struct SklzCli {
    #[command(subcommand)]
    pub command: Option<Command>,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Install skills from a source
    #[command(visible_aliases = &["a", "i"])]
    Add {
        /// Source (owner/repo, URL, or local path)
        source: String,

        /// Install to user/global directory
        #[arg(short, long)]
        global: bool,

        /// Target specific agents
        #[arg(short, long)]
        agent: Vec<String>,

        /// Install specific skills by name
        #[arg(short, long)]
        skill: Vec<String>,

        /// List available skills without installing
        #[arg(short, long)]
        list: bool,

        /// Skip confirmation prompts
        #[arg(short, long)]
        yes: bool,

        /// Copy files instead of symlinking
        #[arg(long)]
        copy: bool,

        /// Install all skills to all agents
        #[arg(long)]
        all: bool,

        /// Search all subdirectories
        #[arg(long)]
        full_depth: bool,

        /// Skip security scanning
        #[arg(long)]
        no_scan: bool,
    },

    /// Remove installed skills
    #[command(visible_aliases = &["rm", "r"])]
    Remove {
        /// Install scope
        #[arg(short, long)]
        global: bool,

        /// Target specific agents
        #[arg(short, long)]
        agent: Vec<String>,

        /// Skills to remove (use '*' for all)
        #[arg(short, long)]
        skill: Vec<String>,

        /// Skip confirmation
        #[arg(short, long)]
        yes: bool,

        /// Remove all skills from all agents
        #[arg(long)]
        all: bool,
    },

    /// List installed skills
    #[command(visible_alias = "ls")]
    List {
        /// List global skills
        #[arg(short, long)]
        global: bool,

        /// Target specific agents
        #[arg(short, long)]
        agent: Vec<String>,

        /// Machine-readable JSON output
        #[arg(long)]
        json: bool,
    },

    /// Search for skills
    #[command(visible_aliases = &["search", "f", "s"])]
    Find {
        /// Search query (interactive mode if omitted)
        query: Option<String>,
    },

    /// Check for available updates
    Check,

    /// Update all outdated skills
    #[command(visible_alias = "upgrade")]
    Update,

    /// Create a new SKILL.md template
    Init {
        /// Skill name (uses directory name if omitted)
        name: Option<String>,
    },

    /// Restore skills from skills-lock.json
    Install {
        /// Source (if provided, acts as alias for 'add')
        source: Option<String>,

        /// Install to user/global directory
        #[arg(short, long)]
        global: bool,

        /// Target specific agents
        #[arg(short, long)]
        agent: Vec<String>,

        /// Skip confirmation
        #[arg(short, long)]
        yes: bool,
    },

    /// Security scan a skill
    Scan {
        /// Path to skill directory (defaults to current directory)
        path: Option<String>,
    },
}

pub async fn dispatch(cli: SklzCli) -> Result<()> {
    match cli.command.unwrap() {
        Command::Install { source: Some(src), global, agent, yes, .. } => {
            // Delegate to add
            todo!("delegate to add")
        }
        Command::Install { source: None, .. } => {
            todo!("restore from lock file")
        }
        cmd => {
            todo!("dispatch {:?}", cmd)
        }
    }
}
```

Create `src/cli/output.rs`:
```rust
// Shared CLI output formatting utilities (colors, clack-style boxes).
// TODO: implement
```

Create `src/tui/mod.rs`:
```rust
pub async fn run() -> anyhow::Result<()> {
    todo!("TUI not yet implemented")
}
```

- [ ] **Step 6: Verify it compiles**

Run: `cargo check`
Expected: Compiles with warnings about unused imports and todo!() macros.

- [ ] **Step 7: Commit**

```bash
git add -A
git commit -m "Scaffold sklz project with module structure and clap CLI"
```

---

### Task 2: YAML frontmatter parser

**Files:**
- Create: `src/core/frontmatter.rs`
- Create: `tests/integration/test_frontmatter.rs`

- [ ] **Step 1: Write failing tests**

Create `tests/integration/test_frontmatter.rs`:
```rust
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
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test --test integration -- test_frontmatter`

Note: You'll need a `tests/integration/mod.rs` with `mod test_frontmatter;` or use `tests/integration.rs` as the test harness. Simplest approach: create `tests/test_frontmatter.rs` directly (each file in `tests/` is its own crate).

Move the file to `tests/test_frontmatter.rs` instead.

Expected: FAIL - `parse_frontmatter` not implemented.

- [ ] **Step 3: Implement frontmatter parser**

Replace `src/core/frontmatter.rs`:
```rust
use anyhow::{bail, Result};
use crate::core::types::SkillMeta;
use std::collections::HashMap;

/// Parse YAML frontmatter from a SKILL.md file.
/// Returns (SkillMeta, body) where body is the markdown content after the closing ---.
/// Uses serde_yaml for YAML parsing. Deliberately avoids gray-matter style JS eval.
pub fn parse_frontmatter(content: &str) -> Result<(SkillMeta, String)> {
    let content = content.trim_start_matches('\u{feff}'); // strip BOM

    if !content.starts_with("---") {
        bail!("No YAML frontmatter found (must start with ---)");
    }

    let after_first = &content[3..];
    let end_idx = after_first.find("\n---")
        .ok_or_else(|| anyhow::anyhow!("No closing --- for frontmatter"))?;

    let yaml_str = &after_first[..end_idx];
    let body_start = 3 + end_idx + 4; // skip "---" + "\n---"
    let body = if body_start < content.len() {
        // Skip the newline after closing ---
        let rest = &content[body_start..];
        rest.strip_prefix('\n').unwrap_or(rest).to_string()
    } else {
        String::new()
    };

    let raw: RawFrontmatter = serde_yaml::from_str(yaml_str)
        .map_err(|e| anyhow::anyhow!("Invalid YAML frontmatter: {}", e))?;

    validate_name(&raw.name)?;
    validate_description(&raw.description)?;

    let meta = SkillMeta {
        name: raw.name,
        description: raw.description,
        license: raw.license,
        compatibility: raw.compatibility,
        metadata: raw.metadata,
        allowed_tools: raw.allowed_tools.map(|t| t.to_string()),
    };

    Ok((meta, body))
}

#[derive(serde::Deserialize)]
struct RawFrontmatter {
    name: String,
    #[serde(default)]
    description: String,
    license: Option<String>,
    compatibility: Option<String>,
    metadata: Option<HashMap<String, String>>,
    #[serde(rename = "allowed-tools")]
    allowed_tools: Option<String>,
}

fn validate_name(name: &str) -> Result<()> {
    if name.is_empty() || name.len() > 64 {
        bail!("Skill name must be 1-64 characters, got {}", name.len());
    }

    let re = regex::Regex::new(r"^[a-z0-9]([a-z0-9-]{0,62}[a-z0-9])?$").unwrap();
    if !re.is_match(name) {
        bail!(
            "Invalid skill name '{}': must be lowercase letters, numbers, and hyphens only. \
             No leading/trailing hyphens, no consecutive hyphens.",
            name
        );
    }

    if name.contains("--") {
        bail!("Invalid skill name '{}': consecutive hyphens not allowed", name);
    }

    Ok(())
}

fn validate_description(desc: &str) -> Result<()> {
    if desc.is_empty() {
        bail!("Skill description is required");
    }
    if desc.len() > 1024 {
        bail!("Skill description must be 1-1024 characters, got {}", desc.len());
    }
    Ok(())
}
```

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test --test test_frontmatter`
Expected: All 8 tests pass.

- [ ] **Step 5: Commit**

```bash
git add src/core/frontmatter.rs tests/test_frontmatter.rs
git commit -m "Add YAML frontmatter parser with validation"
```

---

### Task 3: Source parser

**Files:**
- Create: `src/core/source_parser.rs`
- Create: `tests/test_source_parser.rs`

- [ ] **Step 1: Write failing tests**

Create `tests/test_source_parser.rs`:
```rust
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
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test --test test_source_parser`
Expected: FAIL - `parse_source` not implemented.

- [ ] **Step 3: Implement source parser**

Replace `src/core/source_parser.rs`:
```rust
use anyhow::{Result, bail};
use crate::core::types::{SourceInfo, SourceType};

/// Parse a CLI source argument into a structured SourceInfo.
///
/// Supported formats:
/// - GitHub shorthand: owner/repo, owner/repo@skill, owner/repo#branch, owner/repo/sub/path
/// - Full URLs: https://github.com/..., https://gitlab.com/...
/// - Git SSH: git@github.com:owner/repo.git
/// - Local paths: ./path, /absolute/path
/// - Well-known: https://example.com (non-GitHub/GitLab HTTPS URLs)
pub fn parse_source(input: &str) -> Result<SourceInfo> {
    let input = input.trim();

    if input.is_empty() {
        bail!("Empty source");
    }

    // Git SSH: git@host:owner/repo.git
    if input.starts_with("git@") {
        return Ok(SourceInfo {
            source_type: SourceType::Git,
            url: input.to_string(),
            owner: None,
            repo: None,
            git_ref: None,
            subpath: None,
            skill_filter: None,
            original: input.to_string(),
        });
    }

    // Local paths
    if input.starts_with("./") || input.starts_with("../") || input.starts_with('/') {
        return Ok(SourceInfo {
            source_type: SourceType::Local,
            url: input.to_string(),
            owner: None,
            repo: None,
            git_ref: None,
            subpath: None,
            skill_filter: None,
            original: input.to_string(),
        });
    }

    // Full URLs
    if input.starts_with("https://") || input.starts_with("http://") {
        return parse_url(input);
    }

    // GitHub shorthand: owner/repo[/subpath][#branch][@skill]
    parse_github_shorthand(input)
}

fn parse_url(input: &str) -> Result<SourceInfo> {
    let url = url_without_trailing_slash(input);

    if url.contains("github.com") {
        return parse_github_url(&url);
    }

    if url.contains("gitlab.com") {
        return parse_gitlab_url(&url);
    }

    // Non-GitHub/GitLab HTTPS URL - treat as well-known
    Ok(SourceInfo {
        source_type: SourceType::WellKnown,
        url: url.clone(),
        owner: None,
        repo: None,
        git_ref: None,
        subpath: None,
        skill_filter: None,
        original: input.to_string(),
    })
}

fn parse_github_url(url: &str) -> Result<SourceInfo> {
    // Remove .git suffix if present
    let url_clean = url.strip_suffix(".git").unwrap_or(url);

    // Parse: https://github.com/owner/repo[/tree/branch/path]
    let path = url_clean
        .strip_prefix("https://github.com/")
        .or_else(|| url_clean.strip_prefix("http://github.com/"))
        .unwrap_or("");

    let parts: Vec<&str> = path.splitn(4, '/').collect();
    if parts.len() < 2 {
        bail!("Invalid GitHub URL: {}", url);
    }

    let owner = parts[0].to_string();
    let repo = parts[1].to_string();

    let (git_ref, subpath) = if parts.len() >= 4 && (parts[2] == "tree" || parts[2] == "blob") {
        // https://github.com/owner/repo/tree/branch/path/to/skill
        let rest = parts[3];
        // The branch name is everything up to the first known path separator
        // Simple heuristic: take first segment as branch
        if let Some(slash_idx) = rest.find('/') {
            (
                Some(rest[..slash_idx].to_string()),
                Some(rest[slash_idx + 1..].to_string()),
            )
        } else {
            (Some(rest.to_string()), None)
        }
    } else {
        (None, None)
    };

    Ok(SourceInfo {
        source_type: SourceType::GitHub,
        url: format!("https://github.com/{}/{}.git", owner, repo),
        owner: Some(owner),
        repo: Some(repo),
        git_ref,
        subpath,
        skill_filter: None,
        original: url.to_string(),
    })
}

fn parse_gitlab_url(url: &str) -> Result<SourceInfo> {
    let url_clean = url.strip_suffix(".git").unwrap_or(url);
    let path = url_clean
        .strip_prefix("https://gitlab.com/")
        .or_else(|| url_clean.strip_prefix("http://gitlab.com/"))
        .unwrap_or("");

    let parts: Vec<&str> = path.splitn(3, '/').collect();
    if parts.len() < 2 {
        bail!("Invalid GitLab URL: {}", url);
    }

    Ok(SourceInfo {
        source_type: SourceType::GitLab,
        url: format!("https://gitlab.com/{}/{}.git", parts[0], parts[1]),
        owner: Some(parts[0].to_string()),
        repo: Some(parts[1].to_string()),
        git_ref: None,
        subpath: None,
        skill_filter: None,
        original: url.to_string(),
    })
}

fn parse_github_shorthand(input: &str) -> Result<SourceInfo> {
    // Split off #branch first
    let (main_part, fragment) = if let Some(hash_idx) = input.find('#') {
        (&input[..hash_idx], Some(&input[hash_idx + 1..]))
    } else {
        (input, None)
    };

    // Parse fragment for branch and optional @skill
    let (git_ref, fragment_skill) = match fragment {
        Some(frag) => {
            if let Some(at_idx) = frag.find('@') {
                (Some(frag[..at_idx].to_string()), Some(frag[at_idx + 1..].to_string()))
            } else {
                (Some(frag.to_string()), None)
            }
        }
        None => (None, None),
    };

    // Split off @skill from main part (only if no fragment skill)
    let (path_part, skill_filter) = if fragment_skill.is_some() {
        (main_part, fragment_skill)
    } else if let Some(at_idx) = main_part.rfind('@') {
        // Make sure @ is after owner/repo (at least one /)
        if main_part[..at_idx].contains('/') {
            (
                &main_part[..at_idx],
                Some(main_part[at_idx + 1..].to_string()),
            )
        } else {
            (main_part, None)
        }
    } else {
        (main_part, None)
    };

    // Split path: owner/repo[/subpath]
    let segments: Vec<&str> = path_part.split('/').collect();
    if segments.len() < 2 {
        bail!("Invalid source: '{}'. Expected owner/repo format.", input);
    }

    let owner = segments[0].to_string();
    let repo = segments[1].to_string();
    let subpath = if segments.len() > 2 {
        Some(segments[2..].join("/"))
    } else {
        None
    };

    Ok(SourceInfo {
        source_type: SourceType::GitHub,
        url: format!("https://github.com/{}/{}.git", owner, repo),
        owner: Some(owner),
        repo: Some(repo),
        git_ref,
        subpath,
        skill_filter,
        original: input.to_string(),
    })
}

fn url_without_trailing_slash(url: &str) -> String {
    url.trim_end_matches('/').to_string()
}
```

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test --test test_source_parser`
Expected: All 12 tests pass.

- [ ] **Step 5: Commit**

```bash
git add src/core/source_parser.rs tests/test_source_parser.rs
git commit -m "Add source parser for GitHub, GitLab, SSH, local, and well-known URLs"
```

---

### Task 4: Agent configuration system

**Files:**
- Create: `src/core/agents.rs`
- Create: `src/core/config.rs`
- Create: `tests/test_agents.rs`

- [ ] **Step 1: Write failing tests**

Create `tests/test_agents.rs`:
```rust
use sklz::core::agents::{get_builtin_agents, AgentConfig, DetectionMethod};

#[test]
fn test_claude_code_agent_exists() {
    let agents = get_builtin_agents();
    let claude = agents.iter().find(|a| a.name == "claude-code").unwrap();
    assert_eq!(claude.display_name, "Claude Code");
    assert_eq!(claude.skills_dir, ".claude/skills");
}

#[test]
fn test_universal_agent() {
    let agents = get_builtin_agents();
    // Agents that use .agents/skills should be marked universal
    let universal: Vec<_> = agents.iter().filter(|a| a.universal).collect();
    assert!(!universal.is_empty());
    for a in &universal {
        assert_eq!(a.skills_dir, ".agents/skills");
    }
}

#[test]
fn test_agent_count() {
    let agents = get_builtin_agents();
    // Original has 45 agents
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
    // DetectionMethod::DirExists should check ~/.<dir>
    let agents = get_builtin_agents();
    let claude = agents.iter().find(|a| a.name == "claude-code").unwrap();
    match &claude.detect {
        DetectionMethod::EnvOrDir(env, dir) => {
            assert_eq!(*env, "CLAUDE_CONFIG_DIR");
            assert_eq!(*dir, ".claude");
        }
        _ => panic!("Expected EnvOrDir for claude-code"),
    }
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test --test test_agents`
Expected: FAIL.

- [ ] **Step 3: Implement agent configuration**

Replace `src/core/agents.rs`:
```rust
use serde::Deserialize;
use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct AgentConfig {
    pub name: &'static str,
    pub display_name: &'static str,
    pub skills_dir: &'static str,
    pub global_skills_dir: Option<GlobalSkillsDir>,
    pub detect: DetectionMethod,
    pub universal: bool,
}

#[derive(Debug, Clone)]
pub enum GlobalSkillsDir {
    /// Relative to home directory
    Home(&'static str),
    /// Check env var first, fallback to home-relative path
    EnvOrHome(&'static str, &'static str),
}

#[derive(Debug, Clone)]
pub enum DetectionMethod {
    /// Check if ~/.<dir> exists
    DirExists(&'static str),
    /// Check env var for dir, fallback to ~/.<dir>
    EnvOrDir(&'static str, &'static str),
    /// Always available (universal agents)
    Always,
}

impl AgentConfig {
    /// Get the project-level skills directory path relative to CWD.
    pub fn project_skills_dir(&self) -> PathBuf {
        PathBuf::from(self.skills_dir)
    }

    /// Get the global skills directory absolute path.
    pub fn global_skills_path(&self) -> Option<PathBuf> {
        let home = dirs::home_dir()?;
        match &self.global_skills_dir {
            Some(GlobalSkillsDir::Home(rel)) => Some(home.join(rel)),
            Some(GlobalSkillsDir::EnvOrHome(env, rel)) => {
                if let Ok(val) = std::env::var(env) {
                    Some(PathBuf::from(val).join("skills"))
                } else {
                    Some(home.join(rel))
                }
            }
            None => None,
        }
    }

    /// Check if this agent is installed on the system.
    pub fn is_installed(&self) -> bool {
        match &self.detect {
            DetectionMethod::DirExists(dir) => {
                dirs::home_dir()
                    .map(|h| h.join(dir).exists())
                    .unwrap_or(false)
            }
            DetectionMethod::EnvOrDir(env, dir) => {
                if let Ok(val) = std::env::var(env) {
                    PathBuf::from(val).exists()
                } else {
                    dirs::home_dir()
                        .map(|h| h.join(dir).exists())
                        .unwrap_or(false)
                }
            }
            DetectionMethod::Always => true,
        }
    }
}

/// Returns all 45 built-in agent configurations.
pub fn get_builtin_agents() -> Vec<AgentConfig> {
    vec![
        // --- Non-universal agents (agent-specific skills dirs) ---
        AgentConfig {
            name: "claude-code",
            display_name: "Claude Code",
            skills_dir: ".claude/skills",
            global_skills_dir: Some(GlobalSkillsDir::EnvOrHome("CLAUDE_CONFIG_DIR", ".claude/skills")),
            detect: DetectionMethod::EnvOrDir("CLAUDE_CONFIG_DIR", ".claude"),
            universal: false,
        },
        AgentConfig {
            name: "cursor",
            display_name: "Cursor",
            skills_dir: ".cursor/skills",
            global_skills_dir: Some(GlobalSkillsDir::Home(".cursor/skills")),
            detect: DetectionMethod::DirExists(".cursor"),
            universal: false,
        },
        AgentConfig {
            name: "windsurf",
            display_name: "Windsurf",
            skills_dir: ".windsurf/skills",
            global_skills_dir: Some(GlobalSkillsDir::Home(".windsurf/skills")),
            detect: DetectionMethod::DirExists(".windsurf"),
            universal: false,
        },
        AgentConfig {
            name: "cline",
            display_name: "Cline",
            skills_dir: ".cline/skills",
            global_skills_dir: Some(GlobalSkillsDir::Home(".cline/skills")),
            detect: DetectionMethod::DirExists(".cline"),
            universal: false,
        },
        AgentConfig {
            name: "roo-code",
            display_name: "Roo Code",
            skills_dir: ".roo/skills",
            global_skills_dir: Some(GlobalSkillsDir::Home(".roo/skills")),
            detect: DetectionMethod::DirExists(".roo"),
            universal: false,
        },
        AgentConfig {
            name: "copilot",
            display_name: "GitHub Copilot",
            skills_dir: ".github/skills",
            global_skills_dir: None,
            detect: DetectionMethod::DirExists(".github"),
            universal: false,
        },
        AgentConfig {
            name: "codex",
            display_name: "Codex",
            skills_dir: ".codex/skills",
            global_skills_dir: Some(GlobalSkillsDir::EnvOrHome("CODEX_HOME", ".codex/skills")),
            detect: DetectionMethod::EnvOrDir("CODEX_HOME", ".codex"),
            universal: false,
        },
        AgentConfig {
            name: "gemini",
            display_name: "Gemini CLI",
            skills_dir: ".gemini/skills",
            global_skills_dir: Some(GlobalSkillsDir::Home(".gemini/skills")),
            detect: DetectionMethod::DirExists(".gemini"),
            universal: false,
        },
        AgentConfig {
            name: "kiro",
            display_name: "Kiro",
            skills_dir: ".kiro/skills",
            global_skills_dir: Some(GlobalSkillsDir::Home(".kiro/skills")),
            detect: DetectionMethod::DirExists(".kiro"),
            universal: false,
        },
        AgentConfig {
            name: "junie",
            display_name: "Junie",
            skills_dir: ".junie/skills",
            global_skills_dir: Some(GlobalSkillsDir::Home(".junie/skills")),
            detect: DetectionMethod::DirExists(".junie"),
            universal: false,
        },
        AgentConfig {
            name: "augment",
            display_name: "Augment",
            skills_dir: ".augment/skills",
            global_skills_dir: Some(GlobalSkillsDir::Home(".augment/skills")),
            detect: DetectionMethod::DirExists(".augment"),
            universal: false,
        },
        AgentConfig {
            name: "trae",
            display_name: "TRAE",
            skills_dir: ".trae/skills",
            global_skills_dir: Some(GlobalSkillsDir::Home(".trae/skills")),
            detect: DetectionMethod::DirExists(".trae"),
            universal: false,
        },
        AgentConfig {
            name: "zed",
            display_name: "Zed",
            skills_dir: ".zed/skills",
            global_skills_dir: Some(GlobalSkillsDir::Home(".zed/skills")),
            detect: DetectionMethod::DirExists(".zed"),
            universal: false,
        },

        // --- Universal agents (use .agents/skills) ---
        AgentConfig {
            name: "amp",
            display_name: "Amp",
            skills_dir: ".agents/skills",
            global_skills_dir: Some(GlobalSkillsDir::Home(".agents/skills")),
            detect: DetectionMethod::Always,
            universal: true,
        },
        AgentConfig {
            name: "aider",
            display_name: "Aider",
            skills_dir: ".agents/skills",
            global_skills_dir: Some(GlobalSkillsDir::Home(".agents/skills")),
            detect: DetectionMethod::Always,
            universal: true,
        },
        AgentConfig {
            name: "bob",
            display_name: "Bob",
            skills_dir: ".agents/skills",
            global_skills_dir: Some(GlobalSkillsDir::Home(".agents/skills")),
            detect: DetectionMethod::Always,
            universal: true,
        },
        AgentConfig {
            name: "goose",
            display_name: "Goose",
            skills_dir: ".agents/skills",
            global_skills_dir: Some(GlobalSkillsDir::Home(".agents/skills")),
            detect: DetectionMethod::Always,
            universal: true,
        },
        AgentConfig {
            name: "opencode",
            display_name: "OpenCode",
            skills_dir: ".agents/skills",
            global_skills_dir: Some(GlobalSkillsDir::Home(".agents/skills")),
            detect: DetectionMethod::Always,
            universal: true,
        },
        AgentConfig {
            name: "openhands",
            display_name: "OpenHands",
            skills_dir: ".agents/skills",
            global_skills_dir: Some(GlobalSkillsDir::Home(".agents/skills")),
            detect: DetectionMethod::Always,
            universal: true,
        },
        AgentConfig {
            name: "letta",
            display_name: "Letta",
            skills_dir: ".agents/skills",
            global_skills_dir: Some(GlobalSkillsDir::Home(".agents/skills")),
            detect: DetectionMethod::Always,
            universal: true,
        },
        AgentConfig {
            name: "factory",
            display_name: "Factory",
            skills_dir: ".agents/skills",
            global_skills_dir: Some(GlobalSkillsDir::Home(".agents/skills")),
            detect: DetectionMethod::Always,
            universal: true,
        },
        AgentConfig {
            name: "firebender",
            display_name: "Firebender",
            skills_dir: ".agents/skills",
            global_skills_dir: Some(GlobalSkillsDir::Home(".agents/skills")),
            detect: DetectionMethod::Always,
            universal: true,
        },
        AgentConfig {
            name: "mux",
            display_name: "Mux",
            skills_dir: ".agents/skills",
            global_skills_dir: Some(GlobalSkillsDir::Home(".agents/skills")),
            detect: DetectionMethod::Always,
            universal: true,
        },
        AgentConfig {
            name: "ona",
            display_name: "Ona",
            skills_dir: ".agents/skills",
            global_skills_dir: Some(GlobalSkillsDir::Home(".agents/skills")),
            detect: DetectionMethod::Always,
            universal: true,
        },
        AgentConfig {
            name: "spring-ai",
            display_name: "Spring AI",
            skills_dir: ".agents/skills",
            global_skills_dir: Some(GlobalSkillsDir::Home(".agents/skills")),
            detect: DetectionMethod::Always,
            universal: true,
        },
        AgentConfig {
            name: "agentman",
            display_name: "Agentman",
            skills_dir: ".agents/skills",
            global_skills_dir: Some(GlobalSkillsDir::Home(".agents/skills")),
            detect: DetectionMethod::Always,
            universal: true,
        },
        AgentConfig {
            name: "laravel-boost",
            display_name: "Laravel Boost",
            skills_dir: ".agents/skills",
            global_skills_dir: Some(GlobalSkillsDir::Home(".agents/skills")),
            detect: DetectionMethod::Always,
            universal: true,
        },
        AgentConfig {
            name: "autohand",
            display_name: "Autohand Code CLI",
            skills_dir: ".agents/skills",
            global_skills_dir: Some(GlobalSkillsDir::Home(".agents/skills")),
            detect: DetectionMethod::Always,
            universal: true,
        },
        AgentConfig {
            name: "mistral-vibe",
            display_name: "Mistral AI Vibe",
            skills_dir: ".agents/skills",
            global_skills_dir: Some(GlobalSkillsDir::Home(".agents/skills")),
            detect: DetectionMethod::Always,
            universal: true,
        },
        AgentConfig {
            name: "pi",
            display_name: "pi",
            skills_dir: ".agents/skills",
            global_skills_dir: Some(GlobalSkillsDir::Home(".agents/skills")),
            detect: DetectionMethod::Always,
            universal: true,
        },
        AgentConfig {
            name: "vt-code",
            display_name: "VT Code",
            skills_dir: ".agents/skills",
            global_skills_dir: Some(GlobalSkillsDir::Home(".agents/skills")),
            detect: DetectionMethod::Always,
            universal: true,
        },
        AgentConfig {
            name: "command-code",
            display_name: "Command Code",
            skills_dir: ".agents/skills",
            global_skills_dir: Some(GlobalSkillsDir::Home(".agents/skills")),
            detect: DetectionMethod::Always,
            universal: true,
        },
        AgentConfig {
            name: "qodo",
            display_name: "Qodo",
            skills_dir: ".agents/skills",
            global_skills_dir: Some(GlobalSkillsDir::Home(".agents/skills")),
            detect: DetectionMethod::Always,
            universal: true,
        },
        AgentConfig {
            name: "piebald",
            display_name: "Piebald",
            skills_dir: ".agents/skills",
            global_skills_dir: Some(GlobalSkillsDir::Home(".agents/skills")),
            detect: DetectionMethod::Always,
            universal: true,
        },
        AgentConfig {
            name: "snowflake-cortex-code",
            display_name: "Snowflake Cortex Code",
            skills_dir: ".agents/skills",
            global_skills_dir: Some(GlobalSkillsDir::Home(".agents/skills")),
            detect: DetectionMethod::Always,
            universal: true,
        },
        AgentConfig {
            name: "databricks-genie-code",
            display_name: "Databricks Genie Code",
            skills_dir: ".agents/skills",
            global_skills_dir: Some(GlobalSkillsDir::Home(".agents/skills")),
            detect: DetectionMethod::Always,
            universal: true,
        },
        AgentConfig {
            name: "emdash",
            display_name: "Emdash",
            skills_dir: ".agents/skills",
            global_skills_dir: Some(GlobalSkillsDir::Home(".agents/skills")),
            detect: DetectionMethod::Always,
            universal: true,
        },
        AgentConfig {
            name: "antigravity",
            display_name: "Antigravity",
            skills_dir: ".agents/skills",
            global_skills_dir: Some(GlobalSkillsDir::Home(".agents/skills")),
            detect: DetectionMethod::Always,
            universal: true,
        },
        AgentConfig {
            name: "zencoder",
            display_name: "Zencoder",
            skills_dir: ".agents/skills",
            global_skills_dir: Some(GlobalSkillsDir::Home(".agents/skills")),
            detect: DetectionMethod::Always,
            universal: true,
        },
        AgentConfig {
            name: "cloudcode",
            display_name: "CloudCode",
            skills_dir: ".agents/skills",
            global_skills_dir: Some(GlobalSkillsDir::Home(".agents/skills")),
            detect: DetectionMethod::Always,
            universal: true,
        },
        AgentConfig {
            name: "codespin",
            display_name: "Codespin",
            skills_dir: ".agents/skills",
            global_skills_dir: Some(GlobalSkillsDir::Home(".agents/skills")),
            detect: DetectionMethod::Always,
            universal: true,
        },
        AgentConfig {
            name: "void",
            display_name: "Void",
            skills_dir: ".agents/skills",
            global_skills_dir: Some(GlobalSkillsDir::Home(".agents/skills")),
            detect: DetectionMethod::Always,
            universal: true,
        },
        AgentConfig {
            name: "aide",
            display_name: "Aide",
            skills_dir: ".agents/skills",
            global_skills_dir: Some(GlobalSkillsDir::Home(".agents/skills")),
            detect: DetectionMethod::Always,
            universal: true,
        },
        AgentConfig {
            name: "cody",
            display_name: "Cody",
            skills_dir: ".agents/skills",
            global_skills_dir: Some(GlobalSkillsDir::Home(".agents/skills")),
            detect: DetectionMethod::Always,
            universal: true,
        },
        AgentConfig {
            name: "pear",
            display_name: "Pear",
            skills_dir: ".agents/skills",
            global_skills_dir: Some(GlobalSkillsDir::Home(".agents/skills")),
            detect: DetectionMethod::Always,
            universal: true,
        },
    ]
}

/// Returns agents that are detected as installed on this system.
pub fn detect_installed_agents() -> Vec<AgentConfig> {
    get_builtin_agents().into_iter().filter(|a| a.is_installed()).collect()
}

/// Returns only non-universal agents (those with agent-specific skills dirs).
pub fn get_non_universal_agents() -> Vec<AgentConfig> {
    get_builtin_agents().into_iter().filter(|a| !a.universal).collect()
}

/// Returns only universal agents (those using .agents/skills).
pub fn get_universal_agents() -> Vec<AgentConfig> {
    get_builtin_agents().into_iter().filter(|a| a.universal).collect()
}

/// Check if an agent is universal (uses .agents/skills).
pub fn is_universal_agent(name: &str) -> bool {
    get_builtin_agents().iter().any(|a| a.name == name && a.universal)
}

/// Validate agent names against known agents. Returns (valid, invalid).
pub fn validate_agent_names(names: &[String]) -> (Vec<String>, Vec<String>) {
    let all = get_builtin_agents();
    let known: std::collections::HashSet<&str> = all.iter().map(|a| a.name).collect();
    let mut valid = Vec::new();
    let mut invalid = Vec::new();
    for name in names {
        if known.contains(name.as_str()) {
            valid.push(name.clone());
        } else {
            invalid.push(name.clone());
        }
    }
    (valid, invalid)
}
```

Replace `src/core/config.rs`:
```rust
use anyhow::Result;
use serde::Deserialize;
use std::path::PathBuf;

#[derive(Debug, Deserialize, Default)]
pub struct SklzConfig {
    #[serde(default)]
    pub security: SecurityConfig,
}

#[derive(Debug, Deserialize)]
pub struct SecurityConfig {
    #[serde(default = "default_true")]
    pub auto_scan: bool,
    pub blocklist_url: Option<String>,
    #[serde(default = "default_true")]
    pub reputation_check: bool,
    #[serde(default = "default_cache_ttl")]
    pub cache_ttl_hours: u64,
}

impl Default for SecurityConfig {
    fn default() -> Self {
        Self {
            auto_scan: true,
            blocklist_url: None,
            reputation_check: true,
            cache_ttl_hours: 24,
        }
    }
}

fn default_true() -> bool { true }
fn default_cache_ttl() -> u64 { 24 }

/// Load config from ~/.config/sklz/config.toml, returning defaults if not found.
pub fn load_config() -> Result<SklzConfig> {
    let path = config_path();
    if path.exists() {
        let content = std::fs::read_to_string(&path)?;
        let config: SklzConfig = toml::from_str(&content)?;
        Ok(config)
    } else {
        Ok(SklzConfig::default())
    }
}

fn config_path() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("~/.config"))
        .join("sklz")
        .join("config.toml")
}
```

- [ ] **Step 4: Run tests**

Run: `cargo test --test test_agents`
Expected: All 5 tests pass.

- [ ] **Step 5: Commit**

```bash
git add src/core/agents.rs src/core/config.rs tests/test_agents.rs
git commit -m "Add agent configuration system with 45 built-in agents"
```

---

### Task 5: Lock file management

**Files:**
- Create: `src/core/lock.rs`
- Create: `tests/test_lock.rs`

- [ ] **Step 1: Write failing tests**

Create `tests/test_lock.rs`:
```rust
use sklz::core::lock::{
    GlobalLockFile, GlobalSkillEntry, LocalLockFile, LocalSkillEntry,
    read_global_lock, write_global_lock, read_local_lock, write_local_lock,
    compute_skill_folder_hash,
};
use std::path::PathBuf;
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
```

Note: Add `tempfile = "3"` to `[dev-dependencies]` in Cargo.toml.

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test --test test_lock`
Expected: FAIL.

- [ ] **Step 3: Implement lock file management**

Replace `src/core/lock.rs`:
```rust
use anyhow::{Result, Context};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const GLOBAL_LOCK_VERSION: u64 = 3;
const LOCAL_LOCK_VERSION: u64 = 1;

// --- Global Lock File ---

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GlobalLockFile {
    pub version: u64,
    pub skills: BTreeMap<String, GlobalSkillEntry>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dismissed: Option<DismissedPrompts>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_selected_agents: Option<Vec<String>>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct GlobalSkillEntry {
    pub source: String,
    pub source_type: String,
    pub source_url: String,
    #[serde(rename = "ref", skip_serializing_if = "Option::is_none")]
    pub git_ref: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub skill_path: Option<String>,
    #[serde(rename = "skillFolderHash")]
    pub skill_folder_hash: String,
    pub installed_at: String,
    pub updated_at: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub plugin_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_scan_result: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct DismissedPrompts {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub find_skills_prompt: Option<bool>,
}

impl GlobalLockFile {
    pub fn new() -> Self {
        Self {
            version: GLOBAL_LOCK_VERSION,
            skills: BTreeMap::new(),
            dismissed: None,
            last_selected_agents: None,
        }
    }
}

/// Read the global lock file from the given path.
/// If version < 3, returns a fresh empty lock (same as original).
pub fn read_global_lock(path: &Path) -> Result<GlobalLockFile> {
    if !path.exists() {
        return Ok(GlobalLockFile::new());
    }

    let content = std::fs::read_to_string(path)
        .context("Failed to read global lock file")?;

    // Check version first
    let raw: serde_json::Value = serde_json::from_str(&content)
        .context("Failed to parse global lock file")?;

    let version = raw.get("version").and_then(|v| v.as_u64()).unwrap_or(0);
    if version < GLOBAL_LOCK_VERSION {
        // Wipe and return fresh (backward incompatible, same as original)
        return Ok(GlobalLockFile::new());
    }

    let lock: GlobalLockFile = serde_json::from_value(raw)
        .context("Failed to deserialize global lock file")?;

    Ok(lock)
}

/// Write the global lock file.
pub fn write_global_lock(path: &Path, lock: &GlobalLockFile) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let content = serde_json::to_string_pretty(lock)?;
    std::fs::write(path, content)?;
    Ok(())
}

/// Get the default global lock file path.
pub fn global_lock_path() -> PathBuf {
    if let Ok(xdg) = std::env::var("XDG_STATE_HOME") {
        PathBuf::from(xdg).join("skills").join(".skill-lock.json")
    } else {
        dirs::home_dir()
            .unwrap_or_else(|| PathBuf::from("~"))
            .join(".agents")
            .join(".skill-lock.json")
    }
}

// --- Local Lock File ---

#[derive(Debug, Serialize, Deserialize)]
pub struct LocalLockFile {
    pub version: u64,
    pub skills: BTreeMap<String, LocalSkillEntry>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct LocalSkillEntry {
    pub source: String,
    pub source_type: String,
    #[serde(rename = "ref", skip_serializing_if = "Option::is_none")]
    pub git_ref: Option<String>,
    pub hash: String,
}

impl LocalLockFile {
    pub fn new() -> Self {
        Self {
            version: LOCAL_LOCK_VERSION,
            skills: BTreeMap::new(),
        }
    }
}

pub fn read_local_lock(path: &Path) -> Result<LocalLockFile> {
    if !path.exists() {
        return Ok(LocalLockFile::new());
    }
    let content = std::fs::read_to_string(path)?;
    let lock: LocalLockFile = serde_json::from_str(&content)?;
    Ok(lock)
}

pub fn write_local_lock(path: &Path, lock: &LocalLockFile) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let content = serde_json::to_string_pretty(lock)?;
    std::fs::write(path, content)?;
    Ok(())
}

/// Compute SHA-256 hash of all files in a skill directory.
/// Excludes .git and node_modules. Files sorted by relative path for determinism.
pub fn compute_skill_folder_hash(skill_dir: &Path) -> Result<String> {
    let mut files: Vec<(String, Vec<u8>)> = Vec::new();
    collect_files(skill_dir, skill_dir, &mut files)?;
    files.sort_by(|a, b| a.0.cmp(&b.0));

    let mut hasher = Sha256::new();
    for (rel_path, content) in &files {
        hasher.update(rel_path.as_bytes());
        hasher.update(content);
    }

    Ok(format!("{:x}", hasher.finalize()))
}

fn collect_files(
    base: &Path,
    dir: &Path,
    out: &mut Vec<(String, Vec<u8>)>,
) -> Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();

        if name == ".git" || name == "node_modules" {
            continue;
        }

        if path.is_dir() {
            collect_files(base, &path, out)?;
        } else {
            let rel = path.strip_prefix(base)?.to_string_lossy().to_string();
            let content = std::fs::read(&path)?;
            out.push((rel, content));
        }
    }
    Ok(())
}
```

- [ ] **Step 4: Run tests**

Run: `cargo test --test test_lock`
Expected: All 5 tests pass.

- [ ] **Step 5: Commit**

```bash
git add src/core/lock.rs tests/test_lock.rs Cargo.toml
git commit -m "Add lock file management (global v3 + local, compatible with npm skills)"
```

---

### Task 6: Installer (symlink/copy, path safety, skill discovery)

**Files:**
- Create: `src/core/installer.rs`
- Create: `src/core/skills.rs`
- Create: `tests/test_installer.rs`
- Create: `tests/test_skills.rs`

- [ ] **Step 1: Write failing tests for path safety and name sanitization**

Create `tests/test_installer.rs`:
```rust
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
    assert_eq!(sanitize_name("my skill!@#"), "my-skill---");
}

#[test]
fn test_sanitize_path_traversal() {
    assert_eq!(sanitize_name("../../../etc/passwd"), "etc-passwd");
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
```

- [ ] **Step 2: Write failing tests for skill discovery**

Create `tests/test_skills.rs`:
```rust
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
    // Nested also has one
    let nested = dir.path().join("sub").join("nested");
    fs::create_dir_all(&nested).unwrap();
    fs::write(nested.join("SKILL.md"), "---\nname: nested\ndescription: nested\n---\n").unwrap();

    // Without full_depth, root SKILL.md means early return
    let skills = discover_skills(dir.path(), false).unwrap();
    assert_eq!(skills.len(), 1);
    assert_eq!(skills[0].meta.name, "root");

    // With full_depth, both are found
    let skills = discover_skills(dir.path(), true).unwrap();
    assert_eq!(skills.len(), 2);
}
```

- [ ] **Step 3: Run tests to verify they fail**

Run: `cargo test --test test_installer --test test_skills`
Expected: FAIL.

- [ ] **Step 4: Implement installer module**

Replace `src/core/installer.rs`:
```rust
use anyhow::{Result, Context, bail};
use std::path::{Path, PathBuf};
use std::fs;

/// Files to exclude when copying skill contents.
const EXCLUDED_FILES: &[&str] = &["metadata.json"];
const EXCLUDED_DIRS: &[&str] = &[".git", "__pycache__", "__pypackages__"];

/// Sanitize a skill name for safe filesystem use.
/// Lowercase, replace non-[a-z0-9._] with hyphens, strip leading/trailing dots/hyphens.
/// Max 255 chars. Falls back to "unnamed-skill".
pub fn sanitize_name(name: &str) -> String {
    let lower = name.to_lowercase();
    let sanitized: String = lower.chars().map(|c| {
        if c.is_ascii_alphanumeric() || c == '.' || c == '_' {
            c
        } else if c == '/' || c == '\\' {
            // Path separators become nothing (strip traversal)
            '\0'
        } else {
            '-'
        }
    }).filter(|c| *c != '\0').collect();

    // Strip leading/trailing dots and hyphens
    let trimmed = sanitized.trim_matches(|c: char| c == '.' || c == '-');
    if trimmed.is_empty() {
        return "unnamed-skill".to_string();
    }

    let mut result = trimmed.to_string();
    if result.len() > 255 {
        result.truncate(255);
    }
    result
}

/// Check if a target path is safely within a base directory.
/// Both paths are canonicalized. Target must be strictly inside base (not equal).
pub fn is_path_safe(target: &Path, base: &Path) -> bool {
    // Use dunce or manual normalization for paths that may not exist yet
    let norm_base = normalize_path(base);
    let norm_target = normalize_path(target);

    // Target must start with base and be longer (strictly inside)
    norm_target.starts_with(&norm_base) && norm_target != norm_base
}

fn normalize_path(path: &Path) -> PathBuf {
    let mut components = Vec::new();
    for comp in path.components() {
        match comp {
            std::path::Component::ParentDir => { components.pop(); }
            std::path::Component::CurDir => {}
            other => components.push(other),
        }
    }
    components.iter().collect()
}

/// Copy a skill directory to the canonical location, excluding dotfiles and excluded dirs.
pub fn copy_skill_dir(src: &Path, dst: &Path) -> Result<()> {
    fs::create_dir_all(dst)?;

    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().to_string();

        // Skip dotfiles
        if name.starts_with('.') {
            continue;
        }
        // Skip excluded files
        if EXCLUDED_FILES.contains(&name.as_str()) {
            continue;
        }
        // Skip excluded dirs
        if entry.path().is_dir() && EXCLUDED_DIRS.contains(&name.as_str()) {
            continue;
        }

        let dst_path = dst.join(&name);
        if entry.path().is_dir() {
            copy_skill_dir(&entry.path(), &dst_path)?;
        } else {
            fs::copy(entry.path(), &dst_path)?;
        }
    }

    Ok(())
}

/// Create a symlink from agent_skill_dir to canonical_dir.
/// Falls back to copy if symlink creation fails.
/// Returns true if symlink was created, false if copy was used.
pub fn install_skill_for_agent(
    canonical_dir: &Path,
    agent_skills_dir: &Path,
    skill_name: &str,
    force_copy: bool,
) -> Result<bool> {
    let target = agent_skills_dir.join(skill_name);
    fs::create_dir_all(agent_skills_dir)?;

    // Remove existing if present
    if target.exists() || target.is_symlink() {
        if target.is_dir() && !target.is_symlink() {
            fs::remove_dir_all(&target)?;
        } else {
            fs::remove_file(&target).or_else(|_| fs::remove_dir_all(&target))?;
        }
    }

    if force_copy {
        copy_skill_dir(canonical_dir, &target)?;
        return Ok(false);
    }

    // Try symlink first
    #[cfg(unix)]
    {
        match std::os::unix::fs::symlink(canonical_dir, &target) {
            Ok(()) => return Ok(true),
            Err(_) => {
                // Fallback to copy
                copy_skill_dir(canonical_dir, &target)?;
                return Ok(false);
            }
        }
    }

    #[cfg(windows)]
    {
        match std::os::windows::fs::symlink_dir(canonical_dir, &target) {
            Ok(()) => return Ok(true),
            Err(_) => {
                copy_skill_dir(canonical_dir, &target)?;
                return Ok(false);
            }
        }
    }

    #[cfg(not(any(unix, windows)))]
    {
        copy_skill_dir(canonical_dir, &target)?;
        Ok(false)
    }
}

/// List all installed skills in a directory (looks for subdirs containing SKILL.md).
pub fn list_installed_skills(skills_dir: &Path) -> Result<Vec<PathBuf>> {
    let mut result = Vec::new();
    if !skills_dir.exists() {
        return Ok(result);
    }
    for entry in fs::read_dir(skills_dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.is_dir() && path.join("SKILL.md").exists() {
            result.push(path);
        } else if path.is_symlink() {
            // Follow symlink
            let real = fs::read_link(&path)?;
            let resolved = if real.is_relative() {
                skills_dir.join(&real)
            } else {
                real
            };
            if resolved.join("SKILL.md").exists() {
                result.push(path);
            }
        }
    }
    result.sort();
    Ok(result)
}

/// Remove a skill from an agent's skills directory.
pub fn remove_skill(agent_skills_dir: &Path, skill_name: &str) -> Result<()> {
    let target = agent_skills_dir.join(skill_name);
    if !target.exists() && !target.is_symlink() {
        bail!("Skill '{}' not found at {}", skill_name, target.display());
    }

    if target.is_symlink() {
        fs::remove_file(&target)?;
    } else if target.is_dir() {
        fs::remove_dir_all(&target)?;
    } else {
        fs::remove_file(&target)?;
    }

    Ok(())
}
```

- [ ] **Step 5: Implement skill discovery**

Replace `src/core/skills.rs`:
```rust
use anyhow::Result;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

use crate::core::frontmatter::parse_frontmatter;
use crate::core::types::SkillInfo;

/// Priority directories to scan for skills (relative to search root).
const PRIORITY_DIRS: &[&str] = &[
    "skills",
    "skills/.curated",
    "skills/.experimental",
    "skills/.system",
    ".agents/skills",
    ".claude/skills",
    ".cursor/skills",
    ".cline/skills",
    ".roo/skills",
    ".windsurf/skills",
    ".gemini/skills",
    ".codex/skills",
    ".kiro/skills",
    ".junie/skills",
    ".augment/skills",
    ".trae/skills",
    ".zed/skills",
    ".github/skills",
];

const MAX_RECURSIVE_DEPTH: usize = 5;

/// Discover all skills in a directory following the priority order.
/// Returns deduplicated skills (by name, first-found wins).
pub fn discover_skills(root: &Path, full_depth: bool) -> Result<Vec<SkillInfo>> {
    let mut found: Vec<SkillInfo> = Vec::new();
    let mut seen_names: HashSet<String> = HashSet::new();

    // 1. Check root for SKILL.md
    if root.join("SKILL.md").exists() {
        if let Ok(skill) = parse_skill_at(root) {
            if !full_depth {
                return Ok(vec![skill]);
            }
            seen_names.insert(skill.meta.name.clone());
            found.push(skill);
        }
    }

    // 2. Scan priority directories
    for dir_name in PRIORITY_DIRS {
        let dir = root.join(dir_name);
        if dir.is_dir() {
            scan_dir_for_skills(&dir, &mut found, &mut seen_names)?;
        }
    }

    // 3. Recursive fallback if nothing found (or full_depth)
    if found.is_empty() || full_depth {
        recursive_scan(root, 0, &mut found, &mut seen_names)?;
    }

    Ok(found)
}

/// Parse a SKILL.md at the given directory path.
pub fn parse_skill_at(skill_dir: &Path) -> Result<SkillInfo> {
    let skill_md = skill_dir.join("SKILL.md");
    let content = std::fs::read_to_string(&skill_md)?;
    let (meta, _body) = parse_frontmatter(&content)?;

    Ok(SkillInfo {
        meta,
        path: skill_dir.to_path_buf(),
        skill_md_path: skill_md,
    })
}

/// Scan a directory's immediate subdirectories for SKILL.md files.
fn scan_dir_for_skills(
    dir: &Path,
    found: &mut Vec<SkillInfo>,
    seen: &mut HashSet<String>,
) -> Result<()> {
    if !dir.exists() {
        return Ok(());
    }

    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.is_dir() && path.join("SKILL.md").exists() {
            if let Ok(skill) = parse_skill_at(&path) {
                if seen.insert(skill.meta.name.clone()) {
                    found.push(skill);
                }
            }
        }
    }

    Ok(())
}

/// Recursively scan for SKILL.md up to MAX_RECURSIVE_DEPTH.
fn recursive_scan(
    dir: &Path,
    depth: usize,
    found: &mut Vec<SkillInfo>,
    seen: &mut HashSet<String>,
) -> Result<()> {
    if depth >= MAX_RECURSIVE_DEPTH {
        return Ok(());
    }

    let entries = match std::fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => return Ok(()),
    };

    for entry in entries {
        let entry = entry?;
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();

        // Skip hidden dirs and common excludes
        if name.starts_with('.') || name == "node_modules" || name == "__pycache__" {
            continue;
        }

        if path.is_dir() {
            if path.join("SKILL.md").exists() {
                if let Ok(skill) = parse_skill_at(&path) {
                    if seen.insert(skill.meta.name.clone()) {
                        found.push(skill);
                    }
                }
            }
            recursive_scan(&path, depth + 1, found, seen)?;
        }
    }

    Ok(())
}

/// Filter skills, optionally excluding internal ones.
pub fn filter_skills(
    skills: Vec<SkillInfo>,
    skill_filter: Option<&str>,
    include_internal: bool,
) -> Vec<SkillInfo> {
    skills.into_iter().filter(|s| {
        // Filter by name if specified
        if let Some(filter) = skill_filter {
            if s.meta.name != filter {
                return false;
            }
        }
        // Filter internal skills
        if !include_internal {
            if let Some(ref metadata) = s.meta.metadata {
                if metadata.get("internal").map(|v| v == "true").unwrap_or(false) {
                    return false;
                }
            }
        }
        true
    }).collect()
}
```

- [ ] **Step 6: Run tests**

Run: `cargo test --test test_installer --test test_skills`
Expected: All tests pass.

- [ ] **Step 7: Commit**

```bash
git add src/core/installer.rs src/core/skills.rs tests/test_installer.rs tests/test_skills.rs
git commit -m "Add installer (symlink/copy, path safety) and skill discovery"
```

---

### Task 7: Git operations

**Files:**
- Create: `src/core/git.rs`

- [ ] **Step 1: Implement git clone with timeout**

Replace `src/core/git.rs`:
```rust
use anyhow::{Result, bail, Context};
use std::path::Path;
use std::time::Duration;

const CLONE_TIMEOUT_SECS: u64 = 60;

/// Clone a git repository to the target directory.
/// Uses shell `git` for reliability with SSH keys and credential helpers.
pub fn clone_repo(url: &str, target: &Path, git_ref: Option<&str>) -> Result<()> {
    let mut cmd = std::process::Command::new("git");
    cmd.arg("clone")
        .arg("--depth").arg("1");

    if let Some(r) = git_ref {
        cmd.arg("--branch").arg(r);
    }

    cmd.arg(url).arg(target);

    let output = run_with_timeout(cmd, Duration::from_secs(CLONE_TIMEOUT_SECS))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        if stderr.contains("timed out") || stderr.contains("timeout") {
            bail!(
                "Clone timed out after {}s. This often happens with private repos \
                 that require authentication.\n\
                 Ensure you have access and your SSH keys or credentials are configured:\n\
                 - For SSH: ssh-add -l (to check loaded keys)\n\
                 - For HTTPS: gh auth status (if using GitHub CLI)",
                CLONE_TIMEOUT_SECS
            );
        }
        if stderr.contains("Authentication failed") || stderr.contains("Permission denied")
            || stderr.contains("could not read Username")
        {
            bail!(
                "Authentication failed for {}.\n\
                 - For private repos, ensure you have access\n\
                 - For SSH: Check your keys with 'ssh -T git@github.com'\n\
                 - For HTTPS: Run 'gh auth login' or configure git credentials",
                url
            );
        }
        bail!("Failed to clone {}: {}", url, stderr.trim());
    }

    // If no ref was specified but we need a specific branch, we already cloned default
    Ok(())
}

fn run_with_timeout(
    mut cmd: std::process::Command,
    timeout: Duration,
) -> Result<std::process::Output> {
    let mut child = cmd.stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .context("Failed to spawn git")?;

    let start = std::time::Instant::now();

    loop {
        match child.try_wait()? {
            Some(status) => {
                let stdout = child.stdout.take().map(|mut s| {
                    let mut buf = Vec::new();
                    std::io::Read::read_to_end(&mut s, &mut buf).ok();
                    buf
                }).unwrap_or_default();
                let stderr = child.stderr.take().map(|mut s| {
                    let mut buf = Vec::new();
                    std::io::Read::read_to_end(&mut s, &mut buf).ok();
                    buf
                }).unwrap_or_default();

                return Ok(std::process::Output { status, stdout, stderr });
            }
            None => {
                if start.elapsed() > timeout {
                    let _ = child.kill();
                    bail!(
                        "Clone timed out after {}s. This often happens with private repos \
                         that require authentication.\n\
                         Ensure you have access and your SSH keys or credentials are configured:\n\
                         - For SSH: ssh-add -l (to check loaded keys)\n\
                         - For HTTPS: gh auth status (if using GitHub CLI)",
                        timeout.as_secs()
                    );
                }
                std::thread::sleep(Duration::from_millis(100));
            }
        }
    }
}

/// Create a temporary directory for cloning.
pub fn create_temp_clone_dir() -> Result<tempfile::TempDir> {
    tempfile::TempDir::new().context("Failed to create temporary directory for clone")
}
```

Note: Add `tempfile = "3"` to the main `[dependencies]` in Cargo.toml (not just dev-deps).

- [ ] **Step 2: Verify it compiles**

Run: `cargo check`
Expected: Compiles.

- [ ] **Step 3: Commit**

```bash
git add src/core/git.rs Cargo.toml
git commit -m "Add git clone with timeout and error handling"
```

---

### Task 8: CLI output formatting

**Files:**
- Create: `src/cli/output.rs`

- [ ] **Step 1: Implement clack-style output formatting**

Replace `src/cli/output.rs`:
```rust
//! CLI output formatting - replicates @clack/prompts style output.
//! Uses raw ANSI escape codes for 256-color support.

/// ANSI color codes
pub const RESET: &str = "\x1b[0m";
pub const BOLD: &str = "\x1b[1m";
pub const DIM: &str = "\x1b[2m";
pub const CYAN: &str = "\x1b[36m";
pub const GREEN: &str = "\x1b[32m";
pub const RED: &str = "\x1b[31m";
pub const YELLOW: &str = "\x1b[33m";
pub const BG_CYAN: &str = "\x1b[46m";
pub const BG_RED: &str = "\x1b[41m";
pub const WHITE: &str = "\x1b[37m";
pub const BLACK: &str = "\x1b[30m";

// 256-color grays for banner
pub const GRAY_250: &str = "\x1b[38;5;250m";
pub const GRAY_248: &str = "\x1b[38;5;248m";
pub const GRAY_245: &str = "\x1b[38;5;245m";
pub const GRAY_243: &str = "\x1b[38;5;243m";
pub const GRAY_240: &str = "\x1b[38;5;240m";
pub const GRAY_238: &str = "\x1b[38;5;238m";
pub const GRAY_DIM: &str = "\x1b[38;5;102m";
pub const GRAY_TEXT: &str = "\x1b[38;5;145m";

/// Print the SKILLS ASCII banner with gradient grays.
pub fn print_banner() {
    let lines = [
        (GRAY_250, r"███████╗██╗  ██╗██╗     ╔═══╗"),
        (GRAY_248, r"██╔════╝██║ ██╔╝██║     ╚══╗║"),
        (GRAY_245, r"███████╗█████╔╝ ██║     ╔══╝║"),
        (GRAY_243, r"╚════██║██╔═██╗ ██║     ║╔══╝"),
        (GRAY_240, r"███████║██║  ██╗███████╗║╚══╗"),
        (GRAY_238, r"╚══════╝╚═╝  ╚═╝╚══════╝╚═══╝"),
    ];

    for (color, line) in &lines {
        println!("{}{}{}", color, line, RESET);
    }
    println!();
}

/// Print the help/command summary shown when running `sklz` without args (non-tty).
pub fn print_help_summary() {
    print_banner();
    println!("The open agent skills ecosystem");
    println!();

    let commands = [
        ("sklz add <source>", "Add a new skill"),
        ("sklz remove", "Remove installed skills"),
        ("sklz list", "List installed skills"),
        ("sklz find [query]", "Search for skills"),
        ("", ""),
        ("sklz check", "Check for updates"),
        ("sklz update", "Update all skills"),
        ("", ""),
        ("sklz install", "Restore from skills-lock.json"),
        ("sklz init [name]", "Create a new skill"),
        ("sklz scan [path]", "Security scan a skill"),
    ];

    for (cmd, desc) in &commands {
        if cmd.is_empty() {
            println!();
        } else {
            println!(
                "  {GRAY_DIM}${RESET} {GRAY_TEXT}{}{RESET}        {DIM}{}{RESET}",
                cmd, desc
            );
        }
    }

    println!();
    println!("try: sklz add vercel-labs/agent-skills");
    println!();
    println!("Discover more skills at https://skills.sh/");
}

/// Print a clack-style intro bar.
pub fn intro(text: &str) {
    println!("{BG_CYAN}{BLACK} {} {RESET}", text);
}

/// Print a clack-style outro.
pub fn outro(text: &str) {
    println!("{GREEN}Done!{RESET}  {DIM}{}{RESET}", text);
}

/// Print a clack-style step (completed).
pub fn step(text: &str) {
    println!("\u{25C7} {}", text);
}

/// Print a clack-style info message.
pub fn info(text: &str) {
    println!("\u{25C7} {}", text);
}

/// Print a clack-style error.
pub fn error(title: &str, detail: &str) {
    eprintln!(
        "{BG_RED}{WHITE}{BOLD} ERROR {RESET} {}\n{}",
        title, detail
    );
}

/// Print a success checkmark.
pub fn success(text: &str) {
    println!("{GREEN}\u{2713}{RESET} {}", text);
}

/// Print a failure X mark.
pub fn fail(text: &str) {
    println!("{RED}\u{2717}{RESET} {}", text);
}

/// Print a warning.
pub fn warn(text: &str) {
    println!("{YELLOW}\u{26A0}{RESET} {}", text);
}

/// Print a clack-style note box.
pub fn note(title: &str, body: &str) {
    println!(" {GREEN}{BOLD}{}{RESET} ", title);
    for line in body.lines() {
        println!("\u{2502} {}", line);
    }
    println!();
}

/// Format install count for display (1K, 1.5K, 1M, etc.).
pub fn format_install_count(count: u64) -> String {
    if count >= 1_000_000 {
        let m = count as f64 / 1_000_000.0;
        if m == m.floor() {
            format!("{}M", m as u64)
        } else {
            format!("{:.1}M", m)
        }
    } else if count >= 1_000 {
        let k = count as f64 / 1_000.0;
        if k == k.floor() {
            format!("{}K", k as u64)
        } else {
            format!("{:.1}K", k)
        }
    } else {
        count.to_string()
    }
}

/// Format install count with "install(s)" suffix.
pub fn format_installs(count: u64) -> String {
    let formatted = format_install_count(count);
    if count == 1 {
        format!("{} install", formatted)
    } else {
        format!("{} installs", formatted)
    }
}

/// Shorten a path for display (replace home with ~, cwd with .).
pub fn shorten_path(path: &std::path::Path) -> String {
    let path_str = path.to_string_lossy();

    if let Ok(cwd) = std::env::current_dir() {
        let cwd_str = cwd.to_string_lossy();
        if path_str.starts_with(cwd_str.as_ref()) {
            return format!(".{}", &path_str[cwd_str.len()..]);
        }
    }

    if let Some(home) = dirs::home_dir() {
        let home_str = home.to_string_lossy();
        if path_str.starts_with(home_str.as_ref()) {
            return format!("~{}", &path_str[home_str.len()..]);
        }
    }

    path_str.to_string()
}
```

- [ ] **Step 2: Verify it compiles**

Run: `cargo check`
Expected: Compiles.

- [ ] **Step 3: Commit**

```bash
git add src/cli/output.rs
git commit -m "Add CLI output formatting with clack-style display"
```

---

## Phase 2: CLI Commands

### Task 9: `sklz init` command

**Files:**
- Create: `src/cli/init.rs`
- Modify: `src/cli/mod.rs`

- [ ] **Step 1: Implement init command**

Create `src/cli/init.rs`:
```rust
use anyhow::{Result, bail};
use std::path::PathBuf;

use crate::cli::output;

/// Run the `sklz init [name]` command.
pub fn run_init(name: Option<&str>) -> Result<()> {
    output::print_banner();

    let (skill_name, skill_md_path) = if let Some(name) = name {
        let dir = PathBuf::from(name);
        (name.to_string(), dir.join("SKILL.md"))
    } else {
        let cwd_name = std::env::current_dir()?
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "my-skill".to_string());
        (cwd_name, PathBuf::from("SKILL.md"))
    };

    if skill_md_path.exists() {
        bail!("Skill already exists at {}", skill_md_path.display());
    }

    // Create parent directory if needed
    if let Some(parent) = skill_md_path.parent() {
        if parent != PathBuf::from("") && parent != PathBuf::from(".") {
            std::fs::create_dir_all(parent)?;
        }
    }

    let template = format!(
        r#"---
name: {}
description: A brief description of what this skill does
---

# {}

Instructions for the agent to follow when this skill is activated.

## When to use

Describe when this skill should be used.

## Instructions

1. First step
2. Second step
3. Additional steps as needed
"#,
        skill_name, skill_name
    );

    std::fs::write(&skill_md_path, template)?;

    println!("Initialized skill: {}{}{}", output::CYAN, skill_name, output::RESET);
    println!();
    println!("Created:");
    println!("  {}", skill_md_path.display());
    println!();
    println!("Next steps:");
    println!("  1. Edit {} to define your skill instructions", skill_md_path.display());
    println!("  2. Update the name and description in the frontmatter");
    println!();
    println!("Publishing:");
    println!("  GitHub:  Push to a repo, then sklz add <owner>/<repo>");
    println!("  URL:     Host the file, then sklz add https://example.com/{}/SKILL.md", skill_name);
    println!();
    println!("Browse existing skills for inspiration at https://skills.sh/");

    Ok(())
}
```

- [ ] **Step 2: Wire init into CLI dispatch**

Update `src/cli/mod.rs` - add `mod init;` and update the `dispatch` function to handle `Command::Init`:

Add near the top:
```rust
pub mod init;
```

In the `dispatch` function, add a match arm:
```rust
Command::Init { name } => {
    init::run_init(name.as_deref())
}
```

- [ ] **Step 3: Test manually**

Run: `cargo run -- init test-skill`
Expected: Creates `test-skill/SKILL.md` with template content. Clean up: `rm -rf test-skill`

- [ ] **Step 4: Commit**

```bash
git add src/cli/init.rs src/cli/mod.rs
git commit -m "Add sklz init command"
```

**TESTER CHECKPOINT:** Run `npx skills init test-skill` and `sklz init test-skill` in separate temp dirs. Compare the generated SKILL.md and console output.

---

### Task 10: `sklz list` command

**Files:**
- Create: `src/cli/list.rs`
- Modify: `src/cli/mod.rs`

- [ ] **Step 1: Implement list command**

Create `src/cli/list.rs`:
```rust
use anyhow::Result;
use std::path::PathBuf;

use crate::cli::output;
use crate::core::agents::{get_builtin_agents, validate_agent_names, AgentConfig};
use crate::core::frontmatter::parse_frontmatter;
use crate::core::installer::list_installed_skills;

#[derive(Debug)]
struct InstalledSkill {
    name: String,
    canonical_path: PathBuf,
    agents: Vec<String>,
    plugin_name: Option<String>,
}

pub fn run_list(global: bool, agent_filter: &[String], json: bool) -> Result<()> {
    // Validate agent names if provided
    if !agent_filter.is_empty() {
        let (_, invalid) = validate_agent_names(agent_filter);
        if !invalid.is_empty() {
            let all = get_builtin_agents();
            let valid_names: Vec<&str> = all.iter().map(|a| a.name).collect();
            eprintln!(
                "{}Invalid agents: {}{}",
                output::YELLOW, invalid.join(", "), output::RESET
            );
            eprintln!(
                "{}Valid agents: {}{}",
                output::DIM, valid_names.join(", "), output::RESET
            );
            std::process::exit(1);
        }
    }

    let all_agents = get_builtin_agents();
    let agents_to_check: Vec<&AgentConfig> = if agent_filter.is_empty() {
        all_agents.iter().collect()
    } else {
        all_agents.iter().filter(|a| agent_filter.contains(&a.name.to_string())).collect()
    };

    // Collect installed skills across all agents
    let mut skills_map: std::collections::HashMap<String, InstalledSkill> =
        std::collections::HashMap::new();

    for agent in &agents_to_check {
        let skills_dir = if global {
            match agent.global_skills_path() {
                Some(p) => p,
                None => continue,
            }
        } else {
            agent.project_skills_dir()
        };

        let installed = list_installed_skills(&skills_dir)?;
        for skill_path in installed {
            let skill_name = skill_path
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default();

            let entry = skills_map.entry(skill_name.clone()).or_insert_with(|| {
                // Try to resolve canonical path
                let canonical = if skill_path.is_symlink() {
                    std::fs::read_link(&skill_path)
                        .unwrap_or_else(|_| skill_path.clone())
                } else {
                    skill_path.clone()
                };

                InstalledSkill {
                    name: skill_name.clone(),
                    canonical_path: canonical,
                    agents: Vec::new(),
                    plugin_name: None,
                }
            });

            entry.agents.push(agent.display_name.to_string());
        }
    }

    if skills_map.is_empty() {
        if global {
            println!("No global skills found.");
            println!("Try listing project skills without -g");
        } else {
            println!("No project skills found.");
            println!("Try listing global skills with -g");
        }
        return Ok(());
    }

    let mut skills: Vec<InstalledSkill> = skills_map.into_values().collect();
    skills.sort_by(|a, b| a.name.cmp(&b.name));

    if json {
        print_json(&skills, global)?;
    } else {
        print_table(&skills, global)?;
    }

    Ok(())
}

fn print_table(skills: &[InstalledSkill], global: bool) -> Result<()> {
    let scope = if global { "Global" } else { "Project" };
    println!("{} Skills", scope);
    println!();

    for skill in skills {
        let short_path = output::shorten_path(&skill.canonical_path);
        println!(
            "{}{}{} {}{}{}",
            output::CYAN, skill.name, output::RESET,
            output::DIM, short_path, output::RESET
        );

        let agents_str = if skill.agents.len() > 5 {
            let shown: Vec<&str> = skill.agents[..5].iter().map(|s| s.as_str()).collect();
            format!("{} +{} more", shown.join(", "), skill.agents.len() - 5)
        } else if skill.agents.is_empty() {
            format!("{}not linked{}", output::YELLOW, output::RESET)
        } else {
            skill.agents.join(", ")
        };

        println!("  Agents: {}", agents_str);
        println!();
    }

    Ok(())
}

fn print_json(skills: &[InstalledSkill], global: bool) -> Result<()> {
    let scope = if global { "global" } else { "project" };
    let json_skills: Vec<serde_json::Value> = skills.iter().map(|s| {
        serde_json::json!({
            "name": s.name,
            "path": s.canonical_path.to_string_lossy(),
            "scope": scope,
            "agents": s.agents,
        })
    }).collect();

    println!("{}", serde_json::to_string_pretty(&json_skills)?);
    Ok(())
}
```

- [ ] **Step 2: Wire into dispatch**

Add `pub mod list;` to `src/cli/mod.rs` and add the match arm:
```rust
Command::List { global, agent, json } => {
    list::run_list(global, &agent, json)
}
```

- [ ] **Step 3: Verify it compiles and test with empty state**

Run: `cargo run -- list`
Expected: "No project skills found."

Run: `cargo run -- list --json`
Expected: Empty JSON array `[]`

- [ ] **Step 4: Commit**

```bash
git add src/cli/list.rs src/cli/mod.rs
git commit -m "Add sklz list command with table and JSON output"
```

**TESTER CHECKPOINT:** Compare `npx skills list` vs `sklz list` with identical installed skills.

---

### Task 11: `sklz add` command

This is the most complex command. It orchestrates source parsing, cloning, discovery, agent selection, installation, and lock file updates.

**Files:**
- Create: `src/cli/add.rs`
- Modify: `src/cli/mod.rs`

- [ ] **Step 1: Implement the add command**

Create `src/cli/add.rs`:
```rust
use anyhow::{Result, bail};
use std::io::{self, Write};

use crate::cli::output;
use crate::core::agents::{get_builtin_agents, detect_installed_agents, validate_agent_names, is_universal_agent};
use crate::core::git;
use crate::core::installer::{copy_skill_dir, install_skill_for_agent, sanitize_name, is_path_safe};
use crate::core::lock::{
    read_global_lock, write_global_lock, read_local_lock, write_local_lock,
    global_lock_path, compute_skill_folder_hash, GlobalSkillEntry,
    LocalSkillEntry,
};
use crate::core::skills::{discover_skills, filter_skills};
use crate::core::source_parser::parse_source;
use crate::core::types::SourceType;

pub struct AddOptions {
    pub source: String,
    pub global: bool,
    pub agent_filter: Vec<String>,
    pub skill_filter: Vec<String>,
    pub list_only: bool,
    pub yes: bool,
    pub copy: bool,
    pub all: bool,
    pub full_depth: bool,
    pub no_scan: bool,
}

pub fn run_add(opts: AddOptions) -> Result<()> {
    output::intro("sklz");

    // 1. Parse source
    let source = parse_source(&opts.source)?;
    let ref_display = source.git_ref.as_deref().unwrap_or("");
    let mut source_line = format!("Source: {}", source.original);
    if !ref_display.is_empty() {
        source_line.push_str(&format!(" @ {}{}{}", output::YELLOW, ref_display, output::RESET));
    }
    if let Some(ref sub) = source.subpath {
        source_line.push_str(&format!(" ({})", sub));
    }
    if let Some(ref filter) = source.skill_filter {
        source_line.push_str(&format!(" @{}{}{}", output::CYAN, filter, output::RESET));
    }
    output::step(&source_line);

    // 2. Validate agent filter
    if !opts.agent_filter.is_empty() {
        let (_, invalid) = validate_agent_names(&opts.agent_filter);
        if !invalid.is_empty() {
            let all = get_builtin_agents();
            let valid_names: Vec<&str> = all.iter().map(|a| a.name).collect();
            output::error(
                &format!("Invalid agents: {}", invalid.join(", ")),
                &format!("Valid agents: {}", valid_names.join(", ")),
            );
            std::process::exit(1);
        }
    }

    // 3. Get skills from source
    let skills = match source.source_type {
        SourceType::Local => {
            let path = std::path::PathBuf::from(&source.url);
            discover_skills(&path, opts.full_depth)?
        }
        SourceType::GitHub | SourceType::GitLab | SourceType::Git => {
            let temp_dir = git::create_temp_clone_dir()?;
            git::clone_repo(&source.url, temp_dir.path(), source.git_ref.as_deref())?;

            let search_root = if let Some(ref sub) = source.subpath {
                temp_dir.path().join(sub)
            } else {
                temp_dir.path().to_path_buf()
            };

            discover_skills(&search_root, opts.full_depth)?
        }
        SourceType::WellKnown => {
            // TODO: implement well-known provider
            bail!("Well-known provider not yet implemented");
        }
    };

    // 4. Apply filters
    let include_internal = std::env::var("INSTALL_INTERNAL_SKILLS")
        .map(|v| v == "1" || v == "true")
        .unwrap_or(false);

    let skill_name_filter = opts.skill_filter.first().map(|s| s.as_str())
        .or(source.skill_filter.as_deref());

    let filtered = filter_skills(skills, skill_name_filter, include_internal);

    if filtered.is_empty() {
        output::step("No skills found");
        bail!("No valid skills found. Skills require a SKILL.md with name and description.");
    }

    output::step(&format!("Found {} skill{}", filtered.len(), if filtered.len() == 1 { "" } else { "s" }));

    // 5. List-only mode
    if opts.list_only {
        for skill in &filtered {
            println!(
                "  {}{}{} - {}",
                output::CYAN, skill.meta.name, output::RESET,
                skill.meta.description
            );
        }
        return Ok(());
    }

    // 6. Display skill info
    if filtered.len() == 1 {
        let s = &filtered[0];
        println!(
            "Skill: {}{}{}",
            output::CYAN, s.meta.name, output::RESET
        );
        println!("  {}{}{}", output::DIM, s.meta.description, output::RESET);
    } else if opts.yes || opts.all {
        println!("Installing all {} skills", filtered.len());
    } else {
        for s in &filtered {
            println!(
                "  {}{}{} - {}{}{}",
                output::CYAN, s.meta.name, output::RESET,
                output::DIM, s.meta.description, output::RESET
            );
        }
    }

    // 7. Determine target agents
    let detected = detect_installed_agents();
    let agents = if opts.all {
        detected.clone()
    } else if !opts.agent_filter.is_empty() {
        detected.iter()
            .filter(|a| opts.agent_filter.contains(&a.name.to_string()))
            .cloned()
            .collect()
    } else if opts.yes && detected.len() == 1 {
        detected.clone()
    } else if opts.yes {
        detected.clone()
    } else {
        // Interactive agent selection would go here
        // For now, use all detected
        detected.clone()
    };

    output::step(&format!("{} agents", agents.len()));

    if agents.is_empty() {
        bail!("No agents detected. Install an AI agent first.");
    }

    // Show agent names
    let agent_names: Vec<&str> = agents.iter().map(|a| a.display_name).collect();
    if agent_names.len() <= 5 {
        println!(
            "Installing to: {}",
            agent_names.iter().map(|n| format!("{}{}{}", output::CYAN, n, output::RESET)).collect::<Vec<_>>().join(", ")
        );
    } else {
        println!("Installing to all {} agents", agent_names.len());
    }

    // 8. Confirmation
    if !opts.yes && !opts.all {
        print!("\nProceed with installation? [Y/n] ");
        io::stdout().flush()?;
        let mut input = String::new();
        io::stdin().read_line(&mut input)?;
        let input = input.trim().to_lowercase();
        if input == "n" || input == "no" {
            println!("Installation cancelled");
            return Ok(());
        }
    }

    // 9. Install each skill
    let canonical_base = if opts.global {
        dirs::home_dir()
            .unwrap_or_else(|| std::path::PathBuf::from("~"))
            .join(".agents/skills")
    } else {
        std::path::PathBuf::from(".agents/skills")
    };

    let mut global_lock = read_global_lock(&global_lock_path())?;
    let local_lock_path = std::path::PathBuf::from("skills-lock.json");
    let mut local_lock = read_local_lock(&local_lock_path)?;

    let now = chrono::Utc::now().to_rfc3339();
    let mut installed_count = 0;

    for skill in &filtered {
        let safe_name = sanitize_name(&skill.meta.name);
        let canonical_dir = canonical_base.join(&safe_name);

        // Copy to canonical location
        std::fs::create_dir_all(&canonical_base)?;
        if canonical_dir.exists() {
            std::fs::remove_dir_all(&canonical_dir)?;
        }
        copy_skill_dir(&skill.path, &canonical_dir)?;

        // Install for each agent
        let mut symlinked_agents = Vec::new();
        let mut copied_agents = Vec::new();

        for agent in &agents {
            if is_universal_agent(agent.name) {
                // Universal agents use .agents/skills directly - already installed
                continue;
            }

            let agent_dir = if opts.global {
                match agent.global_skills_path() {
                    Some(p) => p,
                    None => continue,
                }
            } else {
                agent.project_skills_dir()
            };

            let used_symlink = install_skill_for_agent(
                &canonical_dir,
                &agent_dir,
                &safe_name,
                opts.copy,
            )?;

            if used_symlink {
                symlinked_agents.push(agent.display_name);
            } else {
                copied_agents.push(agent.display_name);
            }
        }

        // Update lock files
        let skill_path_relative = skill.skill_md_path
            .strip_prefix(skill.path.parent().unwrap_or(skill.path.as_path()))
            .map(|p| p.to_string_lossy().to_string())
            .ok();

        let folder_hash = compute_skill_folder_hash(&canonical_dir)
            .unwrap_or_default();

        global_lock.skills.insert(safe_name.clone(), GlobalSkillEntry {
            source: source.owner.as_ref()
                .zip(source.repo.as_ref())
                .map(|(o, r)| format!("{}/{}", o, r))
                .unwrap_or_else(|| source.original.clone()),
            source_type: source.source_type.to_string(),
            source_url: source.url.clone(),
            git_ref: source.git_ref.clone(),
            skill_path: skill_path_relative,
            skill_folder_hash: folder_hash.clone(),
            installed_at: now.clone(),
            updated_at: now.clone(),
            plugin_name: None,
            last_scan_result: None,
        });

        local_lock.skills.insert(safe_name.clone(), LocalSkillEntry {
            source: source.owner.as_ref()
                .zip(source.repo.as_ref())
                .map(|(o, r)| format!("{}/{}", o, r))
                .unwrap_or_else(|| source.original.clone()),
            source_type: source.source_type.to_string(),
            git_ref: source.git_ref.clone(),
            hash: folder_hash,
        });

        // Display result
        let canonical_display = output::shorten_path(&canonical_dir);
        output::success(&canonical_display);

        let universal_agents: Vec<&str> = agents.iter()
            .filter(|a| is_universal_agent(a.name))
            .map(|a| a.display_name)
            .collect();

        if !universal_agents.is_empty() {
            let display = if universal_agents.len() > 5 {
                format!("{} +{} more", universal_agents[..5].join(", "), universal_agents.len() - 5)
            } else {
                universal_agents.join(", ")
            };
            println!("  {}universal:{} {}", output::GREEN, output::RESET, display);
        }

        if !symlinked_agents.is_empty() {
            println!("  {}symlink \u{2192}{} {}", output::DIM, output::RESET, symlinked_agents.join(", "));
        }
        if !copied_agents.is_empty() {
            println!("  {}copy \u{2192}{} {}", output::DIM, output::RESET, copied_agents.join(", "));
        }

        installed_count += 1;
    }

    // Write lock files
    write_global_lock(&global_lock_path(), &global_lock)?;
    if !opts.global {
        write_local_lock(&local_lock_path, &local_lock)?;
    }

    println!();
    output::outro("Review skills before use; they run with full agent permissions.");

    Ok(())
}
```

- [ ] **Step 2: Wire into dispatch**

Add `pub mod add;` to `src/cli/mod.rs` and the match arm:
```rust
Command::Add { source, global, agent, skill, list, yes, copy, all, full_depth, no_scan } => {
    add::run_add(add::AddOptions {
        source,
        global,
        agent_filter: agent,
        skill_filter: skill,
        list_only: list,
        yes,
        copy,
        all,
        full_depth,
        no_scan,
    })
}
```

- [ ] **Step 3: Test with a real skill repo**

Run (in a temp directory):
```bash
cargo run -- add anthropics/skills -y --global
cargo run -- list -g
```

Expected: Skills from anthropics/skills are installed globally, lock file updated.

- [ ] **Step 4: Commit**

```bash
git add src/cli/add.rs src/cli/mod.rs
git commit -m "Add sklz add command with full install flow"
```

**TESTER CHECKPOINT:** Compare `npx skills add anthropics/skills -y -g` vs `sklz add anthropics/skills -y -g`. Compare lock files, filesystem state, and output.

---

### Task 12: `sklz remove` command

**Files:**
- Create: `src/cli/remove.rs`
- Modify: `src/cli/mod.rs`

- [ ] **Step 1: Implement remove command**

Create `src/cli/remove.rs`:
```rust
use anyhow::{Result, bail};
use std::io::{self, Write};

use crate::cli::output;
use crate::core::agents::{get_builtin_agents, validate_agent_names, is_universal_agent};
use crate::core::installer::{list_installed_skills, remove_skill};
use crate::core::lock::{read_global_lock, write_global_lock, global_lock_path};

pub fn run_remove(
    global: bool,
    agent_filter: &[String],
    skill_filter: &[String],
    yes: bool,
    all: bool,
) -> Result<()> {
    let effective_yes = yes || all;
    let effective_skill_filter: Vec<String> = if all {
        vec!["*".to_string()]
    } else {
        skill_filter.to_vec()
    };
    let effective_agent_filter: Vec<String> = if all {
        vec![] // all agents
    } else {
        agent_filter.to_vec()
    };

    // Validate agent names
    if !effective_agent_filter.is_empty() {
        let (_, invalid) = validate_agent_names(&effective_agent_filter);
        if !invalid.is_empty() {
            output::error(
                &format!("Invalid agents: {}", invalid.join(", ")),
                "",
            );
            std::process::exit(1);
        }
    }

    let all_agents = get_builtin_agents();
    let agents: Vec<_> = if effective_agent_filter.is_empty() {
        all_agents.iter().collect()
    } else {
        all_agents.iter()
            .filter(|a| effective_agent_filter.contains(&a.name.to_string()))
            .collect()
    };

    // Find skills to remove
    let mut to_remove: Vec<(String, std::path::PathBuf)> = Vec::new();

    for agent in &agents {
        let skills_dir = if global {
            match agent.global_skills_path() {
                Some(p) => p,
                None => continue,
            }
        } else {
            agent.project_skills_dir()
        };

        let installed = list_installed_skills(&skills_dir)?;
        for skill_path in installed {
            let name = skill_path.file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default();

            let matches = effective_skill_filter.is_empty()
                || effective_skill_filter.contains(&"*".to_string())
                || effective_skill_filter.contains(&name);

            if matches {
                to_remove.push((name, skill_path));
            }
        }
    }

    // Also check canonical .agents/skills/
    let canonical_base = if global {
        dirs::home_dir()
            .unwrap_or_else(|| std::path::PathBuf::from("~"))
            .join(".agents/skills")
    } else {
        std::path::PathBuf::from(".agents/skills")
    };

    if canonical_base.exists() {
        let installed = list_installed_skills(&canonical_base)?;
        for skill_path in installed {
            let name = skill_path.file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default();

            let matches = effective_skill_filter.is_empty()
                || effective_skill_filter.contains(&"*".to_string())
                || effective_skill_filter.contains(&name);

            if matches && !to_remove.iter().any(|(n, _)| n == &name) {
                to_remove.push((name, skill_path));
            }
        }
    }

    // Deduplicate by name
    to_remove.sort_by(|a, b| a.0.cmp(&b.0));
    to_remove.dedup_by(|a, b| a.0 == b.0);

    if to_remove.is_empty() {
        println!("No skills found to remove.");
        return Ok(());
    }

    // Show what will be removed
    println!("Skills to remove:");
    for (name, _) in &to_remove {
        println!("  {}{}{}", output::CYAN, name, output::RESET);
    }

    // Confirmation
    if !effective_yes {
        print!("\nProceed? [Y/n] ");
        io::stdout().flush()?;
        let mut input = String::new();
        io::stdin().read_line(&mut input)?;
        if input.trim().to_lowercase() == "n" {
            println!("Removal cancelled");
            return Ok(());
        }
    }

    // Remove skills
    let mut removed = 0;
    let mut failed = 0;

    for (name, path) in &to_remove {
        // Remove from all agent directories
        for agent in &agents {
            let skills_dir = if global {
                match agent.global_skills_path() {
                    Some(p) => p,
                    None => continue,
                }
            } else {
                agent.project_skills_dir()
            };

            let agent_skill = skills_dir.join(name);
            if agent_skill.exists() || agent_skill.is_symlink() {
                let _ = remove_skill(&skills_dir, name);
            }
        }

        // Remove from canonical
        let canonical = canonical_base.join(name);
        if canonical.exists() {
            match std::fs::remove_dir_all(&canonical) {
                Ok(()) => {}
                Err(e) => {
                    output::fail(&format!("{}: {}", name, e));
                    failed += 1;
                    continue;
                }
            }
        }

        removed += 1;
    }

    // Update lock file
    let mut lock = read_global_lock(&global_lock_path())?;
    for (name, _) in &to_remove {
        lock.skills.remove(name);
    }
    write_global_lock(&global_lock_path(), &lock)?;

    if removed > 0 {
        output::success(&format!("Successfully removed {} skill(s)", removed));
    }
    if failed > 0 {
        output::fail(&format!("Failed to remove {} skill(s)", failed));
    }

    Ok(())
}
```

- [ ] **Step 2: Wire into dispatch**

Add `pub mod remove;` and the match arm:
```rust
Command::Remove { global, agent, skill, yes, all } => {
    remove::run_remove(global, &agent, &skill, yes, all)
}
```

- [ ] **Step 3: Test manually**

Run: `cargo run -- remove -g -s test-skill -y`

- [ ] **Step 4: Commit**

```bash
git add src/cli/remove.rs src/cli/mod.rs
git commit -m "Add sklz remove command"
```

**TESTER CHECKPOINT:** Compare `npx skills remove` vs `sklz remove` output and filesystem state.

---

### Task 13: `sklz check` command

**Files:**
- Create: `src/core/providers/github.rs`
- Create: `src/cli/check.rs`
- Modify: `src/cli/mod.rs`

- [ ] **Step 1: Implement GitHub Trees API client**

Replace `src/core/providers/github.rs`:
```rust
use anyhow::{Result, bail};
use serde::Deserialize;

#[derive(Deserialize)]
struct TreeResponse {
    tree: Vec<TreeEntry>,
}

#[derive(Deserialize)]
struct TreeEntry {
    path: String,
    #[serde(rename = "type")]
    entry_type: String,
    sha: String,
}

/// Fetch the tree SHA for a specific folder in a GitHub repo.
/// Uses GitHub Trees API: GET /repos/{owner}/{repo}/git/trees/{branch}?recursive=1
pub async fn fetch_skill_folder_hash(
    owner: &str,
    repo: &str,
    branch: Option<&str>,
    skill_folder_path: &str,
) -> Result<String> {
    let client = reqwest::Client::new();
    let token = get_github_token();

    // Try main first, then master
    let branches = if let Some(b) = branch {
        vec![b.to_string()]
    } else {
        vec!["main".to_string(), "master".to_string()]
    };

    for branch_name in &branches {
        let url = format!(
            "https://api.github.com/repos/{}/{}/git/trees/{}?recursive=1",
            owner, repo, branch_name
        );

        let mut req = client.get(&url)
            .header("User-Agent", "sklz")
            .header("Accept", "application/vnd.github.v3+json");

        if let Some(ref t) = token {
            req = req.header("Authorization", format!("Bearer {}", t));
        }

        let resp = req.send().await?;

        if resp.status() == 404 {
            continue;
        }

        if !resp.status().is_success() {
            continue;
        }

        let tree_resp: TreeResponse = resp.json().await?;

        // Find the folder's tree SHA
        // The skill_folder_path might be like "skills/react-best-practices/SKILL.md"
        // We want the parent folder's SHA
        let folder_path = skill_folder_path
            .strip_suffix("/SKILL.md")
            .unwrap_or(skill_folder_path);

        for entry in &tree_resp.tree {
            if entry.path == folder_path && entry.entry_type == "tree" {
                return Ok(entry.sha.clone());
            }
        }

        bail!("Skill folder '{}' not found in repo tree", folder_path);
    }

    bail!("Could not access repository {}/{}", owner, repo)
}

/// Get GitHub token from environment or gh CLI.
pub fn get_github_token() -> Option<String> {
    std::env::var("GITHUB_TOKEN").ok()
        .or_else(|| std::env::var("GH_TOKEN").ok())
        .or_else(|| {
            std::process::Command::new("gh")
                .args(["auth", "token"])
                .output()
                .ok()
                .and_then(|o| {
                    if o.status.success() {
                        Some(String::from_utf8_lossy(&o.stdout).trim().to_string())
                    } else {
                        None
                    }
                })
        })
}
```

- [ ] **Step 2: Implement check command**

Create `src/cli/check.rs`:
```rust
use anyhow::Result;

use crate::cli::output;
use crate::core::lock::{read_global_lock, global_lock_path};
use crate::core::providers::github;

pub async fn run_check() -> Result<()> {
    println!("Checking for skill updates...");
    println!();

    let lock = read_global_lock(&global_lock_path())?;

    if lock.skills.is_empty() {
        println!("No skills tracked in lock file.");
        println!("Install skills with sklz add <package>");
        return Ok(());
    }

    // Categorize skills
    let mut checkable = Vec::new();
    let mut skipped = Vec::new();

    for (name, entry) in &lock.skills {
        if entry.source_type != "github" {
            skipped.push((name.clone(), entry.source.clone(), skip_reason(&entry.source_type)));
            continue;
        }
        if entry.skill_folder_hash.is_empty() {
            skipped.push((name.clone(), entry.source.clone(), "No version hash available".to_string()));
            continue;
        }
        if entry.skill_path.is_none() {
            skipped.push((name.clone(), entry.source.clone(), "No skill path recorded".to_string()));
            continue;
        }
        checkable.push((name.clone(), entry.clone()));
    }

    if checkable.is_empty() && !skipped.is_empty() {
        println!("{} skill(s) cannot be checked automatically:", skipped.len());
        for (name, source, reason) in &skipped {
            println!("  \u{2022} {} ({})", name, reason);
            println!("    To update: sklz add {} -g -y", source);
        }
        return Ok(());
    }

    println!("Checking {} skill(s) for updates...", checkable.len());
    println!();

    let mut updates_available = Vec::new();
    let mut errors = Vec::new();

    for (name, entry) in &checkable {
        let parts: Vec<&str> = entry.source.split('/').collect();
        if parts.len() != 2 {
            errors.push((name.clone(), entry.source.clone()));
            continue;
        }

        let owner = parts[0];
        let repo = parts[1];
        let skill_path = entry.skill_path.as_deref().unwrap_or("");

        match github::fetch_skill_folder_hash(
            owner,
            repo,
            entry.git_ref.as_deref(),
            skill_path,
        ).await {
            Ok(latest_hash) => {
                if latest_hash != entry.skill_folder_hash {
                    updates_available.push((name.clone(), entry.source.clone()));
                }
            }
            Err(_) => {
                errors.push((name.clone(), entry.source.clone()));
            }
        }
    }

    // Display results
    if updates_available.is_empty() && errors.is_empty() {
        output::success("All skills are up to date");
    }

    if !updates_available.is_empty() {
        println!("{} update(s) available:", updates_available.len());
        println!();
        for (name, source) in &updates_available {
            println!("  \u{2191} {}", name);
            println!("    source: {}", source);
            println!();
        }
        println!("Run sklz update to update all skills");
    }

    if !errors.is_empty() {
        println!();
        println!("Could not check {} skill(s) (may need reinstall)", errors.len());
        println!();
        for (name, source) in &errors {
            output::fail(name);
            println!("    source: {}", source);
        }
    }

    if !skipped.is_empty() {
        println!();
        println!("{} skill(s) cannot be checked automatically:", skipped.len());
        for (name, source, reason) in &skipped {
            println!("  \u{2022} {} ({})", name, reason);
            println!("    To update: sklz add {} -g -y", source);
        }
    }

    Ok(())
}

fn skip_reason(source_type: &str) -> String {
    match source_type {
        "local" => "Local path".to_string(),
        "git" => "Git URL (hash tracking not supported)".to_string(),
        "well-known" => "No version tracking".to_string(),
        _ => "No version tracking".to_string(),
    }
}
```

- [ ] **Step 3: Wire into dispatch**

Add `pub mod check;` and:
```rust
Command::Check => {
    check::run_check().await
}
```

Note: `dispatch` must be `async` (it already is from our scaffold).

- [ ] **Step 4: Commit**

```bash
git add src/core/providers/github.rs src/cli/check.rs src/cli/mod.rs
git commit -m "Add sklz check command with GitHub Trees API update detection"
```

---

### Task 14: `sklz update` command

**Files:**
- Create: `src/cli/update.rs`
- Modify: `src/cli/mod.rs`

- [ ] **Step 1: Implement update command**

Create `src/cli/update.rs`:
```rust
use anyhow::Result;

use crate::cli::{add, output};
use crate::core::lock::{read_global_lock, global_lock_path};
use crate::core::providers::github;

pub async fn run_update() -> Result<()> {
    println!("Checking for skill updates...");
    println!();

    let lock = read_global_lock(&global_lock_path())?;

    if lock.skills.is_empty() {
        println!("No skills tracked in lock file.");
        println!("Install skills with sklz add <package>");
        return Ok(());
    }

    // Find outdated skills (same logic as check)
    let mut outdated = Vec::new();

    for (name, entry) in &lock.skills {
        if entry.source_type != "github" || entry.skill_folder_hash.is_empty() || entry.skill_path.is_none() {
            continue;
        }

        let parts: Vec<&str> = entry.source.split('/').collect();
        if parts.len() != 2 {
            continue;
        }

        match github::fetch_skill_folder_hash(
            parts[0],
            parts[1],
            entry.git_ref.as_deref(),
            entry.skill_path.as_deref().unwrap_or(""),
        ).await {
            Ok(latest_hash) => {
                if latest_hash != entry.skill_folder_hash {
                    outdated.push((name.clone(), entry.clone()));
                }
            }
            Err(_) => {} // Skip errors silently during update
        }
    }

    if outdated.is_empty() {
        output::success("All skills are up to date");
        return Ok(());
    }

    println!("Updating {} skill(s)...", outdated.len());
    println!();

    for (name, entry) in &outdated {
        let source = if entry.git_ref.is_some() {
            format!("{}#{}", entry.source, entry.git_ref.as_deref().unwrap_or(""))
        } else {
            entry.source.clone()
        };

        let skill_filter = name.clone();

        println!("Updating {}...", name);

        let result = add::run_add(add::AddOptions {
            source,
            global: true,
            agent_filter: vec![],
            skill_filter: vec![skill_filter],
            list_only: false,
            yes: true,
            copy: false,
            all: false,
            full_depth: false,
            no_scan: false,
        });

        match result {
            Ok(()) => output::success(&format!("Updated {}", name)),
            Err(e) => output::fail(&format!("Failed to update {}: {}", name, e)),
        }
    }

    Ok(())
}
```

- [ ] **Step 2: Wire into dispatch**

Add `pub mod update;` and:
```rust
Command::Update => {
    update::run_update().await
}
```

- [ ] **Step 3: Commit**

```bash
git add src/cli/update.rs src/cli/mod.rs
git commit -m "Add sklz update command"
```

---

### Task 15: `sklz find` command

**Files:**
- Create: `src/cli/find.rs`
- Modify: `src/cli/mod.rs`

- [ ] **Step 1: Implement find command**

Create `src/cli/find.rs`:
```rust
use anyhow::Result;
use serde::Deserialize;

use crate::cli::output;

#[derive(Deserialize)]
struct SearchResponse {
    skills: Vec<SearchResult>,
}

#[derive(Deserialize)]
struct SearchResult {
    id: String,
    name: String,
    installs: u64,
    source: String,
}

const DEFAULT_API_URL: &str = "https://skills.sh/api";

fn api_base() -> String {
    std::env::var("SKILLS_API_URL").unwrap_or_else(|_| DEFAULT_API_URL.to_string())
}

pub async fn run_find(query: Option<&str>) -> Result<()> {
    output::print_banner();

    match query {
        Some(q) => search_and_display(q).await,
        None => {
            // Interactive mode - simple text-based for now
            interactive_search().await
        }
    }
}

async fn search_and_display(query: &str) -> Result<()> {
    let results = search_skills_sh(query).await?;

    if results.is_empty() {
        // Fall back to GitHub search
        let gh_results = search_github(query).await.unwrap_or_default();
        if gh_results.is_empty() {
            println!("No skills found for \"{}\"", query);
            return Ok(());
        }
        display_results(&gh_results);
        return Ok(());
    }

    println!("Install with sklz add <owner/repo@skill>");
    println!();
    display_results(&results);

    Ok(())
}

fn display_results(results: &[SearchResult]) {
    for result in results.iter().take(6) {
        let installs = output::format_installs(result.installs);
        println!(
            "{}{}{} {}{}{} {}{}{}",
            output::BOLD, result.source,
            if !result.id.is_empty() { format!("@{}", result.id) } else { String::new() },
            output::RESET,
            output::CYAN, installs, output::RESET,
            "", ""
        );
        println!(
            "{}\u{2514} https://skills.sh/{}{}",
            output::DIM, result.id, output::RESET
        );
        println!();
    }
}

async fn search_skills_sh(query: &str) -> Result<Vec<SearchResult>> {
    let client = reqwest::Client::new();
    let url = format!("{}/search?q={}&limit=10", api_base(), urlencoding_simple(query));

    let resp = client.get(&url)
        .header("User-Agent", "sklz")
        .send()
        .await?;

    if !resp.status().is_success() {
        return Ok(Vec::new());
    }

    let search_resp: SearchResponse = resp.json().await?;
    Ok(search_resp.skills)
}

async fn search_github(query: &str) -> Result<Vec<SearchResult>> {
    let client = reqwest::Client::new();
    let token = crate::core::providers::github::get_github_token();

    let url = format!(
        "https://api.github.com/search/code?q={}+filename:SKILL.md&per_page=6",
        urlencoding_simple(query)
    );

    let mut req = client.get(&url)
        .header("User-Agent", "sklz")
        .header("Accept", "application/vnd.github.v3+json");

    if let Some(ref t) = token {
        req = req.header("Authorization", format!("Bearer {}", t));
    }

    let resp = req.send().await?;
    if !resp.status().is_success() {
        return Ok(Vec::new());
    }

    let json: serde_json::Value = resp.json().await?;
    let items = json.get("items").and_then(|i| i.as_array()).cloned().unwrap_or_default();

    let results: Vec<SearchResult> = items.iter().filter_map(|item| {
        let repo = item.get("repository")?;
        let full_name = repo.get("full_name")?.as_str()?;
        Some(SearchResult {
            id: item.get("name")?.as_str()?.replace("SKILL.md", "").trim_end_matches('/').to_string(),
            name: full_name.to_string(),
            installs: 0,
            source: full_name.to_string(),
        })
    }).collect();

    Ok(results)
}

async fn interactive_search() -> Result<()> {
    println!("Interactive search mode is not yet available in this version.");
    println!("Use: sklz find <query>");
    println!();
    println!("Example: sklz find react");
    Ok(())
}

/// Simple URL encoding for query strings.
fn urlencoding_simple(s: &str) -> String {
    s.replace(' ', "+")
        .replace('&', "%26")
        .replace('=', "%3D")
        .replace('#', "%23")
}
```

- [ ] **Step 2: Wire into dispatch**

Add `pub mod find;` and:
```rust
Command::Find { query } => {
    find::run_find(query.as_deref()).await
}
```

- [ ] **Step 3: Commit**

```bash
git add src/cli/find.rs src/cli/mod.rs
git commit -m "Add sklz find command with skills.sh and GitHub search"
```

---

### Task 16: `sklz install` (lock file restore) and `sklz scan` commands

**Files:**
- Create: `src/cli/install.rs`
- Create: `src/cli/scan.rs`
- Create: `src/core/security.rs`
- Modify: `src/cli/mod.rs`

- [ ] **Step 1: Implement security scanning**

Replace `src/core/security.rs`:
```rust
use anyhow::Result;
use std::path::Path;
use regex::Regex;

use crate::core::types::{ScanResult, ScanCheck};
use crate::core::frontmatter::parse_frontmatter;

/// Run a full security scan on a skill directory.
pub fn scan_skill(skill_dir: &Path) -> Result<ScanResult> {
    let skill_md = skill_dir.join("SKILL.md");
    let skill_name = skill_dir.file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "unknown".to_string());

    let mut checks = Vec::new();
    let mut warnings = Vec::new();
    let mut errors = Vec::new();

    // Layer 1: Frontmatter validation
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

    // Layer 1: Prompt injection detection
    let injection_patterns = [
        (r"(?i)ignore\s+(all\s+)?previous\s+instructions", "Instructions to ignore previous instructions"),
        (r"(?i)ignore\s+(all\s+)?above\s+instructions", "Instructions to ignore above instructions"),
        (r"(?i)you\s+are\s+now\s+a\s+different", "Attempt to redefine agent identity"),
        (r"(?i)system\s*:\s*you\s+are", "Attempt to inject system prompt"),
        (r"(?i)forget\s+(all\s+)?your\s+(previous\s+)?instructions", "Instructions to forget instructions"),
        (r"<!--.*(?:ignore|override|system).*-->", "Suspicious HTML comment"),
    ];

    let mut injection_found = false;
    for (pattern, desc) in &injection_patterns {
        let re = Regex::new(pattern).unwrap();
        if re.is_match(&content) {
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

    // Layer 1: Script analysis
    let scripts_dir = skill_dir.join("scripts");
    if scripts_dir.exists() {
        let script_issues = scan_scripts(&scripts_dir)?;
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

    // Check for data exfiltration in SKILL.md body
    let exfil_patterns = [
        (r"curl\s+.*\$", "curl with variable expansion"),
        (r"wget\s+.*\$", "wget with variable expansion"),
        (r"curl\s+-[^s]*d\s", "curl POST with data"),
    ];

    for (pattern, desc) in &exfil_patterns {
        let re = Regex::new(pattern).unwrap();
        if re.is_match(&content) {
            warnings.push(format!("Potential data exfiltration: {}", desc));
        }
    }

    let passed = errors.is_empty();

    Ok(ScanResult {
        skill_name,
        passed,
        warnings,
        errors,
        checks,
    })
}

fn scan_scripts(scripts_dir: &Path) -> Result<Vec<String>> {
    let mut issues = Vec::new();

    let dangerous_patterns = [
        (r"rm\s+-rf\s+/", "rm -rf on root path"),
        (r"sudo\s+", "Uses sudo"),
        (r"chmod\s+777", "chmod 777"),
        (r"eval\s*\(", "eval() call"),
        (r"base64\s+-d", "base64 decoding"),
        (r"\$\{.*PASSWORD.*\}", "References PASSWORD env var"),
        (r"\$\{.*SECRET.*\}", "References SECRET env var"),
        (r"\$\{.*TOKEN.*\}", "References TOKEN env var"),
        (r"\$\{.*KEY.*\}", "References KEY env var"),
    ];

    let url_pattern = Regex::new(r"https?://[^\s\"']+").unwrap();

    for entry in std::fs::read_dir(scripts_dir)? {
        let entry = entry?;
        let path = entry.path();
        if !path.is_file() {
            continue;
        }

        let content = match std::fs::read_to_string(&path) {
            Ok(c) => c,
            Err(_) => continue, // Skip binary files
        };

        let filename = path.file_name().unwrap_or_default().to_string_lossy();

        for (pattern, desc) in &dangerous_patterns {
            let re = Regex::new(pattern).unwrap();
            if re.is_match(&content) {
                issues.push(format!("Script {} - {}", filename, desc));
            }
        }

        // Flag external URLs
        for url_match in url_pattern.find_iter(&content) {
            let url = url_match.as_str();
            // Allow common safe domains
            if !url.contains("github.com") && !url.contains("npmjs.com")
                && !url.contains("pypi.org") && !url.contains("crates.io")
            {
                issues.push(format!(
                    "Script {} calls external URL: {}",
                    filename, url
                ));
            }
        }
    }

    Ok(issues)
}
```

- [ ] **Step 2: Implement scan command**

Create `src/cli/scan.rs`:
```rust
use anyhow::Result;
use std::path::PathBuf;

use crate::cli::output;
use crate::core::security::scan_skill;

pub fn run_scan(path: Option<&str>) -> Result<()> {
    let skill_dir = match path {
        Some(p) => PathBuf::from(p),
        None => std::env::current_dir()?,
    };

    if !skill_dir.join("SKILL.md").exists() {
        anyhow::bail!("No SKILL.md found at {}", skill_dir.display());
    }

    let result = scan_skill(&skill_dir)?;

    println!("Scanning skill: {}", result.skill_name);

    for check in &result.checks {
        if check.passed {
            println!("  {}[PASS]{} {}", output::GREEN, output::RESET, check.message);
        } else {
            println!("  {}[FAIL]{} {}", output::RED, output::RESET, check.message);
        }
    }

    for warning in &result.warnings {
        println!("  {}[WARN]{} {}", output::YELLOW, output::RESET, warning);
    }

    for error in &result.errors {
        println!("  {}[FAIL]{} {}", output::RED, output::RESET, error);
    }

    println!();
    if result.passed {
        let warn_count = result.warnings.len();
        if warn_count > 0 {
            println!("  Result: {}PASS{} ({} warning{})",
                output::GREEN, output::RESET,
                warn_count, if warn_count == 1 { "" } else { "s" });
        } else {
            println!("  Result: {}PASS{}", output::GREEN, output::RESET);
        }
    } else {
        println!("  Result: {}FAIL{} ({} error{})",
            output::RED, output::RESET,
            result.errors.len(), if result.errors.len() == 1 { "" } else { "s" });
    }

    Ok(())
}
```

- [ ] **Step 3: Implement install (lock file restore) command**

Create `src/cli/install.rs`:
```rust
use anyhow::Result;

use crate::cli::{add, output};
use crate::core::lock::read_local_lock;

pub fn run_install_from_lock(global: bool, agent_filter: &[String], yes: bool) -> Result<()> {
    let lock_path = std::path::PathBuf::from("skills-lock.json");

    if !lock_path.exists() {
        anyhow::bail!("No skills-lock.json found. Nothing to restore.");
    }

    let lock = read_local_lock(&lock_path)?;

    if lock.skills.is_empty() {
        println!("skills-lock.json is empty. Nothing to restore.");
        return Ok(());
    }

    println!("Restoring {} skill(s) from skills-lock.json...", lock.skills.len());
    println!();

    for (name, entry) in &lock.skills {
        let source = if let Some(ref r) = entry.git_ref {
            format!("{}#{}", entry.source, r)
        } else {
            entry.source.clone()
        };

        println!("Restoring {}...", name);

        let result = add::run_add(add::AddOptions {
            source,
            global,
            agent_filter: agent_filter.to_vec(),
            skill_filter: vec![name.clone()],
            list_only: false,
            yes: true,
            copy: false,
            all: false,
            full_depth: false,
            no_scan: true,
        });

        match result {
            Ok(()) => output::success(&format!("Restored {}", name)),
            Err(e) => output::fail(&format!("Failed to restore {}: {}", name, e)),
        }
    }

    Ok(())
}
```

- [ ] **Step 4: Wire all into dispatch**

Add to `src/cli/mod.rs`:
```rust
pub mod scan;
pub mod install;
```

And the match arms:
```rust
Command::Scan { path } => {
    scan::run_scan(path.as_deref())
}
Command::Install { source: None, global, agent, yes } => {
    install::run_install_from_lock(global, &agent, yes)
}
```

- [ ] **Step 5: Commit**

```bash
git add src/core/security.rs src/cli/scan.rs src/cli/install.rs src/cli/mod.rs
git commit -m "Add sklz scan, install commands and security scanning"
```

---

### Task 17: Complete CLI dispatch and remaining stubs

**Files:**
- Modify: `src/cli/mod.rs`
- Create: `src/core/providers/mod.rs`
- Create: `src/core/providers/wellknown.rs`
- Create: `src/core/providers/gitlab.rs`
- Create: `src/core/plugin_manifest.rs`

- [ ] **Step 1: Implement provider registry**

Replace `src/core/providers/mod.rs`:
```rust
pub mod github;
pub mod gitlab;
pub mod wellknown;
```

Replace `src/core/providers/gitlab.rs`:
```rust
// GitLab provider - uses same git clone mechanism as GitHub.
// GitLab-specific API integration (MR-based updates) is future work.
// For now, GitLab sources are handled via standard git clone in git.rs.
```

Replace `src/core/providers/wellknown.rs`:
```rust
use anyhow::{Result, bail};
use serde::Deserialize;

#[derive(Deserialize)]
struct WellKnownIndex {
    skills: Vec<WellKnownSkill>,
}

#[derive(Deserialize)]
pub struct WellKnownSkill {
    pub name: String,
    pub description: Option<String>,
    pub files: Vec<String>,
}

/// Discover skills from a well-known endpoint.
/// Tries /.well-known/agent-skills/index.json first, then /.well-known/skills/index.json.
pub async fn discover_wellknown(base_url: &str) -> Result<Vec<WellKnownSkill>> {
    let client = reqwest::Client::new();
    let base = base_url.trim_end_matches('/');

    // Try preferred path first
    let preferred = format!("{}/.well-known/agent-skills/index.json", base);
    let legacy = format!("{}/.well-known/skills/index.json", base);

    for url in &[preferred, legacy] {
        let resp = client.get(url)
            .header("User-Agent", "sklz")
            .send()
            .await;

        if let Ok(resp) = resp {
            if resp.status().is_success() {
                let index: WellKnownIndex = resp.json().await?;
                return Ok(index.skills);
            }
        }
    }

    bail!(
        "No skills found at this URL. Make sure the server has a \
         /.well-known/agent-skills/index.json or /.well-known/skills/index.json file."
    );
}

/// Fetch a single skill's files from a well-known endpoint.
pub async fn fetch_wellknown_skill(
    base_url: &str,
    skill: &WellKnownSkill,
    target_dir: &std::path::Path,
) -> Result<()> {
    let client = reqwest::Client::new();
    let base = base_url.trim_end_matches('/');

    std::fs::create_dir_all(target_dir)?;

    // Try preferred path first, then legacy
    let paths = [
        format!("{}/.well-known/agent-skills/{}", base, skill.name),
        format!("{}/.well-known/skills/{}", base, skill.name),
    ];

    for file_name in &skill.files {
        let mut fetched = false;
        for base_path in &paths {
            let url = format!("{}/{}", base_path, file_name);
            let resp = client.get(&url)
                .header("User-Agent", "sklz")
                .send()
                .await;

            if let Ok(resp) = resp {
                if resp.status().is_success() {
                    let content = resp.bytes().await?;
                    let file_path = target_dir.join(file_name);
                    if let Some(parent) = file_path.parent() {
                        std::fs::create_dir_all(parent)?;
                    }
                    std::fs::write(&file_path, &content)?;
                    fetched = true;
                    break;
                }
            }
        }
        if !fetched {
            anyhow::bail!("Failed to fetch file '{}' for skill '{}'", file_name, skill.name);
        }
    }

    Ok(())
}
```

- [ ] **Step 2: Implement plugin manifest parsing**

Replace `src/core/plugin_manifest.rs`:
```rust
use anyhow::Result;
use serde::Deserialize;
use std::path::{Path, PathBuf};

#[derive(Deserialize)]
struct MarketplaceManifest {
    metadata: Option<MarketplaceMetadata>,
    plugins: Vec<PluginEntry>,
}

#[derive(Deserialize)]
struct MarketplaceMetadata {
    #[serde(rename = "pluginRoot")]
    plugin_root: Option<String>,
}

#[derive(Deserialize)]
struct PluginEntry {
    name: String,
    source: String,
    skills: Option<Vec<String>>,
}

/// Discover skill paths from Claude Code plugin manifests.
/// Checks .claude-plugin/marketplace.json and .claude-plugin/plugin.json.
pub fn discover_plugin_skill_paths(project_root: &Path) -> Result<Vec<PathBuf>> {
    let mut paths = Vec::new();

    let marketplace = project_root.join(".claude-plugin/marketplace.json");
    if marketplace.exists() {
        let content = std::fs::read_to_string(&marketplace)?;
        if let Ok(manifest) = serde_json::from_str::<MarketplaceManifest>(&content) {
            let plugin_root = manifest.metadata
                .as_ref()
                .and_then(|m| m.plugin_root.as_deref())
                .unwrap_or(".");

            for plugin in &manifest.plugins {
                if let Some(ref skills) = plugin.skills {
                    for skill_path in skills {
                        let full = project_root.join(plugin_root).join(&plugin.source).join(skill_path);
                        if full.exists() {
                            paths.push(full);
                        }
                    }
                }
            }
        }
    }

    let plugin_json = project_root.join(".claude-plugin/plugin.json");
    if plugin_json.exists() {
        let content = std::fs::read_to_string(&plugin_json)?;
        if let Ok(manifest) = serde_json::from_str::<MarketplaceManifest>(&content) {
            let plugin_root = manifest.metadata
                .as_ref()
                .and_then(|m| m.plugin_root.as_deref())
                .unwrap_or(".");

            for plugin in &manifest.plugins {
                if let Some(ref skills) = plugin.skills {
                    for skill_path in skills {
                        let full = project_root.join(plugin_root).join(&plugin.source).join(skill_path);
                        if full.exists() {
                            paths.push(full);
                        }
                    }
                }
            }
        }
    }

    Ok(paths)
}
```

- [ ] **Step 3: Complete the dispatch function**

Ensure `src/cli/mod.rs` has all modules declared and dispatch handles every command variant. The complete dispatch function should handle all arms without any `todo!()` calls remaining.

- [ ] **Step 4: Verify everything compiles**

Run: `cargo build`
Expected: Clean build with no errors.

- [ ] **Step 5: Commit**

```bash
git add src/core/providers/ src/core/plugin_manifest.rs src/cli/mod.rs
git commit -m "Complete CLI dispatch, providers, and plugin manifest support"
```

**TESTER CHECKPOINT:** Full comparison of all CLI commands between `npx skills` and `sklz`. Test: init, add, list, remove, check. Compare output, lock files, filesystem state.

---

## Phase 3: TUI

### Task 18: TUI scaffold (App, sidebar, theme, event loop)

**Files:**
- Create: `src/tui/mod.rs`
- Create: `src/tui/app.rs`
- Create: `src/tui/sidebar.rs`
- Create: `src/tui/theme.rs`
- Create: `src/tui/help.rs`
- Create: `src/tui/command_palette.rs`
- Create: `src/tui/status_bar.rs`
- Create: `src/tui/views/mod.rs`

- [ ] **Step 1: Implement theme**

Create `src/tui/theme.rs`:
```rust
use ratatui::style::Color;

// GitHub Dark theme (same as slmrs)
pub const BG: Color = Color::Rgb(13, 17, 23);
pub const FG: Color = Color::Rgb(201, 209, 217);
pub const FG_BRIGHT: Color = Color::Rgb(240, 246, 252);
pub const BORDER: Color = Color::Rgb(48, 54, 65);
pub const SURFACE: Color = Color::Rgb(22, 27, 34);
pub const SELECTION: Color = Color::Rgb(31, 111, 235);
pub const MUTED: Color = Color::Rgb(139, 148, 158);
pub const BLUE: Color = Color::Rgb(88, 166, 255);
pub const GREEN: Color = Color::Rgb(63, 185, 80);
pub const ORANGE: Color = Color::Rgb(240, 136, 62);
pub const RED: Color = Color::Rgb(248, 81, 73);
pub const PURPLE: Color = Color::Rgb(188, 140, 255);
pub const CYAN: Color = Color::Rgb(121, 192, 255);
```

- [ ] **Step 2: Implement sidebar**

Create `src/tui/sidebar.rs` following the slmrs pattern with collapsible sections:

```rust
use ratatui::prelude::*;
use ratatui::widgets::{Block, Borders, List, ListItem, ListState};
use crate::tui::theme;

pub struct Sidebar {
    pub sections: Vec<SidebarSection>,
    pub flat_items: Vec<FlatItem>,
    pub state: ListState,
}

pub struct SidebarSection {
    pub name: String,
    pub items: Vec<SidebarItem>,
    pub expanded: bool,
}

pub struct SidebarItem {
    pub name: String,
    pub view: super::views::ActiveView,
}

#[derive(Clone)]
pub enum FlatItem {
    Section(usize),
    Item(usize, usize),
}

impl Sidebar {
    pub fn new() -> Self {
        let sections = vec![
            SidebarSection {
                name: "Skills".to_string(),
                expanded: true,
                items: vec![
                    SidebarItem { name: "Installed".to_string(), view: super::views::ActiveView::Installed },
                    SidebarItem { name: "Add / Search".to_string(), view: super::views::ActiveView::AddSearch },
                    SidebarItem { name: "Updates".to_string(), view: super::views::ActiveView::Updates },
                ],
            },
            SidebarSection {
                name: "System".to_string(),
                expanded: true,
                items: vec![
                    SidebarItem { name: "Security".to_string(), view: super::views::ActiveView::Security },
                    SidebarItem { name: "Agents".to_string(), view: super::views::ActiveView::Agents },
                ],
            },
        ];

        let mut sidebar = Self {
            sections,
            flat_items: Vec::new(),
            state: ListState::default(),
        };
        sidebar.rebuild_flat();
        sidebar.state.select(Some(1)); // Select first item (Installed)
        sidebar
    }

    pub fn rebuild_flat(&mut self) {
        self.flat_items.clear();
        for (si, section) in self.sections.iter().enumerate() {
            self.flat_items.push(FlatItem::Section(si));
            if section.expanded {
                for (ii, _) in section.items.iter().enumerate() {
                    self.flat_items.push(FlatItem::Item(si, ii));
                }
            }
        }
    }

    pub fn selected_view(&self) -> Option<super::views::ActiveView> {
        let idx = self.state.selected()?;
        match &self.flat_items.get(idx)? {
            FlatItem::Item(si, ii) => Some(self.sections[*si].items[*ii].view.clone()),
            FlatItem::Section(_) => None,
        }
    }

    pub fn toggle_section(&mut self) {
        if let Some(idx) = self.state.selected() {
            if let Some(FlatItem::Section(si)) = self.flat_items.get(idx) {
                self.sections[*si].expanded = !self.sections[*si].expanded;
                self.rebuild_flat();
            }
        }
    }

    pub fn next(&mut self) {
        let len = self.flat_items.len();
        if len == 0 { return; }
        let i = self.state.selected().map(|i| (i + 1) % len).unwrap_or(0);
        self.state.select(Some(i));
    }

    pub fn prev(&mut self) {
        let len = self.flat_items.len();
        if len == 0 { return; }
        let i = self.state.selected().map(|i| (i + len - 1) % len).unwrap_or(0);
        self.state.select(Some(i));
    }

    pub fn render(&mut self, frame: &mut Frame, area: Rect) {
        let items: Vec<ListItem> = self.flat_items.iter().map(|fi| {
            match fi {
                FlatItem::Section(si) => {
                    let s = &self.sections[*si];
                    let arrow = if s.expanded { "v" } else { ">" };
                    ListItem::new(format!("{} {}", arrow, s.name))
                        .style(Style::default().fg(theme::FG_BRIGHT).bold())
                }
                FlatItem::Item(si, ii) => {
                    ListItem::new(format!("    {}", self.sections[*si].items[*ii].name))
                        .style(Style::default().fg(theme::FG))
                }
            }
        }).collect();

        let list = List::new(items)
            .block(Block::default().borders(Borders::RIGHT).border_style(Style::default().fg(theme::BORDER)))
            .highlight_style(Style::default().bg(theme::SELECTION).fg(theme::FG_BRIGHT));

        frame.render_stateful_widget(list, area, &mut self.state);
    }
}
```

- [ ] **Step 3: Create view stubs**

Create `src/tui/views/mod.rs`:
```rust
pub mod installed;
pub mod add;
pub mod updates;
pub mod security;
pub mod agents;

#[derive(Debug, Clone, PartialEq)]
pub enum ActiveView {
    Installed,
    AddSearch,
    Updates,
    Security,
    Agents,
}
```

Create minimal stubs for each view (`installed.rs`, `add.rs`, `updates.rs`, `security.rs`, `agents.rs`) with a basic struct and render method:

```rust
// Example: src/tui/views/installed.rs
use ratatui::prelude::*;
use ratatui::widgets::{Block, Borders, Paragraph};
use crate::tui::theme;

pub struct InstalledView {
    // TODO: skill list, list_state, detail pane
}

impl InstalledView {
    pub fn new() -> Self {
        Self {}
    }

    pub fn render(&mut self, frame: &mut Frame, area: Rect) {
        let block = Block::default()
            .title(" Installed Skills ")
            .borders(Borders::ALL)
            .border_style(Style::default().fg(theme::BORDER));
        let text = Paragraph::new("No skills loaded yet. Press 'R' to refresh.")
            .style(Style::default().fg(theme::MUTED))
            .block(block);
        frame.render_widget(text, area);
    }

    pub fn handle_key(&mut self, _key: crossterm::event::KeyCode) {}
}
```

Repeat the same pattern for `add.rs`, `updates.rs`, `security.rs`, `agents.rs` with appropriate titles.

- [ ] **Step 4: Implement App struct and event loop**

Create `src/tui/app.rs`:
```rust
use crossterm::event::{self, Event, KeyCode, KeyEventKind};
use ratatui::prelude::*;
use ratatui::widgets::{Block, Borders, Paragraph};
use std::time::Duration;

use crate::tui::sidebar::Sidebar;
use crate::tui::theme;
use crate::tui::views::{self, ActiveView};
use crate::tui::views::installed::InstalledView;
use crate::tui::views::add::AddSearchView;
use crate::tui::views::updates::UpdatesView;
use crate::tui::views::security::SecurityView;
use crate::tui::views::agents::AgentsView;

pub struct App {
    pub sidebar: Sidebar,
    pub sidebar_focused: bool,
    pub active_view: ActiveView,
    pub should_quit: bool,

    // Views
    pub installed_view: InstalledView,
    pub add_view: AddSearchView,
    pub updates_view: UpdatesView,
    pub security_view: SecurityView,
    pub agents_view: AgentsView,
}

impl App {
    pub fn new() -> Self {
        Self {
            sidebar: Sidebar::new(),
            sidebar_focused: true,
            active_view: ActiveView::Installed,
            should_quit: false,

            installed_view: InstalledView::new(),
            add_view: AddSearchView::new(),
            updates_view: UpdatesView::new(),
            security_view: SecurityView::new(),
            agents_view: AgentsView::new(),
        }
    }

    pub async fn run(&mut self, terminal: &mut ratatui::DefaultTerminal) -> anyhow::Result<()> {
        while !self.should_quit {
            terminal.draw(|frame| self.render(frame))?;

            if event::poll(Duration::from_millis(50))? {
                if let Event::Key(key) = event::read()? {
                    if key.kind == KeyEventKind::Press {
                        self.handle_key(key.code);
                    }
                }
            }
        }
        Ok(())
    }

    fn render(&mut self, frame: &mut Frame) {
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(1),  // Header
                Constraint::Min(0),    // Body
                Constraint::Length(1),  // Status bar
            ])
            .split(frame.area());

        // Header
        let header = Paragraph::new(" sklz - Agent Skills Manager")
            .style(Style::default().fg(theme::FG_BRIGHT).bg(theme::SURFACE).bold());
        frame.render_widget(header, chunks[0]);

        // Body: sidebar + main
        let body = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([
                Constraint::Length(22), // Sidebar
                Constraint::Min(0),    // Main content
            ])
            .split(chunks[1]);

        self.sidebar.render(frame, body[0]);

        // Main content - dispatch to active view
        match self.active_view {
            ActiveView::Installed => self.installed_view.render(frame, body[1]),
            ActiveView::AddSearch => self.add_view.render(frame, body[1]),
            ActiveView::Updates => self.updates_view.render(frame, body[1]),
            ActiveView::Security => self.security_view.render(frame, body[1]),
            ActiveView::Agents => self.agents_view.render(frame, body[1]),
        }

        // Status bar
        let status = Paragraph::new(" Press ? for help | q to quit")
            .style(Style::default().fg(theme::MUTED).bg(theme::SURFACE));
        frame.render_widget(status, chunks[2]);
    }

    fn handle_key(&mut self, key: KeyCode) {
        match key {
            KeyCode::Char('q') => self.should_quit = true,
            KeyCode::Tab => self.sidebar_focused = !self.sidebar_focused,
            _ => {
                if self.sidebar_focused {
                    match key {
                        KeyCode::Char('j') | KeyCode::Down => self.sidebar.next(),
                        KeyCode::Char('k') | KeyCode::Up => self.sidebar.prev(),
                        KeyCode::Enter => {
                            if let Some(view) = self.sidebar.selected_view() {
                                self.active_view = view;
                                self.sidebar_focused = false;
                            } else {
                                self.sidebar.toggle_section();
                            }
                        }
                        _ => {}
                    }
                } else {
                    // Delegate to active view
                    match self.active_view {
                        ActiveView::Installed => self.installed_view.handle_key(key),
                        ActiveView::AddSearch => self.add_view.handle_key(key),
                        ActiveView::Updates => self.updates_view.handle_key(key),
                        ActiveView::Security => self.security_view.handle_key(key),
                        ActiveView::Agents => self.agents_view.handle_key(key),
                    }
                }
            }
        }
    }
}
```

- [ ] **Step 5: Update TUI entry point**

Replace `src/tui/mod.rs`:
```rust
pub mod app;
pub mod sidebar;
pub mod theme;
pub mod views;

pub async fn run() -> anyhow::Result<()> {
    let mut terminal = ratatui::init();
    let mut app = app::App::new();
    let result = app.run(&mut terminal).await;
    ratatui::restore();
    result
}
```

- [ ] **Step 6: Verify it compiles and runs**

Run: `cargo build`
Run: `cargo run` (should launch TUI with sidebar and stub views)

- [ ] **Step 7: Commit**

```bash
git add src/tui/
git commit -m "Add TUI scaffold with sidebar, views, and event loop"
```

---

### Task 19: TUI Installed view (list + detail pane)

**Files:**
- Replace: `src/tui/views/installed.rs`
- Create: `src/tui/widgets/mod.rs`
- Create: `src/tui/widgets/skill_detail.rs`

- [ ] **Step 1: Implement skill detail widget**

Create `src/tui/widgets/mod.rs`:
```rust
pub mod skill_detail;
```

Create `src/tui/widgets/skill_detail.rs`:
```rust
use ratatui::prelude::*;
use ratatui::widgets::{Block, Borders, Paragraph, Wrap};
use crate::tui::theme;

pub struct SkillDetailData {
    pub name: String,
    pub description: String,
    pub source: String,
    pub version: String,
    pub installed_at: String,
    pub updated_at: String,
    pub agents: Vec<String>,
    pub scan_status: String,
}

pub fn render_skill_detail(frame: &mut Frame, area: Rect, data: &SkillDetailData) {
    let block = Block::default()
        .title(format!(" {} ", data.name))
        .borders(Borders::ALL)
        .border_style(Style::default().fg(theme::BORDER));

    let lines = vec![
        Line::from(vec![
            Span::styled("Source: ", Style::default().fg(theme::MUTED)),
            Span::styled(&data.source, Style::default().fg(theme::CYAN)),
        ]),
        Line::from(vec![
            Span::styled("Version: ", Style::default().fg(theme::MUTED)),
            Span::styled(&data.version, Style::default().fg(theme::FG)),
        ]),
        Line::from(vec![
            Span::styled("Installed: ", Style::default().fg(theme::MUTED)),
            Span::styled(&data.installed_at, Style::default().fg(theme::FG)),
        ]),
        Line::from(vec![
            Span::styled("Updated: ", Style::default().fg(theme::MUTED)),
            Span::styled(&data.updated_at, Style::default().fg(theme::FG)),
        ]),
        Line::from(vec![
            Span::styled("Agents: ", Style::default().fg(theme::MUTED)),
            Span::styled(data.agents.join(", "), Style::default().fg(theme::FG)),
        ]),
        Line::from(vec![
            Span::styled("Security: ", Style::default().fg(theme::MUTED)),
            Span::styled(&data.scan_status, Style::default().fg(
                if data.scan_status.starts_with("PASS") { theme::GREEN } else { theme::RED }
            )),
        ]),
        Line::from(""),
        Line::from(Span::styled(&data.description, Style::default().fg(theme::FG))),
        Line::from(""),
        Line::from(Span::styled(
            "[d]elete  [u]pdate  [s]can  [Enter]view",
            Style::default().fg(theme::MUTED),
        )),
    ];

    let paragraph = Paragraph::new(lines)
        .block(block)
        .wrap(Wrap { trim: false });

    frame.render_widget(paragraph, area);
}
```

- [ ] **Step 2: Implement full Installed view**

Replace `src/tui/views/installed.rs` with a full list+detail implementation that reads installed skills from disk, displays them in a list with ListState, and shows detail pane for the selected skill. Follow the slmrs RecentView pattern: 50/50 horizontal split, j/k navigation, d for delete, R for refresh.

The implementation should:
- Load skills from `.agents/skills/` and `~/.agents/skills/` on view entry
- Parse each skill's SKILL.md for metadata
- Read lock file for source/version/dates
- Display list on left, detail on right
- Support d (delete), u (update), s (scan), R (refresh)

- [ ] **Step 3: Verify TUI shows installed skills**

Run: `cargo run`
Navigate to Installed view, verify skills appear.

- [ ] **Step 4: Commit**

```bash
git add src/tui/views/installed.rs src/tui/widgets/
git commit -m "Add TUI Installed view with skill list and detail pane"
```

---

### Task 20: TUI remaining views (Add/Search, Updates, Security, Agents)

**Files:**
- Replace: `src/tui/views/add.rs`
- Replace: `src/tui/views/updates.rs`
- Replace: `src/tui/views/security.rs`
- Replace: `src/tui/views/agents.rs`

- [ ] **Step 1: Implement Add/Search view**

Replace `src/tui/views/add.rs` with a search input + results list. Uses `i` to toggle input focus, types query, hits Enter to search skills.sh API, displays results in a list, Enter on a result triggers installation. Follow the slmrs RecallView pattern for input handling.

- [ ] **Step 2: Implement Updates view**

Replace `src/tui/views/updates.rs` with a list of outdated skills (loaded by calling check logic from core). Shows skill name, source, current hash vs latest. `u` to update selected, `U` to update all. `R` to refresh.

- [ ] **Step 3: Implement Security view**

Replace `src/tui/views/security.rs` with scan results per skill. Lists all installed skills with their last scan status. `s` to re-scan selected. Shows check details (PASS/FAIL/WARN) in detail pane.

- [ ] **Step 4: Implement Agents view**

Replace `src/tui/views/agents.rs` with a list of all detected agents, their skills directories, and which skills are installed for each. Read-only informational view.

- [ ] **Step 5: Add help overlay and command palette**

Create `src/tui/help.rs` and `src/tui/command_palette.rs` following slmrs patterns. Wire `?` for help and `/` for command palette in App::handle_key.

- [ ] **Step 6: Verify full TUI**

Run: `cargo run`
Test all views, navigation, keybindings.

- [ ] **Step 7: Commit**

```bash
git add src/tui/
git commit -m "Complete TUI with all views, help overlay, and command palette"
```

---

## Phase 4: Polish & Testing

### Task 21: Integration testing setup

**Files:**
- Create: `tests/integration_compare.sh` (or Rust integration test)

- [ ] **Step 1: Create test harness script**

Create a shell script that:
1. Creates `/tmp/sklz-test/` directory structure
2. Runs `npx skills init test-skill` in one dir, `sklz init test-skill` in another
3. Compares generated files
4. Runs `npx skills add anthropics/skills -y -g` in one env, `sklz add anthropics/skills -y -g` in another
5. Compares lock files, filesystem trees, and output
6. Runs `npx skills list -g --json` vs `sklz list -g --json` and diffs
7. Reports pass/fail per command

- [ ] **Step 2: Run comparison tests**

Execute the test harness. Fix any discrepancies found.

- [ ] **Step 3: Commit**

```bash
git add tests/
git commit -m "Add integration comparison tests against npx skills"
```

---

### Task 22: Final polish

- [ ] **Step 1: Ensure `sklz` with no args shows banner (non-tty) or TUI (tty)**
- [ ] **Step 2: Ensure `sklz --version` and `sklz --help` work**
- [ ] **Step 3: Ensure all error messages match the spec'd formats**
- [ ] **Step 4: Run `cargo clippy` and fix warnings**
- [ ] **Step 5: Run `cargo test` and ensure all tests pass**
- [ ] **Step 6: Final commit**

```bash
git add -A
git commit -m "Final polish: clippy fixes, help text, version output"
```
