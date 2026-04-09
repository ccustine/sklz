// Copyright 2026 Metastacks LLC
// SPDX-License-Identifier: Apache-2.0

//! Ratatui-based terminal user interface for sklz.
//!
//! The TUI launches when `sklz` is run with no arguments in an
//! interactive terminal. It provides an interactive skill browser,
//! search, security scanning, and agent management.

pub mod app;
pub mod command_palette;
pub mod help;
pub mod sidebar;
pub mod status_bar;
pub mod theme;
pub mod views;
pub mod widgets;

use anyhow::Result;

/// Entry point for the TUI. Called when `sklz` is run with no arguments
/// in an interactive terminal.
pub async fn run() -> Result<()> {
    let mut terminal = ratatui::init();
    let result = app::App::new()?.run(&mut terminal);
    ratatui::restore();
    result
}