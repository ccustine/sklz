// Copyright 2026 Metastacks LLC
// SPDX-License-Identifier: Apache-2.0

//! Agent configuration view - list detected agents with paths.

use ratatui::crossterm::event::KeyCode;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, List, ListItem, ListState, Paragraph, Wrap};

use crate::core::agents::{AgentConfig, detect_installed_agents, get_all_agents};
use crate::tui::theme;

/// Agent info for display.
struct AgentEntry {
    config: AgentConfig,
    installed: bool,
}

pub struct AgentsView {
    agents: Vec<AgentEntry>,
    pub list_state: ListState,
    pub show_all: bool,
}

impl AgentsView {
    pub fn new() -> Self {
        Self {
            agents: Vec::new(),
            list_state: ListState::default(),
            show_all: false,
        }
    }

    pub fn load(&mut self) {
        self.agents.clear();

        let all = get_all_agents();
        let installed = detect_installed_agents();
        let installed_names: std::collections::HashSet<String> =
            installed.iter().map(|a| a.name.clone()).collect();

        for agent in all {
            let is_installed = installed_names.contains(&agent.name);
            if self.show_all || is_installed {
                self.agents.push(AgentEntry {
                    config: agent,
                    installed: is_installed,
                });
            }
        }

        // Sort: installed first, then alphabetical
        self.agents.sort_by(|a, b| {
            b.installed
                .cmp(&a.installed)
                .then(a.config.display_name.cmp(&b.config.display_name))
        });

        if !self.agents.is_empty() {
            self.list_state.select(Some(0));
        }
    }

    pub fn handle_key(&mut self, key: KeyCode) {
        match key {
            KeyCode::Char('j') | KeyCode::Down => {
                if self.agents.is_empty() {
                    return;
                }
                let i = self.list_state.selected().unwrap_or(0);
                self.list_state.select(Some((i + 1) % self.agents.len()));
            }
            KeyCode::Char('k') | KeyCode::Up => {
                if self.agents.is_empty() {
                    return;
                }
                let i = self.list_state.selected().unwrap_or(0);
                self.list_state.select(Some(
                    if i == 0 { self.agents.len() - 1 } else { i - 1 },
                ));
            }
            KeyCode::Char('a') => {
                self.show_all = !self.show_all;
                self.load();
            }
            KeyCode::Char('R') => {
                self.load();
            }
            _ => {}
        }
    }

    pub fn render(&mut self, frame: &mut ratatui::Frame, area: Rect) {
        if self.agents.is_empty() {
            let para = Paragraph::new(" No agents detected.")
                .style(Style::new().fg(theme::MUTED))
                .block(
                    Block::bordered()
                        .title(" Agents ")
                        .border_style(Style::new().fg(theme::BORDER))
                        .style(Style::new().bg(theme::BG)),
                );
            frame.render_widget(para, area);
            return;
        }

        // Split: list | detail
        let [list_area, detail_area] = Layout::horizontal([
            Constraint::Percentage(40),
            Constraint::Percentage(60),
        ])
        .areas(area);

        // Agent list
        let items: Vec<ListItem> = self
            .agents
            .iter()
            .map(|entry| {
                let status = if entry.installed {
                    Span::styled(" * ", Style::new().fg(theme::GREEN))
                } else {
                    Span::styled(" o ", Style::new().fg(theme::MUTED))
                };
                let name_style = if entry.installed {
                    Style::new().fg(theme::FG_BRIGHT)
                } else {
                    Style::new().fg(theme::MUTED)
                };
                let line = Line::from(vec![
                    status,
                    Span::styled(entry.config.display_name.clone(), name_style),
                ]);
                ListItem::new(line)
            })
            .collect();

        let toggle_hint = if self.show_all {
            "showing all"
        } else {
            "installed only"
        };
        let title = format!(
            " Agents ({}) - {} [a] toggle ",
            self.agents.len(),
            toggle_hint
        );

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
            if let Some(entry) = self.agents.get(idx) {
                render_agent_detail(frame, detail_area, entry);
            }
        }
    }

    pub fn detected_count(&self) -> usize {
        self.agents.iter().filter(|a| a.installed).count()
    }
}

fn render_agent_detail(frame: &mut ratatui::Frame, area: Rect, entry: &AgentEntry) {
    let mut lines = Vec::new();

    lines.push(Line::from(Span::styled(
        format!(" {}", entry.config.display_name),
        Style::new().fg(theme::BLUE).add_modifier(Modifier::BOLD),
    )));
    lines.push(Line::from(""));

    // Status
    let (status_text, status_color) = if entry.installed {
        ("Installed", theme::GREEN)
    } else {
        ("Not detected", theme::MUTED)
    };
    lines.push(Line::from(vec![
        Span::styled("  Status:     ", Style::new().fg(theme::MUTED)),
        Span::styled(status_text, Style::new().fg(status_color)),
    ]));

    // ID
    lines.push(Line::from(vec![
        Span::styled("  ID:         ", Style::new().fg(theme::MUTED)),
        Span::styled(entry.config.name.clone(), Style::new().fg(theme::FG_BRIGHT)),
    ]));

    // Skills dir
    lines.push(Line::from(vec![
        Span::styled("  Skills dir: ", Style::new().fg(theme::MUTED)),
        Span::styled(entry.config.skills_dir.clone(), Style::new().fg(theme::FG)),
    ]));

    // Global path
    if let Some(global_path) = entry.config.global_skills_path() {
        lines.push(Line::from(vec![
            Span::styled("  Global:     ", Style::new().fg(theme::MUTED)),
            Span::styled(
                global_path.display().to_string(),
                Style::new().fg(theme::FG),
            ),
        ]));
    }

    // Universal flag
    let universal = if entry.config.universal {
        "Yes (uses .agents/skills)"
    } else {
        "No (agent-specific dir)"
    };
    lines.push(Line::from(vec![
        Span::styled("  Universal:  ", Style::new().fg(theme::MUTED)),
        Span::styled(universal, Style::new().fg(theme::FG)),
    ]));

    let paragraph = Paragraph::new(lines)
        .wrap(Wrap { trim: false })
        .block(
            Block::bordered()
                .title(format!(" {} ", entry.config.display_name))
                .border_style(Style::new().fg(theme::BORDER))
                .style(Style::new().bg(theme::BG)),
        );

    frame.render_widget(paragraph, area);
}