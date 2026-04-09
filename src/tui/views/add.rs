// Copyright 2026 Metastacks LLC
// SPDX-License-Identifier: Apache-2.0

//! Search input + results view. Search for skills to install.

use ratatui::crossterm::event::KeyCode;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, List, ListItem, ListState, Paragraph};

use crate::tui::theme;

/// A search result entry.
#[derive(Clone)]
struct SearchResult {
    name: String,
    description: String,
    source: String,
}

pub struct AddView {
    pub input: String,
    pub input_focused: bool,
    results: Vec<SearchResult>,
    pub list_state: ListState,
    pub status_message: Option<String>,
    pub loading: bool,
}

impl AddView {
    pub fn new() -> Self {
        Self {
            input: String::new(),
            input_focused: false,
            results: Vec::new(),
            list_state: ListState::default(),
            status_message: None,
            loading: false,
        }
    }

    pub fn load(&mut self) {
        // Nothing to preload - search is user-driven
    }

    pub fn handle_key(&mut self, key: KeyCode) {
        if self.input_focused {
            match key {
                KeyCode::Esc => {
                    self.input_focused = false;
                }
                KeyCode::Enter => {
                    self.input_focused = false;
                    if !self.input.is_empty() {
                        self.perform_search();
                    }
                }
                KeyCode::Char(c) => {
                    self.input.push(c);
                }
                KeyCode::Backspace => {
                    self.input.pop();
                }
                _ => {}
            }
            return;
        }

        match key {
            KeyCode::Char('i') => {
                self.input_focused = true;
            }
            KeyCode::Char('j') | KeyCode::Down => {
                if self.results.is_empty() {
                    return;
                }
                let i = self.list_state.selected().unwrap_or(0);
                self.list_state.select(Some((i + 1) % self.results.len()));
            }
            KeyCode::Char('k') | KeyCode::Up => {
                if self.results.is_empty() {
                    return;
                }
                let i = self.list_state.selected().unwrap_or(0);
                self.list_state.select(Some(
                    if i == 0 { self.results.len() - 1 } else { i - 1 },
                ));
            }
            KeyCode::Enter => {
                if let Some(idx) = self.list_state.selected() {
                    if let Some(result) = self.results.get(idx) {
                        self.status_message = Some(format!(
                            "Install '{}' via CLI: sklz add {}",
                            result.name, result.source
                        ));
                    }
                }
            }
            _ => {}
        }
    }

    fn perform_search(&mut self) {
        // For now, show a message that search requires network.
        // The actual search would call the skills.sh API or GitHub API.
        self.results.clear();
        self.status_message = Some(format!(
            "Search for '{}' - use CLI: sklz find {}",
            self.input, self.input
        ));
        self.list_state.select(None);
    }

    pub fn render(&mut self, frame: &mut ratatui::Frame, area: Rect) {
        let [input_area, results_area] = Layout::vertical([
            Constraint::Length(3),
            Constraint::Fill(1),
        ])
        .areas(area);

        // Input field
        let border_color = if self.input_focused { theme::BLUE } else { theme::BORDER };
        let display_text = if self.input.is_empty() {
            if self.input_focused {
                "_".to_string()
            } else {
                "Press 'i' to search for skills...".to_string()
            }
        } else if self.input_focused {
            format!("{}_", self.input)
        } else {
            self.input.clone()
        };

        let input_style = if self.input.is_empty() && !self.input_focused {
            Style::new().fg(theme::MUTED)
        } else {
            Style::new().fg(theme::FG_BRIGHT)
        };

        let input = Paragraph::new(format!(" {}", display_text))
            .style(input_style)
            .block(
                Block::bordered()
                    .title(" Search Skills ")
                    .border_style(Style::new().fg(border_color))
                    .style(Style::new().bg(theme::BG)),
            );
        frame.render_widget(input, input_area);

        // Results or status
        if self.results.is_empty() {
            let msg = if let Some(ref status) = self.status_message {
                status.clone()
            } else if self.loading {
                "Searching...".to_string()
            } else {
                "Enter a query and press Enter to search.\nSearch skills.sh and GitHub for agent skills.".to_string()
            };

            let results = Paragraph::new(format!(" {}", msg))
                .style(Style::new().fg(theme::MUTED))
                .block(
                    Block::bordered()
                        .title(" Results ")
                        .border_style(Style::new().fg(theme::BORDER))
                        .style(Style::new().bg(theme::BG)),
                );
            frame.render_widget(results, results_area);
        } else {
            let items: Vec<ListItem> = self
                .results
                .iter()
                .map(|r| {
                    let line = Line::from(vec![
                        Span::styled(
                            format!(" {} ", r.name),
                            Style::new().fg(theme::FG_BRIGHT),
                        ),
                        Span::styled(&r.description, Style::new().fg(theme::MUTED)),
                    ]);
                    ListItem::new(line)
                })
                .collect();

            let title = if let Some(ref msg) = self.status_message {
                format!(" Results ({}) - {} ", self.results.len(), msg)
            } else {
                format!(" Results ({}) ", self.results.len())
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

            frame.render_stateful_widget(list, results_area, &mut self.list_state);
        }
    }
}