// Copyright 2026 Metastacks LLC
// SPDX-License-Identifier: Apache-2.0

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

/// What kind of integration component this is.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ComponentKind {
    Skill,
    Hook,
    Agent,
    McpServer,
    LspServer,
    Command,
    OutputStyle,
    Executable,
}

impl std::fmt::Display for ComponentKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ComponentKind::Skill => write!(f, "skill"),
            ComponentKind::Hook => write!(f, "hook"),
            ComponentKind::Agent => write!(f, "agent"),
            ComponentKind::McpServer => write!(f, "mcp-server"),
            ComponentKind::LspServer => write!(f, "lsp-server"),
            ComponentKind::Command => write!(f, "command"),
            ComponentKind::OutputStyle => write!(f, "output-style"),
            ComponentKind::Executable => write!(f, "executable"),
        }
    }
}

/// Where a component comes from.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ComponentSource {
    Standalone { source: String },
    Plugin { plugin_name: String, marketplace: Option<String> },
}

/// A unified view of any installed component.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComponentInfo {
    pub name: String,
    pub kind: ComponentKind,
    pub source: ComponentSource,
    pub profile: String,
    pub path: std::path::PathBuf,
    pub version: Option<String>,
}

/// Result of a security scan on a full plugin.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginScanResult {
    pub plugin_name: String,
    pub passed: bool,
    pub skill_results: Vec<ScanResult>,
    pub hook_checks: Vec<ScanCheck>,
    pub mcp_checks: Vec<ScanCheck>,
    pub agent_checks: Vec<ScanCheck>,
    pub executable_checks: Vec<ScanCheck>,
}