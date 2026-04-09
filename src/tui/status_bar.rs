// Copyright 2026 Metastacks LLC
// SPDX-License-Identifier: Apache-2.0

//! Bottom status bar showing installed count, agents detected.

use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use super::theme;

pub struct StatusBarData {
    pub installed_count: usize,
    pub agents_detected: usize,
}

pub fn render(frame: &mut ratatui::Frame, area: Rect, data: &StatusBarData) {
    let line = Line::from(vec![
        Span::styled(
            format!(" {} skills installed ", data.installed_count),
            Style::new().fg(theme::MUTED).bg(theme::SURFACE),
        ),
        Span::styled(
            format!(" {} agents detected ", data.agents_detected),
            Style::new().fg(theme::MUTED).bg(theme::SURFACE),
        ),
        Span::styled(
            " ?: help  /: cmd ",
            Style::new().fg(theme::MUTED).bg(theme::SURFACE),
        ),
    ]);

    let bar = Paragraph::new(line).style(Style::new().bg(theme::SURFACE));
    frame.render_widget(bar, area);
}