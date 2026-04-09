# Claude Code Multi-Profile Detection Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Dynamically discover multiple Claude Code config directories (`~/.claude*`) and treat each as a separate agent target, with `.claude-shared` as the default.

**Architecture:** Convert `AgentConfig` from `&'static str` to `String` fields. Replace the single static `claude-code` agent entry with a `discover_claude_profiles()` function that scans `~/` at runtime. Add `dialoguer` for interactive agent selection when no `--agent` flag is provided. A new `get_all_agents()` function merges static agents with discovered Claude profiles.

**Tech Stack:** Rust, dialoguer (new dependency for interactive multi-select)

---

### Task 1: Add dialoguer dependency

**Files:**
- Modify: `Cargo.toml:19-20`

- [ ] **Step 1: Add dialoguer to Cargo.toml**

In the `[dependencies]` section under `# CLI`, add dialoguer:

```toml
# CLI
clap = { version = "4", features = ["derive"] }
atty = "0.2"
dialoguer = "0.11"
```

- [ ] **Step 2: Verify it compiles**

Run: `cargo check 2>&1 | tail -5`
Expected: `Finished` with no errors

- [ ] **Step 3: Commit**

```bash
git add Cargo.toml Cargo.lock
git commit -m "$(cat <<'EOF'
Add dialoguer dependency for interactive agent selection
EOF
)"
```

---

### Task 2: Convert AgentConfig to owned Strings

**Files:**
- Modify: `src/core/agents.rs`
- Modify: `tests/test_agents.rs`

- [ ] **Step 1: Write tests for the new String-based types**

Add these tests to `tests/test_agents.rs` (keep existing tests, they will be updated in step 3):

```rust
#[test]
fn test_agent_config_owned_strings() {
    let agents = get_builtin_agents();
    let cursor = agents.iter().find(|a| a.name == "cursor").unwrap();
    // Verify we can clone and own the strings
    let name: String = cursor.name.clone();
    let display: String = cursor.display_name.clone();
    assert_eq!(name, "cursor");
    assert_eq!(display, "Cursor");
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test test_agent_config_owned_strings 2>&1 | tail -10`
Expected: FAIL - `clone()` on `&'static str` returns `&str`, not `String`; or the type annotation fails

- [ ] **Step 3: Convert the types in agents.rs**

Replace the struct and enum definitions at the top of `src/core/agents.rs` (lines 9-35):

```rust
#[derive(Debug, Clone)]
pub struct AgentConfig {
    pub name: String,
    pub display_name: String,
    pub skills_dir: String,
    pub global_skills_dir: Option<GlobalSkillsDir>,
    pub detect: DetectionMethod,
    pub universal: bool,
}

#[derive(Debug, Clone)]
pub enum GlobalSkillsDir {
    Home(String),
    EnvOrHome(String, String),
}

#[derive(Debug, Clone)]
pub enum DetectionMethod {
    DirExists(String),
    EnvOrDir(String, String),
    Always,
}
```

- [ ] **Step 4: Update AgentConfig methods**

Replace the `impl AgentConfig` block. The methods change from pattern-matching on `&'static str` to `&str` via String deref:

```rust
impl AgentConfig {
    pub fn project_skills_dir(&self) -> PathBuf {
        PathBuf::from(&self.skills_dir)
    }

    pub fn global_skills_path(&self) -> Option<PathBuf> {
        let home = home_dir()?;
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

    pub fn is_installed(&self) -> bool {
        match &self.detect {
            DetectionMethod::DirExists(dir) => {
                home_dir()
                    .map(|h| h.join(dir).exists())
                    .unwrap_or(false)
            }
            DetectionMethod::EnvOrDir(env, dir) => {
                if let Ok(val) = std::env::var(env) {
                    PathBuf::from(val).exists()
                } else {
                    home_dir()
                        .map(|h| h.join(dir).exists())
                        .unwrap_or(false)
                }
            }
            DetectionMethod::Always => true,
        }
    }
}
```

- [ ] **Step 5: Update all static agent definitions in get_builtin_agents()**

Every agent entry needs `.to_string()` on string literals. Here is the pattern for each entry type.

For non-universal agents like claude-code:
```rust
AgentConfig {
    name: "claude-code".to_string(),
    display_name: "Claude Code".to_string(),
    skills_dir: ".claude/skills".to_string(),
    global_skills_dir: Some(GlobalSkillsDir::EnvOrHome("CLAUDE_CONFIG_DIR".to_string(), ".claude/skills".to_string())),
    detect: DetectionMethod::EnvOrDir("CLAUDE_CONFIG_DIR".to_string(), ".claude".to_string()),
    universal: false,
},
```

For DirExists agents like cursor:
```rust
AgentConfig {
    name: "cursor".to_string(),
    display_name: "Cursor".to_string(),
    skills_dir: ".cursor/skills".to_string(),
    global_skills_dir: Some(GlobalSkillsDir::Home(".cursor/skills".to_string())),
    detect: DetectionMethod::DirExists(".cursor".to_string()),
    universal: false,
},
```

For universal agents like amp:
```rust
AgentConfig {
    name: "amp".to_string(),
    display_name: "Amp".to_string(),
    skills_dir: ".agents/skills".to_string(),
    global_skills_dir: Some(GlobalSkillsDir::Home(".agents/skills".to_string())),
    detect: DetectionMethod::Always,
    universal: true,
},
```

Apply this `.to_string()` pattern to ALL 45 agent entries in `get_builtin_agents()`.

- [ ] **Step 6: Update helper functions**

The `validate_agent_names` and `is_universal_agent` functions reference `.name` - these should work via String deref, but update the HashSet type:

```rust
pub fn validate_agent_names(names: &[String]) -> (Vec<String>, Vec<String>) {
    let all = get_builtin_agents();
    let known: std::collections::HashSet<String> = all.iter().map(|a| a.name.clone()).collect();
    let mut valid = Vec::new();
    let mut invalid = Vec::new();
    for name in names {
        if known.contains(name) {
            valid.push(name.clone());
        } else {
            invalid.push(name.clone());
        }
    }
    (valid, invalid)
}
```

- [ ] **Step 7: Update test_agents.rs for new types**

Update existing tests to work with `String` fields:

```rust
use sklz::core::agents::{get_builtin_agents, DetectionMethod};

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
    let agents = get_builtin_agents();
    let claude = agents.iter().find(|a| a.name == "claude-code").unwrap();
    match &claude.detect {
        DetectionMethod::EnvOrDir(env, dir) => {
            assert_eq!(env, "CLAUDE_CONFIG_DIR");
            assert_eq!(dir, ".claude");
        }
        _ => panic!("Expected EnvOrDir for claude-code"),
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
```

- [ ] **Step 8: Fix compile errors in consumer files**

The TUI views use `a.name` and `a.display_name` in places expecting `&str`. Most will work via `String` deref, but some patterns need adjustment.

In `src/tui/views/agents.rs` line 39, the `HashSet<&str>` needs to change:
```rust
let installed_names: std::collections::HashSet<String> =
    installed.iter().map(|a| a.name.clone()).collect();
```

And line 43, the `contains` call:
```rust
let is_installed = installed_names.contains(&agent.name);
```

In `src/cli/add.rs` line 53, the `valid_names` vec:
```rust
let valid_names: Vec<&str> = all.iter().map(|a| a.name.as_str()).collect();
```

In `src/cli/add.rs` line 169:
```rust
let agent_names: Vec<&str> = agents.iter().map(|a| a.display_name.as_str()).collect();
```

In `src/cli/add.rs` lines 279, 281:
```rust
symlinked_agents.push(agent.display_name.as_str());
// ...
copied_agents.push(agent.display_name.as_str());
```

Wait - these push into `Vec<&str>` with a lifetime tied to `agents`. Since `agents` is owned and lives for the loop scope, this is fine with `as_str()`. But we also need to check `add.rs` lines 343-344:
```rust
.filter(|a| is_universal_agent(&a.name))
.map(|a| a.display_name.as_str())
```

In `src/cli/list.rs` line 23:
```rust
let valid_names: Vec<&str> = all.iter().map(|a| a.name.as_str()).collect();
```

In `src/cli/add.rs` line 257, `is_universal_agent` takes `&str`:
```rust
if is_universal_agent(&agent.name) {
```

This is already fine since `is_universal_agent` takes `&str` and `String` derefs to `&str`.

Check each file compiles. The key changes are `HashSet<&str>` to `HashSet<String>` and adding `.as_str()` where a `&str` is explicitly needed.

- [ ] **Step 9: Run all tests**

Run: `cargo test 2>&1 | tail -15`
Expected: All tests pass

- [ ] **Step 10: Commit**

```bash
git add src/core/agents.rs src/cli/add.rs src/cli/remove.rs src/cli/list.rs src/tui/views/agents.rs tests/test_agents.rs
git commit -m "$(cat <<'EOF'
Convert AgentConfig from static str to owned String fields
EOF
)"
```

---

### Task 3: Implement discover_claude_profiles()

**Files:**
- Modify: `src/core/agents.rs`
- Create: `tests/test_claude_profiles.rs`

- [ ] **Step 1: Write tests for profile discovery**

Create `tests/test_claude_profiles.rs`:

```rust
use std::fs;
use tempfile::TempDir;

// We test the marker validation logic and naming derivation.
// Since discover_claude_profiles() reads from $HOME, we test
// the helper functions directly.

use sklz::core::agents::{is_valid_claude_profile, derive_claude_profile_name};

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
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test test_derive_profile_name 2>&1 | tail -10`
Expected: FAIL - functions don't exist yet

- [ ] **Step 3: Implement the discovery helpers**

Add these functions to `src/core/agents.rs`:

```rust
/// Marker files/dirs that indicate a valid Claude Code config directory.
const CLAUDE_MARKERS: &[&str] = &[
    "settings.json",
    "projects",
    "plugins",
    "CLAUDE.md",
    ".claude.json",
];

/// Check if a directory is a valid Claude Code config profile.
pub fn is_valid_claude_profile(path: &std::path::Path) -> bool {
    if !path.is_dir() {
        return false;
    }
    CLAUDE_MARKERS.iter().any(|marker| path.join(marker).exists())
}

/// Derive the agent name and display name from a Claude config directory name.
/// e.g. ".claude" -> ("claude-code", "Claude Code")
///      ".claude-redhat" -> ("claude-redhat", "Claude Code (redhat)")
pub fn derive_claude_profile_name(dir_name: &str) -> (String, String) {
    if dir_name == ".claude" {
        ("claude-code".to_string(), "Claude Code".to_string())
    } else {
        // Strip the leading ".claude-" to get the suffix
        let suffix = dir_name.strip_prefix(".claude-").unwrap_or(dir_name);
        (
            format!("claude-{}", suffix),
            format!("Claude Code ({})", suffix),
        )
    }
}

/// Discover all Claude Code config profiles in the home directory.
/// Returns an AgentConfig for each valid profile found.
pub fn discover_claude_profiles() -> Vec<AgentConfig> {
    let home = match home_dir() {
        Some(h) => h,
        None => return vec![],
    };

    let mut profiles = Vec::new();
    let mut seen_paths = std::collections::HashSet::new();

    // Scan ~/ for .claude* directories
    if let Ok(entries) = std::fs::read_dir(&home) {
        for entry in entries.flatten() {
            let file_name = entry.file_name().to_string_lossy().to_string();
            if !file_name.starts_with(".claude") {
                continue;
            }
            // Skip files like .claude.json
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            // Skip names that don't match .claude or .claude-*
            if file_name != ".claude" && !file_name.starts_with(".claude-") {
                continue;
            }
            if is_valid_claude_profile(&path) {
                seen_paths.insert(path.clone());
                let (name, display_name) = derive_claude_profile_name(&file_name);
                let global_skills_rel = format!("{}/skills", file_name);
                profiles.push(AgentConfig {
                    name,
                    display_name,
                    skills_dir: ".claude/skills".to_string(),
                    global_skills_dir: Some(GlobalSkillsDir::Home(global_skills_rel)),
                    detect: DetectionMethod::Always,
                    universal: false,
                });
            }
        }
    }

    // Also include $CLAUDE_CONFIG_DIR if set and not already discovered
    if let Ok(env_dir) = std::env::var("CLAUDE_CONFIG_DIR") {
        let env_path = PathBuf::from(&env_dir);
        if env_path.is_dir() && !seen_paths.contains(&env_path) {
            if is_valid_claude_profile(&env_path) {
                let dir_name = env_path.file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_else(|| ".claude".to_string());
                let (name, display_name) = derive_claude_profile_name(&dir_name);
                let global_skills_rel = format!("{}/skills", dir_name);
                profiles.push(AgentConfig {
                    name,
                    display_name,
                    skills_dir: ".claude/skills".to_string(),
                    global_skills_dir: Some(GlobalSkillsDir::Home(global_skills_rel)),
                    detect: DetectionMethod::Always,
                    universal: false,
                });
            }
        }
    }

    // Sort: "claude-code" first, then "claude-shared", then alphabetical
    profiles.sort_by(|a, b| {
        let priority = |name: &str| -> u8 {
            match name {
                "claude-code" => 0,
                "claude-shared" => 1,
                _ => 2,
            }
        };
        priority(&a.name).cmp(&priority(&b.name))
            .then(a.name.cmp(&b.name))
    });

    profiles
}
```

- [ ] **Step 4: Remove the static claude-code entry from get_builtin_agents()**

Remove this block from the `get_builtin_agents()` vec:
```rust
AgentConfig {
    name: "claude-code".to_string(),
    display_name: "Claude Code".to_string(),
    skills_dir: ".claude/skills".to_string(),
    global_skills_dir: Some(GlobalSkillsDir::EnvOrHome("CLAUDE_CONFIG_DIR".to_string(), ".claude/skills".to_string())),
    detect: DetectionMethod::EnvOrDir("CLAUDE_CONFIG_DIR".to_string(), ".claude".to_string()),
    universal: false,
},
```

- [ ] **Step 5: Add get_all_agents() function**

Add this function to `src/core/agents.rs`:

```rust
/// Returns all agents: dynamically discovered Claude profiles + static builtin agents.
pub fn get_all_agents() -> Vec<AgentConfig> {
    let mut all = discover_claude_profiles();
    all.extend(get_builtin_agents());
    all
}
```

- [ ] **Step 6: Update detect_installed_agents, validate_agent_names, is_universal_agent**

These functions should use `get_all_agents()`:

```rust
pub fn detect_installed_agents() -> Vec<AgentConfig> {
    get_all_agents().into_iter().filter(|a| a.is_installed()).collect()
}

pub fn get_non_universal_agents() -> Vec<AgentConfig> {
    get_all_agents().into_iter().filter(|a| !a.universal).collect()
}

pub fn get_universal_agents() -> Vec<AgentConfig> {
    get_all_agents().into_iter().filter(|a| a.universal).collect()
}

pub fn is_universal_agent(name: &str) -> bool {
    get_all_agents().iter().any(|a| a.name == name && a.universal)
}

pub fn validate_agent_names(names: &[String]) -> (Vec<String>, Vec<String>) {
    let all = get_all_agents();
    let known: std::collections::HashSet<String> = all.iter().map(|a| a.name.clone()).collect();
    let mut valid = Vec::new();
    let mut invalid = Vec::new();
    for name in names {
        if known.contains(name) {
            valid.push(name.clone());
        } else {
            invalid.push(name.clone());
        }
    }
    (valid, invalid)
}
```

- [ ] **Step 7: Update test_agents.rs**

The `test_claude_code_agent_exists` test needs updating since claude-code is now dynamic. It may or may not exist depending on whether `~/.claude` exists on the test machine. Update:

```rust
#[test]
fn test_claude_code_agent_from_discovery() {
    // If ~/.claude exists, claude-code should appear in get_all_agents()
    let home = std::env::var("HOME").unwrap();
    let claude_dir = std::path::PathBuf::from(&home).join(".claude");
    if claude_dir.exists() {
        let agents = sklz::core::agents::get_all_agents();
        let claude = agents.iter().find(|a| a.name == "claude-code");
        assert!(claude.is_some(), "~/.claude exists but claude-code not found in agents");
        let claude = claude.unwrap();
        assert_eq!(claude.display_name, "Claude Code");
        assert_eq!(claude.skills_dir, ".claude/skills");
    }
}

#[test]
fn test_detect_installed_uses_home_dir() {
    // This test now checks that discovery found claude-code if ~/.claude exists
    let home = std::env::var("HOME").unwrap();
    let claude_dir = std::path::PathBuf::from(&home).join(".claude");
    if claude_dir.exists() {
        let agents = sklz::core::agents::get_all_agents();
        let claude = agents.iter().find(|a| a.name == "claude-code");
        assert!(claude.is_some());
    }
}
```

- [ ] **Step 8: Run all tests**

Run: `cargo test 2>&1 | tail -15`
Expected: All tests pass

- [ ] **Step 9: Commit**

```bash
git add src/core/agents.rs tests/test_claude_profiles.rs tests/test_agents.rs
git commit -m "$(cat <<'EOF'
Add dynamic Claude Code profile discovery from ~/.claude* directories
EOF
)"
```

---

### Task 4: Switch all callers from get_builtin_agents() to get_all_agents()

**Files:**
- Modify: `src/cli/add.rs`
- Modify: `src/cli/remove.rs`
- Modify: `src/cli/list.rs`
- Modify: `src/tui/views/agents.rs`
- Modify: `src/tui/views/installed.rs`
- Modify: `src/tui/views/security.rs`

- [ ] **Step 1: Update src/cli/add.rs**

Change the import at line 5:
```rust
use crate::core::agents::{get_all_agents, detect_installed_agents, validate_agent_names, is_universal_agent};
```

Change line 52 (validation error display):
```rust
let all = get_all_agents();
```

- [ ] **Step 2: Update src/cli/remove.rs**

Change the import at line 5:
```rust
use crate::core::agents::{get_all_agents, validate_agent_names};
```

Change line 40:
```rust
let all_agents = get_all_agents();
```

- [ ] **Step 3: Update src/cli/list.rs**

Change the import at line 5:
```rust
use crate::core::agents::{get_all_agents, validate_agent_names, AgentConfig};
```

Change line 22:
```rust
let valid_names: Vec<&str> = all.iter().map(|a| a.name.as_str()).collect();
```

(where `all` comes from `get_all_agents()`)

Change line 36:
```rust
let all_agents = get_all_agents();
```

- [ ] **Step 4: Update src/tui/views/agents.rs**

Change the import at line 9:
```rust
use crate::core::agents::{AgentConfig, detect_installed_agents, get_all_agents};
```

Change line 36:
```rust
let all = get_all_agents();
```

- [ ] **Step 5: Verify compilation**

Run: `cargo check 2>&1 | tail -5`
Expected: `Finished` with no errors

- [ ] **Step 6: Run all tests**

Run: `cargo test 2>&1 | tail -15`
Expected: All tests pass

- [ ] **Step 7: Commit**

```bash
git add src/cli/add.rs src/cli/remove.rs src/cli/list.rs src/tui/views/agents.rs
git commit -m "$(cat <<'EOF'
Switch all callers from get_builtin_agents to get_all_agents
EOF
)"
```

---

### Task 5: Add interactive agent selection with claude-shared as default

**Files:**
- Modify: `src/cli/add.rs`
- Modify: `src/cli/remove.rs`
- Modify: `src/cli/list.rs`

- [ ] **Step 1: Write a test for default agent resolution**

Add to `tests/test_claude_profiles.rs`:

```rust
use sklz::core::agents::{resolve_default_agent, get_all_agents};

#[test]
fn test_resolve_default_prefers_shared() {
    let all = get_all_agents();
    let default = resolve_default_agent(&all);
    // If claude-shared exists in the list, it should be the default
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
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test test_resolve_default 2>&1 | tail -10`
Expected: FAIL - function doesn't exist

- [ ] **Step 3: Add resolve_default_agent to agents.rs**

```rust
/// Resolve the default agent target when no --agent flag is specified.
/// Prefers claude-shared, falls back to claude-code, then None.
pub fn resolve_default_agent(agents: &[AgentConfig]) -> Option<&AgentConfig> {
    agents.iter().find(|a| a.name == "claude-shared")
        .or_else(|| agents.iter().find(|a| a.name == "claude-code"))
}
```

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test test_resolve_default 2>&1 | tail -10`
Expected: PASS

- [ ] **Step 5: Add interactive selection to src/cli/add.rs**

Replace the agent resolution block (lines 143-160) in `run_add`:

```rust
    // 7. Determine target agents
    let detected = detect_installed_agents();
    let agents = if opts.all {
        detected.clone()
    } else if !opts.agent_filter.is_empty() {
        detected.iter()
            .filter(|a| opts.agent_filter.contains(&a.name))
            .cloned()
            .collect()
    } else if opts.yes {
        // Non-interactive: default to claude-shared or claude-code
        match crate::core::agents::resolve_default_agent(&detected) {
            Some(default) => vec![default.clone()],
            None => detected.clone(),
        }
    } else if atty::is(atty::Stream::Stdin) {
        // Interactive: show multi-select checklist
        use dialoguer::MultiSelect;

        let display_items: Vec<String> = detected.iter().map(|a| {
            let path_hint = a.global_skills_path()
                .map(|p| {
                    let display = p.display().to_string();
                    // Strip /skills suffix for cleaner display
                    display.strip_suffix("/skills")
                        .unwrap_or(&display)
                        .to_string()
                })
                .unwrap_or_default();
            format!("{:<30} {}", a.display_name, path_hint)
        }).collect();

        // Pre-select claude-shared (or claude-code as fallback)
        let defaults: Vec<bool> = detected.iter().map(|a| {
            if detected.iter().any(|d| d.name == "claude-shared") {
                a.name == "claude-shared"
            } else {
                a.name == "claude-code"
            }
        }).collect();

        let selections = MultiSelect::new()
            .with_prompt("Select target agents")
            .items(&display_items)
            .defaults(&defaults)
            .interact()
            .unwrap_or_else(|_| {
                println!("Selection cancelled");
                std::process::exit(0);
            });

        if selections.is_empty() {
            bail!("No agents selected.");
        }

        selections.iter().map(|&i| detected[i].clone()).collect()
    } else {
        // Non-interactive, no -y: use default
        match crate::core::agents::resolve_default_agent(&detected) {
            Some(default) => vec![default.clone()],
            None => detected.clone(),
        }
    };
```

- [ ] **Step 6: Add the same default logic to src/cli/remove.rs**

Replace lines 40-47 in `run_remove`:

```rust
    let all_agents = get_all_agents();
    let agents: Vec<_> = if !effective_agent_filter.is_empty() {
        all_agents.iter()
            .filter(|a| effective_agent_filter.contains(&a.name))
            .collect()
    } else if effective_yes {
        // Non-interactive: default to claude-shared or claude-code
        match crate::core::agents::resolve_default_agent(&all_agents) {
            Some(default) => all_agents.iter().filter(|a| a.name == default.name).collect(),
            None => all_agents.iter().collect(),
        }
    } else {
        // Default to claude-shared or claude-code
        match crate::core::agents::resolve_default_agent(&all_agents) {
            Some(default) => all_agents.iter().filter(|a| a.name == default.name).collect(),
            None => all_agents.iter().collect(),
        }
    };
```

- [ ] **Step 7: Add the same default logic to src/cli/list.rs**

Replace lines 37-41:

```rust
    let all_agents = get_all_agents();
    let agents_to_check: Vec<&AgentConfig> = if !agent_filter.is_empty() {
        all_agents.iter().filter(|a| agent_filter.contains(&a.name)).collect()
    } else {
        // Default to claude-shared or claude-code
        match crate::core::agents::resolve_default_agent(&all_agents) {
            Some(default) => all_agents.iter().filter(|a| a.name == default.name).collect(),
            None => all_agents.iter().collect(),
        }
    };
```

- [ ] **Step 8: Verify compilation**

Run: `cargo check 2>&1 | tail -5`
Expected: `Finished` with no errors

- [ ] **Step 9: Run all tests**

Run: `cargo test 2>&1 | tail -15`
Expected: All tests pass

- [ ] **Step 10: Manual smoke test**

Run: `cargo run -- list -g`
Expected: Shows skills from `~/.claude-shared/skills/` by default

Run: `cargo run -- list -g --agent claude-redhat`
Expected: Shows skills from `~/.claude-redhat/skills/`

- [ ] **Step 11: Commit**

```bash
git add src/core/agents.rs src/cli/add.rs src/cli/remove.rs src/cli/list.rs tests/test_claude_profiles.rs
git commit -m "$(cat <<'EOF'
Add interactive agent selection with claude-shared as default target
EOF
)"
```

---

### Task 6: Final integration verification

**Files:**
- No new files

- [ ] **Step 1: Run full test suite**

Run: `cargo test 2>&1`
Expected: All tests pass with no warnings

- [ ] **Step 2: Build release**

Run: `cargo build --release 2>&1 | tail -5`
Expected: Compiles clean

- [ ] **Step 3: End-to-end smoke tests**

Test profile discovery:
```bash
cargo run -- list -g
```
Expected: Defaults to claude-shared skills

Test explicit agent targeting:
```bash
cargo run -- list -g --agent claude-redhat
```
Expected: Shows claude-redhat skills only

Test --all flag:
```bash
cargo run -- list -g --all
```
Expected: Shows skills from all agents

Test TUI:
```bash
cargo run
```
Expected: TUI shows all discovered Claude profiles in the Agents view

- [ ] **Step 4: Commit any fixes**

If any fixes were needed, commit them:
```bash
git add -u
git commit -m "$(cat <<'EOF'
Fix integration issues from multi-profile implementation
EOF
)"
```
