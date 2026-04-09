// Copyright 2026 Metastacks LLC
// SPDX-License-Identifier: Apache-2.0

//! Browse installed skills with list + detail pane (50/50 split).

use ratatui::crossterm::event::KeyCode;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, List, ListItem, ListState, Paragraph};

use crate::core::agents::detect_installed_agents;
use crate::core::installer::{list_installed_skills, list_plugin_skills};
use crate::core::lock::{global_lock_path, read_global_lock, GlobalSkillEntry};
use crate::core::security::scan_skill;
use crate::core::skills::parse_skill_at;
use crate::core::types::SkillMeta;
use crate::tui::theme;
use crate::tui::widgets::skill_detail;

/// An installed skill with its resolved metadata.
struct InstalledSkill {
    name: String,
    path: std::path::PathBuf,
    meta: Option<SkillMeta>,
    lock_entry: Option<GlobalSkillEntry>,
    agents: Vec<String>,
}

pub struct InstalledView {
    skills: Vec<InstalledSkill>,
    pub list_state: ListState,
    pub status_message: Option<String>,
}

impl InstalledView {
    pub fn new() -> Self {
        Self {
            skills: Vec::new(),
            list_state: ListState::default(),
            status_message: None,
        }
    }

    pub fn load(&mut self) {
        self.skills.clear();
        self.status_message = None;

        // Read the global lock file
        let lock_path = global_lock_path();
        let lock = read_global_lock(&lock_path).unwrap_or_default();

        // Collect installed skills from all detected agents
        let agents = detect_installed_agents();
        let mut seen_names = std::collections::HashSet::new();
        let mut skill_agents: std::collections::HashMap<String, Vec<String>> =
            std::collections::HashMap::new();

        for agent in &agents {
            // Check both project and global
            let dirs_to_check: Vec<std::path::PathBuf> = {
                let mut v = vec![agent.project_skills_dir()];
                if let Some(gp) = agent.global_skills_path() {
                    v.push(gp);
                }
                v
            };

            for dir in dirs_to_check {
                // Scan both direct skills and plugin-installed skills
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
                    skill_agents
                        .entry(name.clone())
                        .or_default()
                        .push(agent.display_name.to_string());

                    if !seen_names.insert(name.clone()) {
                        continue;
                    }

                    let meta = parse_skill_at(&path).ok().map(|s| s.meta);
                    let lock_entry = lock.skills.get(&name).cloned();

                    self.skills.push(InstalledSkill {
                        name,
                        path,
                        meta,
                        lock_entry,
                        agents: Vec::new(), // filled below
                    });
                }
            }
        }

        // Also scan canonical .agents/skills (global)
        if let Some(home) = dirs::home_dir() {
            let canonical = home.join(".agents").join("skills");
            if let Ok(paths) = list_installed_skills(&canonical) {
                for path in paths {
                    let name = path
                        .file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_default();
                    if !seen_names.insert(name.clone()) {
                        continue;
                    }
                    let meta = parse_skill_at(&path).ok().map(|s| s.meta);
                    let lock_entry = lock.skills.get(&name).cloned();

                    self.skills.push(InstalledSkill {
                        name,
                        path,
                        meta,
                        lock_entry,
                        agents: Vec::new(),
                    });
                }
            }
        }

        // Fill in agents for each skill
        for skill in &mut self.skills {
            if let Some(agents_for_skill) = skill_agents.get(&skill.name) {
                // Deduplicate
                let mut unique: Vec<String> = agents_for_skill.clone();
                unique.sort();
                unique.dedup();
                skill.agents = unique;
            }
        }

        // Sort by name
        self.skills.sort_by(|a, b| a.name.cmp(&b.name));

        if !self.skills.is_empty() {
            self.list_state.select(Some(0));
        } else {
            self.list_state.select(None);
        }
    }

    pub fn handle_key(&mut self, key: KeyCode) {
        match key {
            KeyCode::Char('j') | KeyCode::Down => {
                if self.skills.is_empty() {
                    return;
                }
                let i = self.list_state.selected().unwrap_or(0);
                self.list_state.select(Some((i + 1) % self.skills.len()));
            }
            KeyCode::Char('k') | KeyCode::Up => {
                if self.skills.is_empty() {
                    return;
                }
                let i = self.list_state.selected().unwrap_or(0);
                self.list_state.select(Some(
                    if i == 0 { self.skills.len() - 1 } else { i - 1 },
                ));
            }
            KeyCode::Char('d') => {
                if let Some(idx) = self.list_state.selected() {
                    if idx < self.skills.len() {
                        let name = self.skills[idx].name.clone();
                        let path = self.skills[idx].path.clone();
                        // Remove the skill directory
                        if let Err(e) = std::fs::remove_dir_all(&path) {
                            self.status_message = Some(format!("Delete failed: {}", e));
                        } else {
                            self.status_message = Some(format!("Deleted {}", name));
                            self.load(); // Refresh
                        }
                    }
                }
            }
            KeyCode::Char('s') => {
                if let Some(idx) = self.list_state.selected() {
                    if idx < self.skills.len() {
                        let path = self.skills[idx].path.clone();
                        match scan_skill(&path) {
                            Ok(result) => {
                                let status = if result.passed { "PASS" } else { "FAIL" };
                                let warns = if result.warnings.is_empty() {
                                    String::new()
                                } else {
                                    format!(" ({} warnings)", result.warnings.len())
                                };
                                self.status_message =
                                    Some(format!("Scan: {}{}", status, warns));
                            }
                            Err(e) => {
                                self.status_message = Some(format!("Scan error: {}", e));
                            }
                        }
                    }
                }
            }
            KeyCode::Char('R') => {
                self.load();
                self.status_message = Some("Refreshed".to_string());
            }
            _ => {}
        }
    }

    pub fn render(&mut self, frame: &mut ratatui::Frame, area: Rect) {
        if self.skills.is_empty() {
            let msg = Paragraph::new(" No skills installed. Use Add/Search to find skills.")
                .style(Style::new().fg(theme::MUTED))
                .block(
                    Block::bordered()
                        .title(" Installed Skills ")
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

        // Skill list
        let items: Vec<ListItem> = self
            .skills
            .iter()
            .map(|skill| {
                let desc = skill
                    .meta
                    .as_ref()
                    .map(|m| m.description.clone())
                    .unwrap_or_default();
                let truncated = if desc.len() > 30 {
                    format!("{}...", &desc[..27])
                } else {
                    desc
                };
                let line = Line::from(vec![
                    Span::styled(
                        format!(" {} ", skill.name),
                        Style::new().fg(theme::FG_BRIGHT),
                    ),
                    Span::styled(truncated, Style::new().fg(theme::MUTED)),
                ]);
                ListItem::new(line)
            })
            .collect();

        let title = if let Some(ref msg) = self.status_message {
            format!(" Installed ({}) - {} ", self.skills.len(), msg)
        } else {
            format!(" Installed ({}) ", self.skills.len())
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

        // Detail pane for selected skill
        if let Some(idx) = self.list_state.selected() {
            if let Some(skill) = self.skills.get(idx) {
                let data = skill_detail::SkillDetailData {
                    name: skill.name.clone(),
                    meta: skill.meta.clone(),
                    lock_entry: skill.lock_entry.clone(),
                    agents: skill.agents.clone(),
                };
                skill_detail::render(frame, detail_area, &data);
            }
        } else {
            let empty = Paragraph::new(" Select a skill to view details")
                .style(Style::new().fg(theme::MUTED))
                .block(
                    Block::bordered()
                        .border_style(Style::new().fg(theme::BORDER))
                        .style(Style::new().bg(theme::BG)),
                );
            frame.render_widget(empty, detail_area);
        }
    }

    pub fn installed_count(&self) -> usize {
        self.skills.len()
    }
}

impl Default for crate::core::lock::GlobalLockFile {
    fn default() -> Self {
        Self::new()
    }
}