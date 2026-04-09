// Copyright 2026 Metastacks LLC
// SPDX-License-Identifier: Apache-2.0

use std::process::Command;

fn main() {
    let git_info = Command::new("git")
        .args(["describe", "--always", "--dirty"])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_else(|_| "unknown".to_string());

    let build_time = chrono::Utc::now().format("%Y-%m-%d").to_string();

    println!("cargo:rustc-env=SKLZ_GIT_INFO={git_info}");
    println!("cargo:rustc-env=SKLZ_BUILD_TIME={build_time}");
    println!("cargo:rerun-if-changed=.git/HEAD");
}