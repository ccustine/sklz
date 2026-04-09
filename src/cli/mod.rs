// Copyright 2026 Metastacks LLC
// SPDX-License-Identifier: Apache-2.0

pub mod output;
pub mod init;
pub mod list;
pub mod scan;
pub mod add;
pub mod remove;
pub mod check;
pub mod update;
pub mod find;
pub mod install;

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

        /// Search all known agent locations for a skill by name and scan each instance
        #[arg(short, long)]
        name: Option<String>,
    },
}

pub async fn dispatch(cli: SklzCli) -> Result<()> {
    match cli.command.unwrap() {
        Command::Init { name } => {
            init::run_init(name.as_deref())
        }
        Command::List { global, agent, json } => {
            list::run_list(global, &agent, json)
        }
        Command::Scan { path, name } => {
            if let Some(n) = name {
                scan::run_scan_by_name(&n)
            } else {
                scan::run_scan(path.as_deref())
            }
        }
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
            }).await
        }
        Command::Remove { global, agent, skill, yes, all } => {
            remove::run_remove(global, &agent, &skill, yes, all)
        }
        Command::Check => {
            check::run_check().await
        }
        Command::Update => {
            update::run_update().await
        }
        Command::Find { query } => {
            find::run_find(query.as_deref()).await
        }
        Command::Install { source: Some(src), global, agent, yes } => {
            add::run_add(add::AddOptions {
                source: src,
                global,
                agent_filter: agent,
                skill_filter: vec![],
                list_only: false,
                yes,
                copy: false,
                all: false,
                full_depth: false,
                no_scan: false,
            }).await
        }
        Command::Install { source: None, global, agent, yes } => {
            install::run_install_from_lock(global, &agent, yes)
        }
    }
}