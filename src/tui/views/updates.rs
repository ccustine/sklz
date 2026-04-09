// Copyright 2026 Metastacks LLC
// SPDX-License-Identifier: Apache-2.0

//! List outdated skills. u to update one, U to update all.

use ratatui::crossterm::event::KeyCode;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, List, ListItem, ListState, Paragraph};

use crate::core::lock::{global_lock_path, read_global_lock, GlobalSkillEntry};
use crate::tui::theme;

/// An outdated skill entry.
struct OutdatedSkill {
    name: String,
    entry: GlobalSkillEntry,
}

pub struct UpdatesView {
    outdated: Vec<OutdatedSkill>,
    pub list_state: ListState,
    pub status_message: Option<String>,
}

impl UpdatesView {
    pub fn new() -> Self {
        Self {
            outdated: Vec::new(),
            list_state: ListState::default(),
            status_message: None,
        }
    }

    pub fn load(&mut self) {
        self.outdated.clear();
        self.status_message = None;

        // Load all skills from lock file; in a real implementation we'd
        // compare against remote hashes via the GitHub Trees API.
        // For now, we show all installed skills as "check pending".
        let lock_path = global_lock_path();
        if let Ok(lock) = read_global_lock(&lock_path) {
            for (name, entry) in &lock.skills {
                self.outdated.push(OutdatedSkill {
                    name: name.clone(),
                    entry: entry.clone(),
                });
            }
        }

        self.outdated.sort_by(|a, b| a.name.cmp(&b.name));

        if !self.outdated.is_empty() {
            self.list_state.select(Some(0));
        } else {
            self.list_state.select(None);
        }

        if self.outdated.is_empty() {
            self.status_message = Some("No skills in lock file. Install skills first.".to_string());
        } else {
            self.status_message = Some("Run 'sklz check' to check for updates.".to_string());
        }
    }

    pub fn handle_key(&mut self, key: KeyCode) {
        match key {
            KeyCode::Char('j') | KeyCode::Down => {
                if self.outdated.is_empty() {
                    return;
                }
                let i = self.list_state.selected().unwrap_or(0);
                self.list_state.select(Some((i + 1) % self.outdated.len()));
            }
            KeyCode::Char('k') | KeyCode::Up => {
                if self.outdated.is_empty() {
                    return;
                }
                let i = self.list_state.selected().unwrap_or(0);
                self.list_state.select(Some(
                    if i == 0 { self.outdated.len() - 1 } else { i - 1 },
                ));
            }
            KeyCode::Char('u') => {
                if let Some(idx) = self.list_state.selected() {
                    if let Some(skill) = self.outdated.get(idx) {
                        self.status_message = Some(format!(
                            "Update '{}' via CLI: sklz update {}",
                            skill.name, skill.entry.source
                        ));
                    }
                }
            }
            KeyCode::Char('U') => {
                self.status_message =
                    Some("Update all via CLI: sklz update".to_string());
            }
            KeyCode::Char('R') => {
                self.load();
                self.status_message = Some("Refreshed".to_string());
            }
            _ => {}
        }
    }

    pub fn render(&mut self, frame: &mut ratatui::Frame, area: Rect) {
        if self.outdated.is_empty() {
            let msg = if let Some(ref status) = self.status_message {
                status.clone()
            } else {
                "All skills are up to date.".to_string()
            };
            let para = Paragraph::new(format!(" {}", msg))
                .style(Style::new().fg(theme::MUTED))
                .block(
                    Block::bordered()
                        .title(" Updates ")
                        .border_style(Style::new().fg(theme::BORDER))
                        .style(Style::new().bg(theme::BG)),
                );
            frame.render_widget(para, area);
            return;
        }

        let items: Vec<ListItem> = self
            .outdated
            .iter()
            .map(|skill| {
                let ref_str = skill
                    .entry
                    .git_ref
                    .as_deref()
                    .unwrap_or("?");
                let hash_short = if skill.entry.skill_folder_hash.len() > 7 {
                    &skill.entry.skill_folder_hash[..7]
                } else {
                    &skill.entry.skill_folder_hash
                };
                let line = Line::from(vec![
                    Span::styled(
                        format!(" {} ", skill.name),
                        Style::new().fg(theme::FG_BRIGHT),
                    ),
                    Span::styled(
                        format!("{}@{}", ref_str, hash_short),
                        Style::new().fg(theme::MUTED),
                    ),
                    Span::styled(
                        format!("  from {}", skill.entry.source),
                        Style::new().fg(theme::CYAN),
                    ),
                ]);
                ListItem::new(line)
            })
            .collect();

        let title = if let Some(ref msg) = self.status_message {
            format!(" Updates ({}) - {} ", self.outdated.len(), msg)
        } else {
            format!(" Updates ({}) ", self.outdated.len())
        };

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

        frame.render_stateful_widget(list, area, &mut self.list_state);
    }
}