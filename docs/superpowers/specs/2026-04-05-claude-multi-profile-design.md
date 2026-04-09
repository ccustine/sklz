# Claude Code Multi-Profile Detection

## Problem

Claude Code supports multiple config directories via `CLAUDE_CONFIG_DIR`. Users who maintain several profiles (e.g. `~/.claude`, `~/.claude-personal`, `~/.claude-redhat`, `~/.claude-shared`) currently see only a single `claude-code` agent in sklz. There is no way to install skills to specific profiles or to designate a shared profile as the default target.

## Design

### AgentConfig type changes

Convert `AgentConfig`, `GlobalSkillsDir`, and `DetectionMethod` from `&'static str` to `String` so they can represent dynamically discovered profiles:

```rust
#[derive(Debug, Clone)]
pub struct AgentConfig {
    pub name: String,           // was &'static str
    pub display_name: String,   // was &'static str
    pub skills_dir: String,     // was &'static str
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

Static agent definitions in `get_builtin_agents()` add `.to_string()` on their string literals. Consumer call sites that use these fields via `&str` deref remain unchanged.

### Claude profile discovery

A new `discover_claude_profiles()` function replaces the single static `claude-code` entry:

1. Scan `~/` for directories matching `.claude*` (must be a directory, not a file)
2. Validate each has at least one marker: `settings.json`, `projects/`, `plugins/`, `CLAUDE.md`, `.claude.json`
3. Derive naming from the directory suffix:
   - `~/.claude` -> name: `claude-code`, display: `Claude Code`
   - `~/.claude-redhat` -> name: `claude-redhat`, display: `Claude Code (redhat)`
   - `~/.claude-shared` -> name: `claude-shared`, display: `Claude Code (shared)`
4. If `$CLAUDE_CONFIG_DIR` is set and points to a valid directory not already in the discovered set, include it as well (deriving its name from the directory basename)
5. Build an `AgentConfig` for each with:
   - `skills_dir`: `.claude/skills` (project-level is shared across all profiles)
   - `global_skills_dir`: the discovered absolute path + `/skills` (e.g. `~/.claude-redhat/skills`)
   - `detect`: `DetectionMethod::Always` (already validated via markers)
   - `universal`: false

The static `claude-code` entry is removed from `get_builtin_agents()`. A new `get_all_agents()` function merges `get_builtin_agents()` (non-Claude statics) with `discover_claude_profiles()`. All callers switch from `get_builtin_agents()` to `get_all_agents()`.

### Default target and interactive selection

**Default target (`-y` or non-interactive):** `claude-shared` if it exists, else `claude-code`, else all detected.

**Interactive mode (no `-y`, no `--agent`):** Present a checklist with `claude-shared` pre-selected:

```
? Select target agents:
  [x] Claude Code (shared)     ~/.claude-shared
  [ ] Claude Code              ~/.claude
  [ ] Claude Code (personal)   ~/.claude-personal
  [ ] Claude Code (redhat)     ~/.claude-redhat
  [ ] Cursor                   ~/.cursor
```

User toggles with space, confirms with enter.

**With `--agent` flag:** Exact match on name (e.g. `--agent claude-redhat`).

**With `--all`:** All agents including all Claude profiles.

This logic applies uniformly to `add`, `remove`, and `list` commands.

### Impact on existing code

- `validate_agent_names()` - switches to `get_all_agents()` so dynamic names are valid
- `detect_installed_agents()` - switches to `get_all_agents()`; discovered profiles use `DetectionMethod::Always`
- `list` command - defaults to `claude-shared` skills
- `remove` command - defaults to `claude-shared`
- TUI installed view - iterates `get_all_agents()`; each profile appears as a separate entry
- TUI security view - same, switches to `get_all_agents()`
- Lock files - no changes; skills tracked by name not by profile

### Files to modify

- `src/core/agents.rs` - type changes, remove static claude-code, add `discover_claude_profiles()` and `get_all_agents()`
- `src/cli/add.rs` - switch to `get_all_agents()`, add interactive checklist, default-to-shared logic
- `src/cli/remove.rs` - switch to `get_all_agents()`, default-to-shared logic
- `src/cli/list.rs` - switch to `get_all_agents()`, default-to-shared logic
- `src/tui/views/installed.rs` - switch to `get_all_agents()`
- `src/tui/views/security.rs` - switch to `get_all_agents()`
- Any other file referencing `get_builtin_agents()` or `&'static str` fields on `AgentConfig`
