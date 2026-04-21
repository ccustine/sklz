// Copyright 2026 Metastacks LLC
// SPDX-License-Identifier: Apache-2.0

//! TUI views for the main panel.

pub mod installed;
pub mod add;
pub mod updates;
pub mod security;
pub mod agents;
pub mod plugins;
pub mod inventory;

/// Which view is displayed in the main panel.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ActiveView {
    Installed,
    AddSearch,
    Updates,
    Security,
    Agents,
    Plugins,
    Inventory,
}