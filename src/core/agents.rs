// Copyright 2026 Metastacks LLC
// SPDX-License-Identifier: Apache-2.0

use std::path::PathBuf;

/// Get home directory, respecting $HOME env var (unlike dirs::home_dir on macOS).
fn home_dir() -> Option<PathBuf> {
    std::env::var("HOME").ok().map(PathBuf::from)
        .or_else(dirs::home_dir)
}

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

/// Returns all built-in agent configurations (excluding Claude Code, which is now dynamic).
pub fn get_builtin_agents() -> Vec<AgentConfig> {
    vec![
        // --- Non-universal agents (agent-specific skills dirs) ---
        AgentConfig {
            name: "cursor".to_string(),
            display_name: "Cursor".to_string(),
            skills_dir: ".cursor/skills".to_string(),
            global_skills_dir: Some(GlobalSkillsDir::Home(".cursor/skills".to_string())),
            detect: DetectionMethod::DirExists(".cursor".to_string()),
            universal: false,
        },
        AgentConfig {
            name: "windsurf".to_string(),
            display_name: "Windsurf".to_string(),
            skills_dir: ".windsurf/skills".to_string(),
            global_skills_dir: Some(GlobalSkillsDir::Home(".windsurf/skills".to_string())),
            detect: DetectionMethod::DirExists(".windsurf".to_string()),
            universal: false,
        },
        AgentConfig {
            name: "cline".to_string(),
            display_name: "Cline".to_string(),
            skills_dir: ".cline/skills".to_string(),
            global_skills_dir: Some(GlobalSkillsDir::Home(".cline/skills".to_string())),
            detect: DetectionMethod::DirExists(".cline".to_string()),
            universal: false,
        },
        AgentConfig {
            name: "roo-code".to_string(),
            display_name: "Roo Code".to_string(),
            skills_dir: ".roo/skills".to_string(),
            global_skills_dir: Some(GlobalSkillsDir::Home(".roo/skills".to_string())),
            detect: DetectionMethod::DirExists(".roo".to_string()),
            universal: false,
        },
        AgentConfig {
            name: "copilot".to_string(),
            display_name: "GitHub Copilot".to_string(),
            skills_dir: ".github/skills".to_string(),
            global_skills_dir: None,
            detect: DetectionMethod::DirExists(".github".to_string()),
            universal: false,
        },
        AgentConfig {
            name: "codex".to_string(),
            display_name: "Codex".to_string(),
            skills_dir: ".codex/skills".to_string(),
            global_skills_dir: Some(GlobalSkillsDir::EnvOrHome("CODEX_HOME".to_string(), ".codex/skills".to_string())),
            detect: DetectionMethod::EnvOrDir("CODEX_HOME".to_string(), ".codex".to_string()),
            universal: false,
        },
        AgentConfig {
            name: "gemini".to_string(),
            display_name: "Gemini CLI".to_string(),
            skills_dir: ".gemini/skills".to_string(),
            global_skills_dir: Some(GlobalSkillsDir::Home(".gemini/skills".to_string())),
            detect: DetectionMethod::DirExists(".gemini".to_string()),
            universal: false,
        },
        AgentConfig {
            name: "kiro".to_string(),
            display_name: "Kiro".to_string(),
            skills_dir: ".kiro/skills".to_string(),
            global_skills_dir: Some(GlobalSkillsDir::Home(".kiro/skills".to_string())),
            detect: DetectionMethod::DirExists(".kiro".to_string()),
            universal: false,
        },
        AgentConfig {
            name: "junie".to_string(),
            display_name: "Junie".to_string(),
            skills_dir: ".junie/skills".to_string(),
            global_skills_dir: Some(GlobalSkillsDir::Home(".junie/skills".to_string())),
            detect: DetectionMethod::DirExists(".junie".to_string()),
            universal: false,
        },
        AgentConfig {
            name: "augment".to_string(),
            display_name: "Augment".to_string(),
            skills_dir: ".augment/skills".to_string(),
            global_skills_dir: Some(GlobalSkillsDir::Home(".augment/skills".to_string())),
            detect: DetectionMethod::DirExists(".augment".to_string()),
            universal: false,
        },
        AgentConfig {
            name: "trae".to_string(),
            display_name: "TRAE".to_string(),
            skills_dir: ".trae/skills".to_string(),
            global_skills_dir: Some(GlobalSkillsDir::Home(".trae/skills".to_string())),
            detect: DetectionMethod::DirExists(".trae".to_string()),
            universal: false,
        },
        AgentConfig {
            name: "zed".to_string(),
            display_name: "Zed".to_string(),
            skills_dir: ".zed/skills".to_string(),
            global_skills_dir: Some(GlobalSkillsDir::Home(".zed/skills".to_string())),
            detect: DetectionMethod::DirExists(".zed".to_string()),
            universal: false,
        },

        // --- Universal agents (use .agents/skills) ---
        AgentConfig {
            name: "amp".to_string(),
            display_name: "Amp".to_string(),
            skills_dir: ".agents/skills".to_string(),
            global_skills_dir: Some(GlobalSkillsDir::Home(".agents/skills".to_string())),
            detect: DetectionMethod::Always,
            universal: true,
        },
        AgentConfig {
            name: "aider".to_string(),
            display_name: "Aider".to_string(),
            skills_dir: ".agents/skills".to_string(),
            global_skills_dir: Some(GlobalSkillsDir::Home(".agents/skills".to_string())),
            detect: DetectionMethod::Always,
            universal: true,
        },
        AgentConfig {
            name: "bob".to_string(),
            display_name: "Bob".to_string(),
            skills_dir: ".agents/skills".to_string(),
            global_skills_dir: Some(GlobalSkillsDir::Home(".agents/skills".to_string())),
            detect: DetectionMethod::Always,
            universal: true,
        },
        AgentConfig {
            name: "goose".to_string(),
            display_name: "Goose".to_string(),
            skills_dir: ".agents/skills".to_string(),
            global_skills_dir: Some(GlobalSkillsDir::Home(".agents/skills".to_string())),
            detect: DetectionMethod::Always,
            universal: true,
        },
        AgentConfig {
            name: "opencode".to_string(),
            display_name: "OpenCode".to_string(),
            skills_dir: ".agents/skills".to_string(),
            global_skills_dir: Some(GlobalSkillsDir::Home(".agents/skills".to_string())),
            detect: DetectionMethod::Always,
            universal: true,
        },
        AgentConfig {
            name: "openhands".to_string(),
            display_name: "OpenHands".to_string(),
            skills_dir: ".agents/skills".to_string(),
            global_skills_dir: Some(GlobalSkillsDir::Home(".agents/skills".to_string())),
            detect: DetectionMethod::Always,
            universal: true,
        },
        AgentConfig {
            name: "letta".to_string(),
            display_name: "Letta".to_string(),
            skills_dir: ".agents/skills".to_string(),
            global_skills_dir: Some(GlobalSkillsDir::Home(".agents/skills".to_string())),
            detect: DetectionMethod::Always,
            universal: true,
        },
        AgentConfig {
            name: "factory".to_string(),
            display_name: "Factory".to_string(),
            skills_dir: ".agents/skills".to_string(),
            global_skills_dir: Some(GlobalSkillsDir::Home(".agents/skills".to_string())),
            detect: DetectionMethod::Always,
            universal: true,
        },
        AgentConfig {
            name: "firebender".to_string(),
            display_name: "Firebender".to_string(),
            skills_dir: ".agents/skills".to_string(),
            global_skills_dir: Some(GlobalSkillsDir::Home(".agents/skills".to_string())),
            detect: DetectionMethod::Always,
            universal: true,
        },
        AgentConfig {
            name: "mux".to_string(),
            display_name: "Mux".to_string(),
            skills_dir: ".agents/skills".to_string(),
            global_skills_dir: Some(GlobalSkillsDir::Home(".agents/skills".to_string())),
            detect: DetectionMethod::Always,
            universal: true,
        },
        AgentConfig {
            name: "ona".to_string(),
            display_name: "Ona".to_string(),
            skills_dir: ".agents/skills".to_string(),
            global_skills_dir: Some(GlobalSkillsDir::Home(".agents/skills".to_string())),
            detect: DetectionMethod::Always,
            universal: true,
        },
        AgentConfig {
            name: "spring-ai".to_string(),
            display_name: "Spring AI".to_string(),
            skills_dir: ".agents/skills".to_string(),
            global_skills_dir: Some(GlobalSkillsDir::Home(".agents/skills".to_string())),
            detect: DetectionMethod::Always,
            universal: true,
        },
        AgentConfig {
            name: "agentman".to_string(),
            display_name: "Agentman".to_string(),
            skills_dir: ".agents/skills".to_string(),
            global_skills_dir: Some(GlobalSkillsDir::Home(".agents/skills".to_string())),
            detect: DetectionMethod::Always,
            universal: true,
        },
        AgentConfig {
            name: "laravel-boost".to_string(),
            display_name: "Laravel Boost".to_string(),
            skills_dir: ".agents/skills".to_string(),
            global_skills_dir: Some(GlobalSkillsDir::Home(".agents/skills".to_string())),
            detect: DetectionMethod::Always,
            universal: true,
        },
        AgentConfig {
            name: "autohand".to_string(),
            display_name: "Autohand Code CLI".to_string(),
            skills_dir: ".agents/skills".to_string(),
            global_skills_dir: Some(GlobalSkillsDir::Home(".agents/skills".to_string())),
            detect: DetectionMethod::Always,
            universal: true,
        },
        AgentConfig {
            name: "mistral-vibe".to_string(),
            display_name: "Mistral AI Vibe".to_string(),
            skills_dir: ".agents/skills".to_string(),
            global_skills_dir: Some(GlobalSkillsDir::Home(".agents/skills".to_string())),
            detect: DetectionMethod::Always,
            universal: true,
        },
        AgentConfig {
            name: "pi".to_string(),
            display_name: "pi".to_string(),
            skills_dir: ".agents/skills".to_string(),
            global_skills_dir: Some(GlobalSkillsDir::Home(".agents/skills".to_string())),
            detect: DetectionMethod::Always,
            universal: true,
        },
        AgentConfig {
            name: "vt-code".to_string(),
            display_name: "VT Code".to_string(),
            skills_dir: ".agents/skills".to_string(),
            global_skills_dir: Some(GlobalSkillsDir::Home(".agents/skills".to_string())),
            detect: DetectionMethod::Always,
            universal: true,
        },
        AgentConfig {
            name: "command-code".to_string(),
            display_name: "Command Code".to_string(),
            skills_dir: ".agents/skills".to_string(),
            global_skills_dir: Some(GlobalSkillsDir::Home(".agents/skills".to_string())),
            detect: DetectionMethod::Always,
            universal: true,
        },
        AgentConfig {
            name: "qodo".to_string(),
            display_name: "Qodo".to_string(),
            skills_dir: ".agents/skills".to_string(),
            global_skills_dir: Some(GlobalSkillsDir::Home(".agents/skills".to_string())),
            detect: DetectionMethod::Always,
            universal: true,
        },
        AgentConfig {
            name: "piebald".to_string(),
            display_name: "Piebald".to_string(),
            skills_dir: ".agents/skills".to_string(),
            global_skills_dir: Some(GlobalSkillsDir::Home(".agents/skills".to_string())),
            detect: DetectionMethod::Always,
            universal: true,
        },
        AgentConfig {
            name: "snowflake-cortex-code".to_string(),
            display_name: "Snowflake Cortex Code".to_string(),
            skills_dir: ".agents/skills".to_string(),
            global_skills_dir: Some(GlobalSkillsDir::Home(".agents/skills".to_string())),
            detect: DetectionMethod::Always,
            universal: true,
        },
        AgentConfig {
            name: "databricks-genie-code".to_string(),
            display_name: "Databricks Genie Code".to_string(),
            skills_dir: ".agents/skills".to_string(),
            global_skills_dir: Some(GlobalSkillsDir::Home(".agents/skills".to_string())),
            detect: DetectionMethod::Always,
            universal: true,
        },
        AgentConfig {
            name: "emdash".to_string(),
            display_name: "Emdash".to_string(),
            skills_dir: ".agents/skills".to_string(),
            global_skills_dir: Some(GlobalSkillsDir::Home(".agents/skills".to_string())),
            detect: DetectionMethod::Always,
            universal: true,
        },
        AgentConfig {
            name: "antigravity".to_string(),
            display_name: "Antigravity".to_string(),
            skills_dir: ".agents/skills".to_string(),
            global_skills_dir: Some(GlobalSkillsDir::Home(".agents/skills".to_string())),
            detect: DetectionMethod::Always,
            universal: true,
        },
        AgentConfig {
            name: "zencoder".to_string(),
            display_name: "Zencoder".to_string(),
            skills_dir: ".agents/skills".to_string(),
            global_skills_dir: Some(GlobalSkillsDir::Home(".agents/skills".to_string())),
            detect: DetectionMethod::Always,
            universal: true,
        },
        AgentConfig {
            name: "cloudcode".to_string(),
            display_name: "CloudCode".to_string(),
            skills_dir: ".agents/skills".to_string(),
            global_skills_dir: Some(GlobalSkillsDir::Home(".agents/skills".to_string())),
            detect: DetectionMethod::Always,
            universal: true,
        },
        AgentConfig {
            name: "codespin".to_string(),
            display_name: "Codespin".to_string(),
            skills_dir: ".agents/skills".to_string(),
            global_skills_dir: Some(GlobalSkillsDir::Home(".agents/skills".to_string())),
            detect: DetectionMethod::Always,
            universal: true,
        },
        AgentConfig {
            name: "void".to_string(),
            display_name: "Void".to_string(),
            skills_dir: ".agents/skills".to_string(),
            global_skills_dir: Some(GlobalSkillsDir::Home(".agents/skills".to_string())),
            detect: DetectionMethod::Always,
            universal: true,
        },
        AgentConfig {
            name: "aide".to_string(),
            display_name: "Aide".to_string(),
            skills_dir: ".agents/skills".to_string(),
            global_skills_dir: Some(GlobalSkillsDir::Home(".agents/skills".to_string())),
            detect: DetectionMethod::Always,
            universal: true,
        },
        AgentConfig {
            name: "cody".to_string(),
            display_name: "Cody".to_string(),
            skills_dir: ".agents/skills".to_string(),
            global_skills_dir: Some(GlobalSkillsDir::Home(".agents/skills".to_string())),
            detect: DetectionMethod::Always,
            universal: true,
        },
        AgentConfig {
            name: "pear".to_string(),
            display_name: "Pear".to_string(),
            skills_dir: ".agents/skills".to_string(),
            global_skills_dir: Some(GlobalSkillsDir::Home(".agents/skills".to_string())),
            detect: DetectionMethod::Always,
            universal: true,
        },
    ]
}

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
pub fn derive_claude_profile_name(dir_name: &str) -> (String, String) {
    if dir_name == ".claude" {
        ("claude-code".to_string(), "Claude Code".to_string())
    } else {
        let suffix = dir_name.strip_prefix(".claude-").unwrap_or(dir_name);
        (
            format!("claude-{}", suffix),
            format!("Claude Code ({})", suffix),
        )
    }
}

/// Discover all Claude Code config profiles in the home directory.
pub fn discover_claude_profiles() -> Vec<AgentConfig> {
    let home = match home_dir() {
        Some(h) => h,
        None => return vec![],
    };

    let mut profiles = Vec::new();
    let mut seen_paths = std::collections::HashSet::new();

    if let Ok(entries) = std::fs::read_dir(&home) {
        for entry in entries.flatten() {
            let file_name = entry.file_name().to_string_lossy().to_string();
            if !file_name.starts_with(".claude") {
                continue;
            }
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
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

/// Returns all agents: dynamically discovered Claude profiles + static builtin agents.
pub fn get_all_agents() -> Vec<AgentConfig> {
    let mut all = discover_claude_profiles();
    all.extend(get_builtin_agents());
    all
}

/// Resolve the default agent target when no --agent flag is specified.
/// Prefers claude-shared, falls back to claude-code, then None.
pub fn resolve_default_agent(agents: &[AgentConfig]) -> Option<&AgentConfig> {
    agents.iter().find(|a| a.name == "claude-shared")
        .or_else(|| agents.iter().find(|a| a.name == "claude-code"))
}

/// Returns agents that are detected as installed on this system.
pub fn detect_installed_agents() -> Vec<AgentConfig> {
    get_all_agents().into_iter().filter(|a| a.is_installed()).collect()
}

/// Returns only non-universal agents (those with agent-specific skills dirs).
pub fn get_non_universal_agents() -> Vec<AgentConfig> {
    get_all_agents().into_iter().filter(|a| !a.universal).collect()
}

/// Returns only universal agents (those using .agents/skills).
pub fn get_universal_agents() -> Vec<AgentConfig> {
    get_all_agents().into_iter().filter(|a| a.universal).collect()
}

/// Check if an agent is universal (uses .agents/skills).
pub fn is_universal_agent(name: &str) -> bool {
    get_all_agents().iter().any(|a| a.name == name && a.universal)
}

/// Validate agent names against known agents. Returns (valid, invalid).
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