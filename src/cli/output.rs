// Copyright 2026 Metastacks LLC
// SPDX-License-Identifier: Apache-2.0

//! CLI output formatting - replicates @clack/prompts style output.
//! Uses raw ANSI escape codes for 256-color support.

/// ANSI color codes
pub const RESET: &str = "\x1b[0m";
pub const BOLD: &str = "\x1b[1m";
pub const DIM: &str = "\x1b[2m";
pub const CYAN: &str = "\x1b[36m";
pub const GREEN: &str = "\x1b[32m";
pub const RED: &str = "\x1b[31m";
pub const YELLOW: &str = "\x1b[33m";
pub const BG_CYAN: &str = "\x1b[46m";
pub const BG_RED: &str = "\x1b[41m";
pub const WHITE: &str = "\x1b[37m";
pub const BLACK: &str = "\x1b[30m";

// 256-color grays for banner
pub const GRAY_250: &str = "\x1b[38;5;250m";
pub const GRAY_248: &str = "\x1b[38;5;248m";
pub const GRAY_245: &str = "\x1b[38;5;245m";
pub const GRAY_243: &str = "\x1b[38;5;243m";
pub const GRAY_240: &str = "\x1b[38;5;240m";
pub const GRAY_238: &str = "\x1b[38;5;238m";
pub const GRAY_DIM: &str = "\x1b[38;5;102m";
pub const GRAY_TEXT: &str = "\x1b[38;5;145m";

/// Print the SKILLS ASCII banner with gradient grays.
pub fn print_banner() {
    let lines = [
        (GRAY_250, r"███████╗██╗  ██╗██╗     ╔═══╗"),
        (GRAY_248, r"██╔════╝██║ ██╔╝██║     ╚══╗║"),
        (GRAY_245, r"███████╗█████╔╝ ██║     ╔══╝║"),
        (GRAY_243, r"╚════██║██╔═██╗ ██║     ║╔══╝"),
        (GRAY_240, r"███████║██║  ██╗███████╗║╚══╗"),
        (GRAY_238, r"╚══════╝╚═╝  ╚═╝╚══════╝╚═══╝"),
    ];

    for (color, line) in &lines {
        println!("{}{}{}", color, line, RESET);
    }
    println!();
}

/// Print the help/command summary shown when running `sklz` without args (non-tty).
pub fn print_help_summary() {
    print_banner();
    println!("The open agent skills ecosystem");
    println!();

    let commands = [
        ("sklz add <source>", "Add a new skill"),
        ("sklz remove", "Remove installed skills"),
        ("sklz list", "List installed skills"),
        ("sklz find [query]", "Search for skills"),
        ("", ""),
        ("sklz check", "Check for updates"),
        ("sklz update", "Update all skills"),
        ("", ""),
        ("sklz install", "Restore from skills-lock.json"),
        ("sklz init [name]", "Create a new skill"),
        ("sklz scan [path]", "Security scan a skill"),
    ];

    for (cmd, desc) in &commands {
        if cmd.is_empty() {
            println!();
        } else {
            println!(
                "  {GRAY_DIM}${RESET} {GRAY_TEXT}{}{RESET}        {DIM}{}{RESET}",
                cmd, desc
            );
        }
    }

    println!();
    println!("try: sklz add vercel-labs/agent-skills");
    println!();
    println!("Discover more skills at https://skills.sh/");
}

/// Print a clack-style intro bar.
pub fn intro(text: &str) {
    println!("{BG_CYAN}{BLACK} {} {RESET}", text);
}

/// Print a clack-style outro.
pub fn outro(text: &str) {
    println!("{GREEN}Done!{RESET}  {DIM}{}{RESET}", text);
}

/// Print a clack-style step (completed).
pub fn step(text: &str) {
    println!("\u{25C7} {}", text);
}

/// Print a clack-style info message.
pub fn info(text: &str) {
    println!("\u{25C7} {}", text);
}

/// Print a clack-style error.
pub fn error(title: &str, detail: &str) {
    eprintln!(
        "{BG_RED}{WHITE}{BOLD} ERROR {RESET} {}\n{}",
        title, detail
    );
}

/// Print a success checkmark.
pub fn success(text: &str) {
    println!("{GREEN}\u{2713}{RESET} {}", text);
}

/// Print a failure X mark.
pub fn fail(text: &str) {
    println!("{RED}\u{2717}{RESET} {}", text);
}

/// Print a warning.
pub fn warn(text: &str) {
    println!("{YELLOW}\u{26A0}{RESET} {}", text);
}

/// Print a clack-style note box.
pub fn note(title: &str, body: &str) {
    println!(" {GREEN}{BOLD}{}{RESET} ", title);
    for line in body.lines() {
        println!("\u{2502} {}", line);
    }
    println!();
}

/// Format install count for display (1K, 1.5K, 1M, etc.).
pub fn format_install_count(count: u64) -> String {
    if count >= 1_000_000 {
        let m = count as f64 / 1_000_000.0;
        if m == m.floor() {
            format!("{}M", m as u64)
        } else {
            format!("{:.1}M", m)
        }
    } else if count >= 1_000 {
        let k = count as f64 / 1_000.0;
        if k == k.floor() {
            format!("{}K", k as u64)
        } else {
            format!("{:.1}K", k)
        }
    } else {
        count.to_string()
    }
}

/// Format install count with "install(s)" suffix.
pub fn format_installs(count: u64) -> String {
    let formatted = format_install_count(count);
    if count == 1 {
        format!("{} install", formatted)
    } else {
        format!("{} installs", formatted)
    }
}

/// Shorten a path for display (replace home with ~, cwd with .).
pub fn shorten_path(path: &std::path::Path) -> String {
    let path_str = path.to_string_lossy();

    if let Ok(cwd) = std::env::current_dir() {
        let cwd_str = cwd.to_string_lossy();
        if path_str.starts_with(cwd_str.as_ref()) {
            return format!(".{}", &path_str[cwd_str.len()..]);
        }
    }

    if let Some(home) = dirs::home_dir() {
        let home_str = home.to_string_lossy();
        if path_str.starts_with(home_str.as_ref()) {
            return format!("~{}", &path_str[home_str.len()..]);
        }
    }

    path_str.to_string()
}