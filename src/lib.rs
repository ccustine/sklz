// Copyright 2026 Metastacks LLC
// SPDX-License-Identifier: Apache-2.0

pub mod core;
pub mod cli;
pub mod tui;

/// Full version string including git hash and build timestamp.
pub fn build_version() -> String {
    format!(
        "{} ({} {})",
        env!("CARGO_PKG_VERSION"),
        env!("SKLZ_GIT_INFO"),
        env!("SKLZ_BUILD_TIME"),
    )
}