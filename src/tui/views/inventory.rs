// Copyright 2026 Metastacks LLC
// SPDX-License-Identifier: Apache-2.0

//! Holistic inventory view showing all Claude Code integrations.

use ratatui::crossterm::event::KeyCode;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph, Wrap};

use crate::core::claude_plugins;
use crate::core::lock;
use crate::core::plugin;
use crate::tui::theme;

/// Summary data for a single profile.
struct ProfileSummary {
    name: String,
    plugin_count: usize,
    local_plugin_count: usize,
    marketplace_count: usize,
    plugin_names: Vec<String>,
    local_plugin_names: Vec<String>,
    marketplace_names: Vec<String>,
}

pub struct InventoryView {
    profiles: Vec<ProfileSummary>,
    standalone_skill_count: usize,
    standalone_skill_names: Vec<String>,
    scroll_offset: u16,
}

impl InventoryView {
    pub fn new() -> Self {
        Self {
            profiles: Vec::new(),
            standalone_skill_count: 0,
            standalone_skill_names: Vec::new(),
            scroll_offset: 0,
        }
    }

    pub fn load(&mut self) {
        self.profiles.clear();
        self.standalone_skill_count = 0;
        self.standalone_skill_names.clear();
        self.scroll_offset = 0;

        let profiles = claude_plugins::discover_profiles();

        for profile in &profiles {
            let summary = collect_profile_summary(profile);
            self.profiles.push(summary);
        }

        // Standalone skills from global lock file
        let lock_path = lock::global_lock_path();
        if let Ok(global_lock) = lock::read_global_lock(&lock_path) {
            let standalone: Vec<String> = global_lock
                .skills
                .iter()
                .filter(|(_, entry)| entry.plugin_name.is_none())
                .map(|(name, _)| name.clone())
                .collect();
            self.standalone_skill_count = standalone.len();
            self.standalone_skill_names = standalone;
        }
    }

    pub fn handle_key(&mut self, key: KeyCode) {
        match key {
            KeyCode::Char('j') | KeyCode::Down => {
                self.scroll_offset = self.scroll_offset.saturating_add(1);
            }
            KeyCode::Char('k') | KeyCode::Up => {
                self.scroll_offset = self.scroll_offset.saturating_sub(1);
            }
            KeyCode::Char('R') => {
                self.load();
            }
            _ => {}
        }
    }

    pub fn render(&mut self, frame: &mut ratatui::Frame, area: Rect) {
        let mut lines: Vec<Line> = Vec::new();

        lines.push(Line::from(Span::styled(
            " Claude Code Integration Inventory",
            Style::new().fg(theme::BLUE).add_modifier(Modifier::BOLD),
        )));
        lines.push(Line::from(""));

        if self.profiles.is_empty() && self.standalone_skill_count == 0 {
            lines.push(Line::from(Span::styled(
                "  No integrations found.",
                Style::new().fg(theme::MUTED),
            )));
        } else {
            // Per-profile summaries
            for profile in &self.profiles {
                let total = profile.plugin_count
                    + profile.local_plugin_count
                    + profile.marketplace_count;

                lines.push(Line::from(Span::styled(
                    format!(" {} ({} items)", profile.name, total),
                    Style::new().fg(theme::CYAN).add_modifier(Modifier::BOLD),
                )));
                lines.push(Line::from(""));

                // Plugins
                if profile.plugin_count > 0 {
                    lines.push(Line::from(vec![
                        Span::styled("  Plugins:        ", Style::new().fg(theme::MUTED)),
                        Span::styled(
                            format!("{}", profile.plugin_count),
                            Style::new().fg(theme::GREEN),
                        ),
                    ]));
                    for name in &profile.plugin_names {
                        lines.push(Line::from(vec![
                            Span::styled("    - ", Style::new().fg(theme::MUTED)),
                            Span::styled(name.clone(), Style::new().fg(theme::FG)),
                        ]));
                    }
                }

                // Local plugins
                if profile.local_plugin_count > 0 {
                    lines.push(Line::from(vec![
                        Span::styled("  Local Plugins:  ", Style::new().fg(theme::MUTED)),
                        Span::styled(
                            format!("{}", profile.local_plugin_count),
                            Style::new().fg(theme::GREEN),
                        ),
                    ]));
                    for name in &profile.local_plugin_names {
                        lines.push(Line::from(vec![
                            Span::styled("    - ", Style::new().fg(theme::MUTED)),
                            Span::styled(name.clone(), Style::new().fg(theme::FG)),
                        ]));
                    }
                }

                // Marketplaces
                if profile.marketplace_count > 0 {
                    lines.push(Line::from(vec![
                        Span::styled("  Marketplaces:   ", Style::new().fg(theme::MUTED)),
                        Span::styled(
                            format!("{}", profile.marketplace_count),
                            Style::new().fg(theme::GREEN),
                        ),
                    ]));
                    for name in &profile.marketplace_names {
                        lines.push(Line::from(vec![
                            Span::styled("    - ", Style::new().fg(theme::MUTED)),
                            Span::styled(name.clone(), Style::new().fg(theme::FG)),
                        ]));
                    }
                }

                lines.push(Line::from(""));
            }

            // Standalone skills section
            if self.standalone_skill_count > 0 {
                lines.push(Line::from(Span::styled(
                    format!(" Standalone Skills ({})", self.standalone_skill_count),
                    Style::new().fg(theme::CYAN).add_modifier(Modifier::BOLD),
                )));
                lines.push(Line::from(""));
                for name in &self.standalone_skill_names {
                    lines.push(Line::from(vec![
                        Span::styled("    - ", Style::new().fg(theme::MUTED)),
                        Span::styled(name.clone(), Style::new().fg(theme::FG)),
                    ]));
                }
                lines.push(Line::from(""));
            }
        }

        // Footer hint
        lines.push(Line::from(Span::styled(
            "  j/k to scroll, R to refresh",
            Style::new().fg(theme::MUTED),
        )));

        let paragraph = Paragraph::new(lines)
            .wrap(Wrap { trim: false })
            .scroll((self.scroll_offset, 0))
            .block(
                Block::bordered()
                    .title(" Inventory ")
                    .border_style(Style::new().fg(theme::BORDER))
                    .style(Style::new().bg(theme::BG)),
            );

        frame.render_widget(paragraph, area);
    }
}

/// Collect summary counts for a single Claude Code profile.
fn collect_profile_summary(profile: &claude_plugins::ClaudeProfile) -> ProfileSummary {
    // Installed plugins
    let installed = claude_plugins::read_installed_plugins(profile)
        .unwrap_or_else(|_| claude_plugins::InstalledPluginsFile {
            version: 2,
            plugins: std::collections::BTreeMap::new(),
        });

    let mut plugin_names: Vec<String> = installed
        .plugins
        .keys()
        .map(|k| {
            let (name, _) = claude_plugins::parse_plugin_key(k);
            name
        })
        .collect();
    plugin_names.sort();

    // Local plugins
    let mut local_plugin_names = Vec::new();
    let local_dir = profile.plugin_local_dir();
    if local_dir.is_dir() {
        if let Ok(entries) = std::fs::read_dir(&local_dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() && plugin::is_plugin_dir(&path) {
                    let name = match plugin::read_plugin_manifest(&path) {
                        Ok(m) => m.name,
                        Err(_) => entry.file_name().to_string_lossy().to_string(),
                    };
                    local_plugin_names.push(name);
                }
            }
        }
    }
    local_plugin_names.sort();

    // Marketplaces
    let known_mp = claude_plugins::read_known_marketplaces(profile)
        .unwrap_or_else(|_| {
            claude_plugins::KnownMarketplacesFile(std::collections::BTreeMap::new())
        });
    let mut marketplace_names: Vec<String> = known_mp.0.keys().cloned().collect();
    marketplace_names.sort();

    ProfileSummary {
        name: profile.name.clone(),
        plugin_count: plugin_names.len(),
        local_plugin_count: local_plugin_names.len(),
        marketplace_count: marketplace_names.len(),
        plugin_names,
        local_plugin_names,
        marketplace_names,
    }
}
