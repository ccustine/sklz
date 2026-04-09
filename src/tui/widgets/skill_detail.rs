// Copyright 2026 Metastacks LLC
// SPDX-License-Identifier: Apache-2.0

//! Reusable skill detail renderer for the right pane of list views.

use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph, Wrap};

use super::super::theme;
use crate::core::lock::GlobalSkillEntry;
use crate::core::types::SkillMeta;

/// Data needed to render a skill detail pane.
pub struct SkillDetailData {
    pub name: String,
    pub meta: Option<SkillMeta>,
    pub lock_entry: Option<GlobalSkillEntry>,
    pub agents: Vec<String>,
}

/// Render a skill detail pane in the given area.
pub fn render(frame: &mut ratatui::Frame, area: Rect, data: &SkillDetailData) {
    let mut lines: Vec<Line<'static>> = Vec::new();

    // Title
    lines.push(Line::from(Span::styled(
        format!(" {}", data.name),
        Style::new().fg(theme::BLUE).add_modifier(Modifier::BOLD),
    )));
    lines.push(Line::from(""));

    // Description from metadata
    if let Some(ref meta) = data.meta {
        if !meta.description.is_empty() {
            lines.push(Line::from(vec![
                Span::styled("  ".to_string(), Style::new().fg(theme::MUTED)),
                Span::styled(meta.description.clone(), Style::new().fg(theme::FG)),
            ]));
            lines.push(Line::from(""));
        }
    }

    // Lock file info
    if let Some(ref entry) = data.lock_entry {
        lines.push(detail_line("Source", &entry.source));
        lines.push(detail_line("Type", &entry.source_type));

        if let Some(ref git_ref) = entry.git_ref {
            let hash_short = if entry.skill_folder_hash.len() > 7 {
                &entry.skill_folder_hash[..7]
            } else {
                &entry.skill_folder_hash
            };
            lines.push(detail_line("Version", &format!("{}@{}", git_ref, hash_short)));
        }

        lines.push(detail_line("Installed", &entry.installed_at));
        lines.push(detail_line("Updated", &entry.updated_at));

        if let Some(ref scan) = entry.last_scan_result {
            let scan_style = match scan.as_str() {
                "pass" => Style::new().fg(theme::GREEN),
                "fail" => Style::new().fg(theme::RED),
                _ => Style::new().fg(theme::ORANGE),
            };
            lines.push(Line::from(vec![
                Span::styled("  Security:  ".to_string(), Style::new().fg(theme::MUTED)),
                Span::styled(scan.to_uppercase(), scan_style),
            ]));
        }
    }

    // Agents
    if !data.agents.is_empty() {
        lines.push(Line::from(""));
        lines.push(detail_line("Agents", &data.agents.join(", ")));
    }

    // Keybinding hints
    lines.push(Line::from(""));
    lines.push(Line::from(vec![
        Span::styled(
            "  [d]elete  [u]pdate  [s]can  [R]efresh".to_string(),
            Style::new().fg(theme::MUTED),
        ),
    ]));

    let paragraph = Paragraph::new(lines)
        .wrap(Wrap { trim: false })
        .block(
            Block::bordered()
                .title(format!(" {} ", data.name))
                .border_style(Style::new().fg(theme::BORDER))
                .style(Style::new().bg(theme::BG)),
        );

    frame.render_widget(paragraph, area);
}

fn detail_line(label: &str, value: &str) -> Line<'static> {
    Line::from(vec![
        Span::styled(format!("  {}:  ", label), Style::new().fg(theme::MUTED)),
        Span::styled(value.to_string(), Style::new().fg(theme::FG_BRIGHT)),
    ])
}