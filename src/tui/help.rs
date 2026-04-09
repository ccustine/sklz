// Copyright 2026 Metastacks LLC
// SPDX-License-Identifier: Apache-2.0

//! Help overlay showing all keybindings.

use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Clear, Paragraph, Wrap};

use super::theme;

pub struct HelpOverlay {
    pub visible: bool,
}

impl HelpOverlay {
    pub fn new() -> Self {
        Self { visible: false }
    }

    pub fn toggle(&mut self) {
        self.visible = !self.visible;
    }

    pub fn render(&self, frame: &mut ratatui::Frame, area: Rect) {
        if !self.visible {
            return;
        }

        // Center a popup
        let width = 60.min(area.width.saturating_sub(4));
        let height = 30.min(area.height.saturating_sub(4));
        let x = (area.width - width) / 2 + area.x;
        let y = (area.height - height) / 2 + area.y;
        let popup = Rect::new(x, y, width, height);

        frame.render_widget(Clear, popup);

        let lines = vec![
            Line::from(Span::styled(
                " sklz Keybindings",
                Style::new().fg(theme::BLUE).add_modifier(Modifier::BOLD),
            )),
            Line::from(""),
            section("Global"),
            binding("Tab", "Toggle sidebar / main panel focus"),
            binding("?", "Toggle this help"),
            binding("/", "Open command palette"),
            binding("q", "Quit"),
            binding("1-2", "Jump to sidebar section (when sidebar focused)"),
            Line::from(""),
            section("Sidebar"),
            binding("j/k", "Move up/down"),
            binding("Enter", "Select view / expand section"),
            binding("h/l", "Collapse / expand section"),
            Line::from(""),
            section("Installed View"),
            binding("j/k", "Navigate skill list"),
            binding("d", "Delete selected skill"),
            binding("u", "Update selected skill"),
            binding("s", "Scan selected skill"),
            binding("R", "Refresh list"),
            Line::from(""),
            section("Add / Search View"),
            binding("i", "Focus search input"),
            binding("Esc", "Unfocus input"),
            binding("Enter", "Search / install selected"),
            binding("j/k", "Navigate results"),
            Line::from(""),
            section("Updates View"),
            binding("u", "Update selected skill"),
            binding("U", "Update all outdated skills"),
            Line::from(""),
            section("Security View"),
            binding("s", "Scan selected skill"),
            binding("R", "Refresh scan results"),
        ];

        let paragraph = Paragraph::new(lines)
            .wrap(Wrap { trim: false })
            .block(
                Block::bordered()
                    .title(" Help (? to close) ")
                    .border_style(Style::new().fg(theme::BLUE))
                    .style(Style::new().bg(theme::SURFACE)),
            );

        frame.render_widget(paragraph, popup);
    }
}

fn section(name: &str) -> Line<'_> {
    Line::from(Span::styled(
        format!(" {name}"),
        Style::new().fg(theme::ORANGE).add_modifier(Modifier::BOLD),
    ))
}

fn binding<'a>(key: &'a str, desc: &'a str) -> Line<'a> {
    Line::from(vec![
        Span::styled(format!("   {key:<12}"), Style::new().fg(theme::CYAN)),
        Span::styled(desc, Style::new().fg(theme::FG)),
    ])
}