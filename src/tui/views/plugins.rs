// Copyright 2026 Metastacks LLC
// SPDX-License-Identifier: Apache-2.0

//! Browse installed Claude Code plugins with list + detail pane.

use ratatui::crossterm::event::KeyCode;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, List, ListItem, ListState, Paragraph, Wrap};

use crate::core::claude_plugins::{self, ClaudeProfile};
use crate::core::plugin;
use crate::tui::theme;

/// A resolved plugin entry for display in the TUI.
struct PluginEntry {
    name: String,
    version: Option<String>,
    marketplace: Option<String>,
    profile: String,
    install_path: std::path::PathBuf,
    description: Option<String>,
    skills: Vec<String>,
    hooks: Vec<String>,
    mcp_servers: Vec<String>,
    agents: Vec<String>,
    commands: Vec<String>,
    is_local: bool,
}

pub struct PluginsView {
    plugins: Vec<PluginEntry>,
    pub list_state: ListState,
}

impl PluginsView {
    pub fn new() -> Self {
        Self {
            plugins: Vec::new(),
            list_state: ListState::default(),
        }
    }

    pub fn load(&mut self) {
        self.plugins.clear();

        let profiles = claude_plugins::discover_profiles();

        for profile in &profiles {
            self.load_installed_plugins(profile);
            self.load_local_plugins(profile);
        }

        // Sort by name, then profile
        self.plugins.sort_by(|a, b| {
            a.name.cmp(&b.name).then(a.profile.cmp(&b.profile))
        });

        if !self.plugins.is_empty() {
            self.list_state.select(Some(0));
        } else {
            self.list_state.select(None);
        }
    }

    fn load_installed_plugins(&mut self, profile: &ClaudeProfile) {
        let installed = match claude_plugins::read_installed_plugins(profile) {
            Ok(f) => f,
            Err(_) => return,
        };

        for (key, entries) in &installed.plugins {
            let (plugin_name, marketplace) = claude_plugins::parse_plugin_key(key);

            let first = match entries.first() {
                Some(e) => e,
                None => continue,
            };

            let install_path = std::path::PathBuf::from(&first.install_path);

            let (description, skills, hooks, mcp_servers, agents, commands) =
                if install_path.exists() {
                    resolve_plugin_components(&install_path)
                } else {
                    (None, vec![], vec![], vec![], vec![], vec![])
                };

            self.plugins.push(PluginEntry {
                name: plugin_name,
                version: Some(first.version.clone()),
                marketplace,
                profile: profile.name.clone(),
                install_path,
                description,
                skills,
                hooks,
                mcp_servers,
                agents,
                commands,
                is_local: false,
            });
        }
    }

    fn load_local_plugins(&mut self, profile: &ClaudeProfile) {
        let local_dir = profile.plugin_local_dir();
        if !local_dir.is_dir() {
            return;
        }

        let entries = match std::fs::read_dir(&local_dir) {
            Ok(e) => e,
            Err(_) => return,
        };

        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_dir() || !plugin::is_plugin_dir(&path) {
                continue;
            }

            let (description, skills, hooks, mcp_servers, agents, commands) =
                resolve_plugin_components(&path);

            let (name, version) = match plugin::read_plugin_manifest(&path) {
                Ok(manifest) => (manifest.name, manifest.version),
                Err(_) => {
                    let dir_name = entry.file_name().to_string_lossy().to_string();
                    (dir_name, None)
                }
            };

            self.plugins.push(PluginEntry {
                name,
                version,
                marketplace: None,
                profile: profile.name.clone(),
                install_path: path,
                description,
                skills,
                hooks,
                mcp_servers,
                agents,
                commands,
                is_local: true,
            });
        }
    }

    pub fn handle_key(&mut self, key: KeyCode) {
        match key {
            KeyCode::Char('j') | KeyCode::Down => {
                if self.plugins.is_empty() {
                    return;
                }
                let i = self.list_state.selected().unwrap_or(0);
                self.list_state.select(Some((i + 1) % self.plugins.len()));
            }
            KeyCode::Char('k') | KeyCode::Up => {
                if self.plugins.is_empty() {
                    return;
                }
                let i = self.list_state.selected().unwrap_or(0);
                self.list_state.select(Some(
                    if i == 0 { self.plugins.len() - 1 } else { i - 1 },
                ));
            }
            KeyCode::Char('R') => {
                self.load();
            }
            _ => {}
        }
    }

    pub fn render(&mut self, frame: &mut ratatui::Frame, area: Rect) {
        if self.plugins.is_empty() {
            let msg = Paragraph::new(" No plugins found. Plugins are managed by Claude Code.")
                .style(Style::new().fg(theme::MUTED))
                .block(
                    Block::bordered()
                        .title(" Plugins ")
                        .border_style(Style::new().fg(theme::BORDER))
                        .style(Style::new().bg(theme::BG)),
                );
            frame.render_widget(msg, area);
            return;
        }

        // 50/50 split: list | detail
        let [list_area, detail_area] = Layout::horizontal([
            Constraint::Percentage(50),
            Constraint::Percentage(50),
        ])
        .areas(area);

        // Plugin list
        let items: Vec<ListItem> = self
            .plugins
            .iter()
            .map(|p| {
                let version_str = p.version.as_deref().unwrap_or("?");
                let source_hint = if p.is_local {
                    " (local)"
                } else {
                    ""
                };
                let line = Line::from(vec![
                    Span::styled(
                        format!(" {} ", p.name),
                        Style::new().fg(theme::FG_BRIGHT),
                    ),
                    Span::styled(
                        format!("v{}{}", version_str, source_hint),
                        Style::new().fg(theme::MUTED),
                    ),
                ]);
                ListItem::new(line)
            })
            .collect();

        let title = format!(" Plugins ({}) ", self.plugins.len());

        let list = List::new(items)
            .block(
                Block::bordered()
                    .title(title)
                    .border_style(Style::new().fg(theme::BORDER))
                    .style(Style::new().bg(theme::BG)),
            )
            .highlight_style(
                Style::new()
                    .bg(theme::SELECTION)
                    .add_modifier(Modifier::BOLD),
            );

        frame.render_stateful_widget(list, list_area, &mut self.list_state);

        // Detail pane
        if let Some(idx) = self.list_state.selected() {
            if let Some(p) = self.plugins.get(idx) {
                render_plugin_detail(frame, detail_area, p);
            }
        } else {
            let empty = Paragraph::new(" Select a plugin to view details")
                .style(Style::new().fg(theme::MUTED))
                .block(
                    Block::bordered()
                        .border_style(Style::new().fg(theme::BORDER))
                        .style(Style::new().bg(theme::BG)),
                );
            frame.render_widget(empty, detail_area);
        }
    }
}

/// Resolve plugin components from an install path, returning
/// (description, skills, hooks, mcp_servers, agents, commands).
fn resolve_plugin_components(
    path: &std::path::Path,
) -> (Option<String>, Vec<String>, Vec<String>, Vec<String>, Vec<String>, Vec<String>) {
    match plugin::resolve_plugin(path) {
        Ok(resolved) => {
            let description = resolved.manifest.description.clone();

            let skills: Vec<String> = resolved
                .skills
                .iter()
                .map(|s| s.meta.name.clone())
                .collect();

            let hooks: Vec<String> = resolved
                .hooks
                .as_ref()
                .map(|h| h.hooks.keys().cloned().collect())
                .unwrap_or_default();

            let mcp_servers = resolved.mcp_server_names.clone();

            let agents: Vec<String> = resolved
                .agents
                .iter()
                .map(|a| a.name.clone())
                .collect();

            let commands = resolved.commands.clone();

            (description, skills, hooks, mcp_servers, agents, commands)
        }
        Err(_) => (None, vec![], vec![], vec![], vec![], vec![]),
    }
}

/// Render the detail pane for a selected plugin.
fn render_plugin_detail(frame: &mut ratatui::Frame, area: Rect, p: &PluginEntry) {
    let mut lines = Vec::new();

    // Name
    lines.push(Line::from(Span::styled(
        format!(" {}", p.name),
        Style::new().fg(theme::CYAN).add_modifier(Modifier::BOLD),
    )));
    lines.push(Line::from(""));

    // Version
    if let Some(ref version) = p.version {
        lines.push(Line::from(vec![
            Span::styled("  Version:     ", Style::new().fg(theme::MUTED)),
            Span::styled(format!("v{}", version), Style::new().fg(theme::GREEN)),
        ]));
    }

    // Marketplace or local
    let source_label = if p.is_local {
        "local".to_string()
    } else {
        p.marketplace.clone().unwrap_or_else(|| "unknown".to_string())
    };
    lines.push(Line::from(vec![
        Span::styled("  Source:      ", Style::new().fg(theme::MUTED)),
        Span::styled(source_label, Style::new().fg(theme::FG)),
    ]));

    // Profile
    lines.push(Line::from(vec![
        Span::styled("  Profile:     ", Style::new().fg(theme::MUTED)),
        Span::styled(p.profile.clone(), Style::new().fg(theme::FG)),
    ]));

    // Install path
    lines.push(Line::from(vec![
        Span::styled("  Path:        ", Style::new().fg(theme::MUTED)),
        Span::styled(
            p.install_path.display().to_string(),
            Style::new().fg(theme::MUTED),
        ),
    ]));

    lines.push(Line::from(""));

    // Description
    if let Some(ref desc) = p.description {
        lines.push(Line::from(vec![
            Span::styled("  ", Style::new().fg(theme::FG)),
            Span::styled(desc.clone(), Style::new().fg(theme::FG)),
        ]));
        lines.push(Line::from(""));
    }

    // Skills
    if !p.skills.is_empty() {
        lines.push(Line::from(Span::styled(
            format!("  Skills ({})", p.skills.len()),
            Style::new().fg(theme::BLUE).add_modifier(Modifier::BOLD),
        )));
        for skill in &p.skills {
            lines.push(Line::from(vec![
                Span::styled("    - ", Style::new().fg(theme::MUTED)),
                Span::styled(skill.clone(), Style::new().fg(theme::FG_BRIGHT)),
            ]));
        }
        lines.push(Line::from(""));
    }

    // Hooks
    if !p.hooks.is_empty() {
        lines.push(Line::from(Span::styled(
            format!("  Hooks ({})", p.hooks.len()),
            Style::new().fg(theme::BLUE).add_modifier(Modifier::BOLD),
        )));
        for hook in &p.hooks {
            lines.push(Line::from(vec![
                Span::styled("    - ", Style::new().fg(theme::MUTED)),
                Span::styled(hook.clone(), Style::new().fg(theme::FG_BRIGHT)),
            ]));
        }
        lines.push(Line::from(""));
    }

    // MCP Servers
    if !p.mcp_servers.is_empty() {
        lines.push(Line::from(Span::styled(
            format!("  MCP Servers ({})", p.mcp_servers.len()),
            Style::new().fg(theme::BLUE).add_modifier(Modifier::BOLD),
        )));
        for server in &p.mcp_servers {
            lines.push(Line::from(vec![
                Span::styled("    - ", Style::new().fg(theme::MUTED)),
                Span::styled(server.clone(), Style::new().fg(theme::FG_BRIGHT)),
            ]));
        }
        lines.push(Line::from(""));
    }

    // Agents
    if !p.agents.is_empty() {
        lines.push(Line::from(Span::styled(
            format!("  Agents ({})", p.agents.len()),
            Style::new().fg(theme::BLUE).add_modifier(Modifier::BOLD),
        )));
        for agent in &p.agents {
            lines.push(Line::from(vec![
                Span::styled("    - ", Style::new().fg(theme::MUTED)),
                Span::styled(agent.clone(), Style::new().fg(theme::FG_BRIGHT)),
            ]));
        }
        lines.push(Line::from(""));
    }

    // Commands
    if !p.commands.is_empty() {
        lines.push(Line::from(Span::styled(
            format!("  Commands ({})", p.commands.len()),
            Style::new().fg(theme::BLUE).add_modifier(Modifier::BOLD),
        )));
        for cmd in &p.commands {
            lines.push(Line::from(vec![
                Span::styled("    - ", Style::new().fg(theme::MUTED)),
                Span::styled(cmd.clone(), Style::new().fg(theme::FG_BRIGHT)),
            ]));
        }
    }

    let paragraph = Paragraph::new(lines)
        .wrap(Wrap { trim: false })
        .block(
            Block::bordered()
                .title(format!(" {} ", p.name))
                .border_style(Style::new().fg(theme::BORDER))
                .style(Style::new().bg(theme::BG)),
        );

    frame.render_widget(paragraph, area);
}
