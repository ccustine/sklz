// Copyright 2026 Metastacks LLC
// SPDX-License-Identifier: Apache-2.0

//! TUI application state and event loop.

use anyhow::Result;
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEventKind};
use ratatui::layout::{Constraint, Layout};
use ratatui::style::Style;
use ratatui::widgets::Paragraph;
use ratatui::DefaultTerminal;
use ratatui::Frame;
use std::time::Duration;

use super::command_palette::CommandPalette;
use super::help::HelpOverlay;
use super::sidebar::Sidebar;
use super::status_bar;
use super::theme;
use super::views::ActiveView;
use super::views::add::AddView;
use super::views::agents::AgentsView;
use super::views::installed::InstalledView;
use super::views::inventory::InventoryView;
use super::views::plugins::PluginsView;
use super::views::security::SecurityView;
use super::views::updates::UpdatesView;

pub struct App {
    pub active_view: ActiveView,
    pub sidebar: Sidebar,
    pub sidebar_focused: bool,
    pub installed_view: InstalledView,
    pub add_view: AddView,
    pub updates_view: UpdatesView,
    pub security_view: SecurityView,
    pub agents_view: AgentsView,
    pub plugins_view: PluginsView,
    pub inventory_view: InventoryView,
    pub command_palette: CommandPalette,
    pub help_overlay: HelpOverlay,
    pub should_quit: bool,
}

impl App {
    pub fn new() -> Result<Self> {
        let mut installed_view = InstalledView::new();
        installed_view.load();

        let mut agents_view = AgentsView::new();
        agents_view.load();

        Ok(Self {
            active_view: ActiveView::Installed,
            sidebar: Sidebar::new(),
            sidebar_focused: true,
            installed_view,
            add_view: AddView::new(),
            updates_view: UpdatesView::new(),
            security_view: SecurityView::new(),
            agents_view,
            plugins_view: PluginsView::new(),
            inventory_view: InventoryView::new(),
            command_palette: CommandPalette::new(),
            help_overlay: HelpOverlay::new(),
            should_quit: false,
        })
    }

    pub fn run(&mut self, terminal: &mut DefaultTerminal) -> Result<()> {
        while !self.should_quit {
            terminal.draw(|frame| self.render(frame))?;

            // Poll for keyboard events with a short timeout
            if event::poll(Duration::from_millis(50))? {
                if let Event::Key(key) = event::read()? {
                    if key.kind == KeyEventKind::Press {
                        self.handle_key(key.code);
                    }
                }
            }
        }

        Ok(())
    }

    fn handle_key(&mut self, key: KeyCode) {
        // Help overlay captures ? to close, ignores everything else
        if self.help_overlay.visible {
            if key == KeyCode::Char('?') || key == KeyCode::Esc {
                self.help_overlay.toggle();
            }
            return;
        }

        // Command palette captures all keys when visible
        if self.command_palette.visible {
            if let Some(view) = self.command_palette.handle_key(key) {
                self.switch_view(view);
                self.sidebar_focused = false;
            }
            return;
        }

        // Input mode captures ALL keys (except Tab) for views with text input
        if self.active_view == ActiveView::AddSearch && self.add_view.input_focused {
            if key == KeyCode::Tab {
                self.sidebar_focused = !self.sidebar_focused;
            } else {
                self.add_view.handle_key(key);
            }
            return;
        }

        // Global keys (work regardless of focus)
        match key {
            KeyCode::Char('?') => {
                self.help_overlay.toggle();
                return;
            }
            KeyCode::Char('/') => {
                self.command_palette.open();
                return;
            }
            KeyCode::Char('q') => {
                self.should_quit = true;
                return;
            }
            KeyCode::Tab => {
                self.sidebar_focused = !self.sidebar_focused;
                return;
            }
            KeyCode::Char(c) if c.is_ascii_digit() && c != '0' => {
                if self.sidebar_focused {
                    let num = c.to_digit(10).unwrap() as usize;
                    if num <= self.sidebar.sections.len() {
                        self.sidebar.jump_to_section(num);
                    }
                    return;
                }
            }
            _ => {}
        }

        if self.sidebar_focused {
            // Sidebar navigation
            match key {
                KeyCode::Char('j') | KeyCode::Down => self.sidebar.next(),
                KeyCode::Char('k') | KeyCode::Up => self.sidebar.previous(),
                KeyCode::Enter => {
                    if let Some(view) = self.sidebar.select() {
                        self.switch_view(view);
                        self.sidebar_focused = false;
                    }
                }
                KeyCode::Char('l') | KeyCode::Right => {
                    self.sidebar.expand();
                }
                KeyCode::Char('h') | KeyCode::Left => self.sidebar.collapse(),
                _ => {}
            }
        } else {
            // Main panel - delegate to active view
            match self.active_view {
                ActiveView::Installed => self.installed_view.handle_key(key),
                ActiveView::AddSearch => self.add_view.handle_key(key),
                ActiveView::Updates => self.updates_view.handle_key(key),
                ActiveView::Security => self.security_view.handle_key(key),
                ActiveView::Agents => self.agents_view.handle_key(key),
                ActiveView::Plugins => self.plugins_view.handle_key(key),
                ActiveView::Inventory => self.inventory_view.handle_key(key),
            }
        }
    }

    fn switch_view(&mut self, view: ActiveView) {
        self.active_view = view;
        match view {
            ActiveView::Installed => self.installed_view.load(),
            ActiveView::AddSearch => self.add_view.load(),
            ActiveView::Updates => self.updates_view.load(),
            ActiveView::Security => self.security_view.load(),
            ActiveView::Agents => self.agents_view.load(),
            ActiveView::Plugins => self.plugins_view.load(),
            ActiveView::Inventory => self.inventory_view.load(),
        }
    }

    fn render(&mut self, frame: &mut Frame) {
        let [header, body, footer] = Layout::vertical([
            Constraint::Length(1),
            Constraint::Fill(1),
            Constraint::Length(1),
        ])
        .areas(frame.area());

        let [sidebar, main] = Layout::horizontal([
            Constraint::Length(22),
            Constraint::Fill(1),
        ])
        .areas(body);

        // Header
        let header_text =
            Paragraph::new(" sklz - Agent Skills Manager ").style(Style::new().fg(theme::BG).bg(theme::BLUE));
        frame.render_widget(header_text, header);

        // Sidebar
        self.sidebar.render(frame, sidebar, self.active_view, self.sidebar_focused);

        // Main panel - render active view
        match self.active_view {
            ActiveView::Installed => self.installed_view.render(frame, main),
            ActiveView::AddSearch => self.add_view.render(frame, main),
            ActiveView::Updates => self.updates_view.render(frame, main),
            ActiveView::Security => self.security_view.render(frame, main),
            ActiveView::Agents => self.agents_view.render(frame, main),
            ActiveView::Plugins => self.plugins_view.render(frame, main),
            ActiveView::Inventory => self.inventory_view.render(frame, main),
        }

        // Status bar
        status_bar::render(frame, footer, &status_bar::StatusBarData {
            installed_count: self.installed_view.installed_count(),
            agents_detected: self.agents_view.detected_count(),
        });

        // Overlays (rendered last, on top of everything)
        self.help_overlay.render(frame, frame.area());
        self.command_palette.render(frame, frame.area());
    }
}