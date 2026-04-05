# sklz - Agent Skills Manager in Rust

## Overview

`sklz` is a Rust reimplementation of the [vercel-labs/skills](https://github.com/vercel-labs/skills) CLI tool, faithful to the [Agent Skills specification](https://agentskills.io). It manages the lifecycle of agent skills - discovery, installation, updates, removal, and security scanning - across 45+ AI agent products. It also provides a Ratatui-based TUI for interactive skill management.

The binary follows the slmrs pattern: `sklz` with no args on a TTY launches the TUI; any subcommand dispatches to the CLI. Single crate, single binary, monolith architecture.

## CLI Commands

| Command | Aliases | Description |
|---|---|---|
| `sklz add <source>` | `a`, `i`, `install` | Install skills from GitHub/GitLab/local/well-known |
| `sklz remove [skills]` | `rm`, `r` | Uninstall skills |
| `sklz list` | `ls` | Display installed skills |
| `sklz find [query]` | `search`, `f`, `s` | Search skills.sh + GitHub, interactive selection |
| `sklz check` | | Check for available updates via GitHub Trees API |
| `sklz update` | `upgrade` | Update all outdated skills |
| `sklz init [name]` | | Scaffold a new SKILL.md template |
| `sklz install` | | Restore skills from `skills-lock.json` |
| `sklz scan [path]` | | Security scan a skill for vulnerabilities/prompt injection |
| (no args, tty) | | Launch TUI |
| (no args, no tty) | | Print help |

**Command dispatch for `install`:** When the user runs `sklz install` with no positional args, it restores from `skills-lock.json` (the lock file restore command). When `sklz install <source>` is run with a positional arg, it is treated as an alias for `sklz add <source>`. This matches the original npm tool's behavior exactly.

### Shared Flags

- `-g` / `--global` - user-level (global) scope
- `-a` / `--agent <agents>` - target specific agents
- `-y` / `--yes` - skip confirmation prompts
- `--json` - machine-readable JSON output

### Add-Specific Flags

- `-s` / `--skill <names>` - install specific skills by name
- `-l` / `--list` - list available skills without installing
- `--copy` - copy files instead of symlinking
- `--all` - install all skills to all agents
- `--full-depth` - search all subdirectories even when root SKILL.md exists
- `--no-scan` - skip security scanning

### Remove-Specific Flags

- `-s` / `--skill <names>` - skills to remove (supports `'*'`)
- `--all` - shorthand for `--skill '*' --agent '*' -y`

### List-Specific Flags

- `--json` - machine-readable JSON output

### Source Formats

- GitHub shorthand: `owner/repo`, `owner/repo@skill-name`, `owner/repo#branch`
- Full URLs: `https://github.com/...`, `https://gitlab.com/...`
- Git SSH: `git@github.com:owner/repo.git`
- Local paths: `./path/to/skills`
- Well-known: `https://example.com` (discovers via `/.well-known/agent-skills/`)

## Module Layout

```
sklz/
  Cargo.toml
  src/
    main.rs                  # Entry: no args+tty -> TUI, subcommands -> CLI
    cli/
      mod.rs                 # Clap app definition, Command enum
      add.rs                 # add command
      remove.rs              # remove command
      list.rs                # list command
      find.rs                # find/search command
      check.rs               # check for updates
      update.rs              # update outdated skills
      init.rs                # scaffold new SKILL.md
      install.rs             # restore from skills-lock.json
    core/
      mod.rs
      agents.rs              # 45 agent definitions + user-configurable agents
      skills.rs              # Skill discovery (findSkillDirs, discoverSkills, parseSkillMd)
      installer.rs           # Symlink/copy logic, path safety, listInstalledSkills
      source_parser.rs       # URL/path parsing (GitHub, GitLab, git SSH, local, well-known)
      frontmatter.rs         # YAML frontmatter parser (secure, no eval)
      git.rs                 # Git clone operations
      lock.rs                # Global + local lock file management (v3 format)
      security.rs            # Skill security scanning
      providers/
        mod.rs               # Provider registry
        github.rs            # GitHub provider
        gitlab.rs            # GitLab provider
        wellknown.rs         # RFC 8615 well-known provider
      plugin_manifest.rs     # .claude-plugin/marketplace.json parsing
    tui/
      mod.rs                 # TUI entry point (async runner)
      app.rs                 # App struct, event loop, render dispatch
      sidebar.rs             # Navigation tree
      theme.rs               # GitHub Dark color palette
      views/
        mod.rs
        installed.rs         # Browse installed skills with detail pane
        add.rs               # Search & install skills
        updates.rs           # Check/apply updates
        security.rs          # Security scan results view
        agents.rs            # Agent configuration view
      widgets/
        mod.rs
        skill_detail.rs      # Skill detail pane
```

## Agent Configuration System

All 45 agents from the original are hardcoded. Each agent is:

```rust
struct AgentConfig {
    name: &'static str,
    display_name: &'static str,
    skills_dir: &'static str,
    global_skills_dir: Option<GlobalSkillsDir>,
    detect: DetectionMethod,
    universal: bool,
}

enum GlobalSkillsDir {
    Home(&'static str),
    EnvOrHome(&'static str, &'static str),
}

enum DetectionMethod {
    DirExists(&'static str),
    EnvOrDir(&'static str, &'static str),
    Command(&'static str),
    Always,
}
```

User-configurable agents loaded from `~/.config/sklz/agents.toml`:

```toml
[[agents]]
name = "my-custom-agent"
display_name = "My Custom Agent"
skills_dir = ".my-agent/skills"
global_skills_dir = "~/.my-agent/skills"
detect = { dir_exists = ".my-agent" }
```

User-defined agents merge with built-in agents. Same-name entries override built-in config.

Key functions:
- `detect_installed_agents()` - runs detection for all agents, returns those found
- `is_universal_agent(name)` - checks if agent uses `.agents/skills`
- `get_agents_for_scope(global: bool)` - returns agents filtered by scope support

## Installation & Storage

### Canonical + Symlink Architecture

1. Skills are cloned/copied to the canonical directory: `.agents/skills/<skill-name>/` (project) or `~/.agents/skills/<skill-name>/` (global)
2. Symlinks are created from each selected agent's skills directory to the canonical copy
3. On symlink failure, falls back to copy silently
4. On Windows, uses junction-type symlinks

### Installation Flow (`sklz add owner/repo`)

1. Parse source into `SourceInfo { host, owner, repo, ref, subpath, skill_filter }`
2. Clone repo to temp dir (git2 or shell git, 60s timeout)
3. Discover skills in clone (scan for SKILL.md using priority order)
4. Filter by `--skill` flag or `@skill-name` suffix if specified
5. Filter out internal skills unless `INSTALL_INTERNAL_SKILLS=1`
6. Security scan each skill (unless `--no-scan`)
7. Prompt user to select agents (unless `--all` or `--agent` or `-y`)
8. For each skill:
   a. Copy skill dir to canonical location
   b. Create symlinks from each agent's dir to canonical
   c. Update global lock file
   d. Update local lock file
9. Clean up temp dir

### Excluded Files During Copy

`metadata.json`, dotfiles, `.git/`, `__pycache__/`, `__pypackages__/`

### Path Safety

All paths validated with `is_path_safe(target, base)` - resolves and normalizes both, confirms target starts with base. `sanitize_name()` converts to safe kebab-case, strips traversal chars, max 255 chars, fallback to `unnamed-skill`.

### Skill Discovery Priority Order

1. Root of search path (if contains SKILL.md, returns early unless `--full-depth`)
2. Priority directories: `skills/`, `skills/.curated/`, `skills/.experimental/`, `skills/.system/`, `.agents/skills/`, and each agent's skills dir, `.github/skills/`
3. Plugin manifest-declared paths
4. Recursive fallback search up to depth 5

## Lock File Format (v3, Compatible)

### Global Lock (`~/.agents/.skill-lock.json`)

Also checks `$XDG_STATE_HOME/skills/.skill-lock.json`.

```json
{
  "version": 3,
  "skills": {
    "skill-name": {
      "source": "owner/repo",
      "sourceType": "github",
      "sourceUrl": "https://github.com/owner/repo.git",
      "ref": "main",
      "skillPath": "skills/skill-name/SKILL.md",
      "skillFolderHash": "<github-tree-sha>",
      "installedAt": "2026-04-05T...",
      "updatedAt": "2026-04-05T...",
      "lastScanResult": "pass"
    }
  },
  "dismissed": {},
  "lastSelectedAgents": ["claude-code", "cursor"]
}
```

Note: `lastScanResult` is an additive field from sklz that the original tool will ignore.

### Local Lock (`skills-lock.json`)

```json
{
  "version": 1,
  "skills": {
    "skill-name": {
      "source": "owner/repo",
      "sourceType": "github",
      "ref": "main",
      "hash": "<sha256-of-all-files>"
    }
  }
}
```

Local hash: collect all files (excluding `.git`, `node_modules`), sort by relative path, SHA-256 hash concatenated contents.

If global lock file has version < 3, it is wiped (same as original).

## Security Scanning

Replaces the original's telemetry-triggered audit with a local-first security system. Runs automatically during `sklz add` (unless `--no-scan`) and available standalone via `sklz scan`.

### Layer 1: Static Analysis (local, instant)

- **Frontmatter validation** - name format, description length, required fields
- **Prompt injection detection** - scan SKILL.md for known patterns:
  - Instructions to ignore previous instructions
  - Hidden instructions in HTML comments
  - Base64-encoded payloads
  - Attempts to override system prompts
  - Attempts to exfiltrate data (curl/wget to external URLs in scripts)
- **Script analysis** - scan `scripts/` for dangerous operations:
  - `rm -rf`, filesystem destruction
  - Network calls to unexpected destinations
  - Environment variable exfiltration
  - Obfuscated code patterns
  - Privilege escalation (`sudo`, `chmod 777`)

### Layer 2: Remote Reputation Check (optional, requires network)

- Query Gen Agent Trust Hub API for known-bad skills
- Check against configurable blocklist URL
- Cache results locally with configurable TTL (default 24 hours)

### Layer 3: Diff-Based Re-scan on Update

- On `sklz update`, scan only changed files
- Flag if a previously-clean skill introduces suspicious patterns
- Show diff summary before applying

### Configuration (`~/.config/sklz/config.toml`)

```toml
[security]
auto_scan = true
blocklist_url = "..."
reputation_check = true
cache_ttl_hours = 24
```

### Output Format

```
Scanning skill: react-best-practices
  [PASS] Frontmatter valid
  [PASS] No prompt injection patterns detected
  [WARN] Script scripts/lint.sh calls external URL: https://eslint.org/install.sh
  [PASS] Reputation check: trusted (Gen Agent Trust Hub)

  Result: PASS (1 warning)
  Install? [Y/n]
```

## TUI Interface

Follows slmrs pattern: monolithic App struct, 50ms poll-based event loop, sidebar + main panel, GitHub Dark theme.

### Views

| View | Purpose |
|---|---|
| Installed | Browse installed skills with detail pane (name, description, source, agents, dates, scan status) |
| Add/Search | Search skills.sh + GitHub, preview results, install from TUI |
| Updates | Show outdated skills, apply updates individually or all at once |
| Security | Security scan results, warnings, blocklist status |
| Agents | View detected agents, paths, which skills are installed where |

### Layout

```
[Header - 1 line: "sklz - Agent Skills Manager"]
[Body: Sidebar (22 cols) | Main content (rest)]
[Status bar - 1 line: installed count, agents detected, last check date]
```

### Sidebar

```
v Skills
    Installed
    Add / Search
    Updates
v System
    Security
    Agents
```

### Key Bindings

- `Tab` - toggle sidebar/main focus
- `j/k` - navigate lists
- `q` - quit
- `?` - help overlay
- `/` - command palette
- `Enter` - select/expand
- `d` - delete/remove skill (with confirmation)
- `u` - update selected skill
- `U` - update all
- `s` - scan selected skill
- `i` - input focus (for search views)

### Detail Pane (Installed View)

```
+-- react-best-practices ----------------+
| Source: vercel-labs/agent-skills        |
| Version: main@abc1234                  |
| Installed: 2026-04-03                  |
| Updated: 2026-04-05                    |
| Agents: claude-code, cursor, copilot   |
| Security: PASS (scanned 2h ago)        |
|                                        |
| Best practices for React development   |
| including component patterns, hooks    |
| usage, and performance optimization.   |
|                                        |
| [d]elete  [u]pdate  [s]can  [Enter]view|
+----------------------------------------+
```

## Environment Variables

| Variable | Purpose |
|---|---|
| `INSTALL_INTERNAL_SKILLS` | `1` or `true` to show/install internal skills |
| `CLAUDE_CONFIG_DIR` | Override Claude Code config directory |
| `CODEX_HOME` | Override Codex home directory |
| `XDG_STATE_HOME` | Override global lock file location |
| `GITHUB_TOKEN` / `GH_TOKEN` | GitHub API auth for update checks and search |
| `SKILLS_API_URL` | Override skills.sh API base URL |

## Excluded Features

- **Telemetry** - no anonymous usage tracking
- **`experimental_sync`** - node_modules sync (Node.js-specific)
- **Blob downloads** - skills.sh/api/download (git clone used instead)

## Dependencies

- `clap` - CLI argument parsing
- `ratatui` - TUI framework
- `tokio` - async runtime
- `reqwest` - HTTP client (skills.sh API, GitHub API, Trust Hub)
- `serde` / `serde_json` - lock file serialization
- `yaml-rust2` or equivalent - YAML frontmatter parsing
- `git2` or shell `git` - git clone operations
- `sha2` - lock file content hashing
- `dirs` - home/config directory resolution
- `atty` - TTY detection for TUI vs help dispatch

## Testing Strategy

### Temporary Directory Structure

```
/tmp/sklz-test/
  claude-config-original/    # Fake .claude dir for npx skills
  claude-config-sklz/        # Fake .claude dir for sklz
  agents-original/           # Fake .agents dir for npx skills
  agents-sklz/               # Fake .agents dir for sklz
  output-original/           # Captured stdout/stderr from npx skills
  output-sklz/               # Captured stdout/stderr from sklz
  test-project/              # Fake project dir for project-scope testing
  lock-files/                # Lock file snapshots for comparison
```

Both tools pointed to test dirs via `CLAUDE_CONFIG_DIR` and `HOME` overrides.

### Team Structure

| Agent | Role |
|---|---|
| Researcher | Deep-dives into original source for exact behavior, edge cases, output formatting |
| Builder | Writes Rust code, implements commands, runs cargo check/build |
| Tester | Runs both tools side by side, diffs output, reports discrepancies |
| TUI Builder | Implements Ratatui TUI after CLI is complete (4th agent) |

### Comparison Testing Flow

1. Builder implements a command
2. Tester sets up identical state in both test directories
3. Tester runs `npx skills <cmd>` and `sklz <cmd>` with same inputs
4. Tester diffs: stdout, stderr, exit codes, lock file state, filesystem state
5. Tester reports pass/fail with specific discrepancies
6. Builder fixes, cycle repeats

### What Gets Compared

- Command output format (table layout, wording)
- Lock file contents after operations
- Filesystem state (files/symlinks created, locations)
- Error messages and exit codes
- Edge cases: empty repos, missing SKILL.md, name collisions, permission errors
