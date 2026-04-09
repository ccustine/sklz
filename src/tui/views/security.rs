// Copyright 2026 Metastacks LLC
// SPDX-License-Identifier: Apache-2.0

//! Security scan results view.

use ratatui::crossterm::event::KeyCode;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, List, ListItem, ListState, Paragraph, Wrap};

use crate::core::agents::detect_installed_agents;
use crate::core::installer::{list_installed_skills, list_plugin_skills};
use crate::core::security::scan_skill;
use crate::core::types::ScanResult;
use crate::tui::theme;

/// A skill with its scan result.
struct SkillScanEntry {
    name: String,
    path: std::path::PathBuf,
    result: Option<ScanResult>,
}

pub struct SecurityView {
    entries: Vec<SkillScanEntry>,
    pub list_state: ListState,
    pub status_message: Option<String>,
}

impl SecurityView {
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
            list_state: ListState::default(),
            status_message: None,
        }
    }

    pub fn load(&mut self) {
        self.entries.clear();
        self.status_message = None;

        let mut seen = std::collections::HashSet::new();

        // Gather all installed skill paths
        let agents = detect_installed_agents();
        for agent in &agents {
            let dirs: Vec<std::path::PathBuf> = {
                let mut v = vec![agent.project_skills_dir()];
                if let Some(gp) = agent.global_skills_path() {
                    v.push(gp);
                }
                v
            };

            for dir in dirs {
                let mut all_paths = Vec::new();
                if let Ok(paths) = list_installed_skills(&dir) {
                    all_paths.extend(paths);
                }
                if let Ok(paths) = list_plugin_skills(&dir) {
                    all_paths.extend(paths);
                }

                for path in all_paths {
                    let name = path
                        .file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_default();
                    if !seen.insert(name.clone()) {
                        continue;
                    }
                    self.entries.push(SkillScanEntry {
                        name,
                        path,
                        result: None,
                    });
                }
            }
        }

        // Also check canonical
        if let Some(home) = dirs::home_dir() {
            let canonical = home.join(".agents").join("skills");
            if let Ok(paths) = list_installed_skills(&canonical) {
                for path in paths {
                    let name = path
                        .file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_default();
                    if !seen.insert(name.clone()) {
                        continue;
                    }
                    self.entries.push(SkillScanEntry {
                        name,
                        path,
                        result: None,
                    });
                }
            }
        }

        self.entries.sort_by(|a, b| a.name.cmp(&b.name));

        if !self.entries.is_empty() {
            self.list_state.select(Some(0));
        }

        if self.entries.is_empty() {
            self.status_message = Some("No skills found to scan.".to_string());
        } else {
            self.status_message = Some("Press 's' to scan selected, 'S' to scan all.".to_string());
        }
    }

    pub fn handle_key(&mut self, key: KeyCode) {
        match key {
            KeyCode::Char('j') | KeyCode::Down => {
                if self.entries.is_empty() {
                    return;
                }
                let i = self.list_state.selected().unwrap_or(0);
                self.list_state.select(Some((i + 1) % self.entries.len()));
            }
            KeyCode::Char('k') | KeyCode::Up => {
                if self.entries.is_empty() {
                    return;
                }
                let i = self.list_state.selected().unwrap_or(0);
                self.list_state.select(Some(
                    if i == 0 { self.entries.len() - 1 } else { i - 1 },
                ));
            }
            KeyCode::Char('s') => {
                if let Some(idx) = self.list_state.selected() {
                    if let Some(entry) = self.entries.get_mut(idx) {
                        match scan_skill(&entry.path) {
                            Ok(result) => {
                                let status = if result.passed { "PASS" } else { "FAIL" };
                                self.status_message = Some(format!(
                                    "Scanned {}: {}",
                                    entry.name, status
                                ));
                                entry.result = Some(result);
                            }
                            Err(e) => {
                                self.status_message =
                                    Some(format!("Scan error for {}: {}", entry.name, e));
                            }
                        }
                    }
                }
            }
            KeyCode::Char('S') => {
                let mut pass = 0;
                let mut fail = 0;
                for entry in &mut self.entries {
                    match scan_skill(&entry.path) {
                        Ok(result) => {
                            if result.passed {
                                pass += 1;
                            } else {
                                fail += 1;
                            }
                            entry.result = Some(result);
                        }
                        Err(_) => {
                            fail += 1;
                        }
                    }
                }
                self.status_message =
                    Some(format!("Scanned all: {} pass, {} fail", pass, fail));
            }
            KeyCode::Char('R') => {
                self.load();
                self.status_message = Some("Refreshed".to_string());
            }
            _ => {}
        }
    }

    pub fn render(&mut self, frame: &mut ratatui::Frame, area: Rect) {
        if self.entries.is_empty() {
            let msg = self
                .status_message
                .as_deref()
                .unwrap_or("No skills found.");
            let para = Paragraph::new(format!(" {}", msg))
                .style(Style::new().fg(theme::MUTED))
                .block(
                    Block::bordered()
                        .title(" Security Scan ")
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

        // Skill list with scan status
        let items: Vec<ListItem> = self
            .entries
            .iter()
            .map(|entry| {
                let status = match &entry.result {
                    Some(r) if r.passed && r.warnings.is_empty() => {
                        Span::styled(" PASS ", Style::new().fg(theme::GREEN))
                    }
                    Some(r) if r.passed => {
                        Span::styled(" WARN ", Style::new().fg(theme::ORANGE))
                    }
                    Some(_) => Span::styled(" FAIL ", Style::new().fg(theme::RED)),
                    None => Span::styled(" ---- ", Style::new().fg(theme::MUTED)),
                };
                let line = Line::from(vec![
                    status,
                    Span::styled(
                        format!(" {}", entry.name),
                        Style::new().fg(theme::FG_BRIGHT),
                    ),
                ]);
                ListItem::new(line)
            })
            .collect();

        let title = if let Some(ref msg) = self.status_message {
            format!(" Security ({}) - {} ", self.entries.len(), msg)
        } else {
            format!(" Security ({}) ", self.entries.len())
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

        frame.render_stateful_widget(list, list_area, &mut self.list_state);

        // Detail pane for selected entry
        if let Some(idx) = self.list_state.selected() {
            if let Some(entry) = self.entries.get(idx) {
                render_scan_detail(frame, detail_area, entry);
            }
        }
    }
}

fn render_scan_detail(frame: &mut ratatui::Frame, area: Rect, entry: &SkillScanEntry) {
    let mut lines = Vec::new();

    lines.push(Line::from(Span::styled(
        format!(" {}", entry.name),
        Style::new().fg(theme::BLUE).add_modifier(Modifier::BOLD),
    )));
    lines.push(Line::from(""));

    match &entry.result {
        Some(result) => {
            for check in &result.checks {
                let icon = if check.passed { "PASS" } else { "FAIL" };
                let color = if check.passed { theme::GREEN } else { theme::RED };
                lines.push(Line::from(vec![
                    Span::styled(format!("  [{}] ", icon), Style::new().fg(color)),
                    Span::styled(&check.message, Style::new().fg(theme::FG)),
                ]));
            }

            if !result.warnings.is_empty() {
                lines.push(Line::from(""));
                lines.push(Line::from(Span::styled(
                    "  Warnings:",
                    Style::new().fg(theme::ORANGE).add_modifier(Modifier::BOLD),
                )));
                for warn in &result.warnings {
                    lines.push(Line::from(vec![
                        Span::styled("  - ", Style::new().fg(theme::ORANGE)),
                        Span::styled(warn.as_str(), Style::new().fg(theme::FG)),
                    ]));
                }
            }

            if !result.errors.is_empty() {
                lines.push(Line::from(""));
                lines.push(Line::from(Span::styled(
                    "  Errors:",
                    Style::new().fg(theme::RED).add_modifier(Modifier::BOLD),
                )));
                for err in &result.errors {
                    lines.push(Line::from(vec![
                        Span::styled("  - ", Style::new().fg(theme::RED)),
                        Span::styled(err.as_str(), Style::new().fg(theme::FG)),
                    ]));
                }
            }
        }
        None => {
            lines.push(Line::from(Span::styled(
                "  Not scanned yet. Press 's' to scan.",
                Style::new().fg(theme::MUTED),
            )));
        }
    }

    let paragraph = Paragraph::new(lines)
        .wrap(Wrap { trim: false })
        .block(
            Block::bordered()
                .title(format!(" Scan: {} ", entry.name))
                .border_style(Style::new().fg(theme::BORDER))
                .style(Style::new().bg(theme::BG)),
        );

    frame.render_widget(paragraph, area);
}