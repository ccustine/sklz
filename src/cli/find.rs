// Copyright 2026 Metastacks LLC
// SPDX-License-Identifier: Apache-2.0

use anyhow::Result;
use serde::Deserialize;

use crate::cli::output;

#[derive(Deserialize)]
struct SearchResponse {
    skills: Vec<SearchResult>,
}

#[derive(Deserialize)]
struct SearchResult {
    id: String,
    #[allow(dead_code)]
    name: String,
    installs: u64,
    source: String,
}

const DEFAULT_API_URL: &str = "https://skills.sh/api";

fn api_base() -> String {
    std::env::var("SKILLS_API_URL").unwrap_or_else(|_| DEFAULT_API_URL.to_string())
}

pub async fn run_find(query: Option<&str>) -> Result<()> {
    output::print_banner();

    match query {
        Some(q) => search_and_display(q).await,
        None => interactive_search().await,
    }
}

async fn search_and_display(query: &str) -> Result<()> {
    let results = search_skills_sh(query).await?;

    if results.is_empty() {
        // Fall back to GitHub search
        let gh_results = search_github(query).await.unwrap_or_default();
        if gh_results.is_empty() {
            println!("No skills found for \"{}\"", query);
            return Ok(());
        }
        display_results(&gh_results);
        return Ok(());
    }

    println!("Install with sklz add <owner/repo@skill>");
    println!();
    display_results(&results);

    Ok(())
}

fn display_results(results: &[SearchResult]) {
    for result in results.iter().take(6) {
        let installs = output::format_installs(result.installs);
        // Extract just the skill name from the id (which may be "owner/repo/skill-name")
        let skill_name = result.id.rsplit('/').next().unwrap_or(&result.id);
        let skill_suffix = if !skill_name.is_empty() {
            format!("@{}", skill_name)
        } else {
            String::new()
        };
        println!(
            "{}{}{} {}{}{} ",
            output::BOLD, result.source, skill_suffix,
            output::CYAN, installs, output::RESET,
        );
        println!(
            "{}\u{2514} https://skills.sh/{}{}",
            output::DIM, skill_name, output::RESET
        );
        println!();
    }
}

async fn search_skills_sh(query: &str) -> Result<Vec<SearchResult>> {
    let client = reqwest::Client::new();
    let url = format!("{}/search?q={}&limit=10", api_base(), urlencoding_simple(query));

    let resp = client.get(&url)
        .header("User-Agent", "sklz")
        .send()
        .await?;

    if !resp.status().is_success() {
        return Ok(Vec::new());
    }

    let search_resp: SearchResponse = resp.json().await?;
    Ok(search_resp.skills)
}

async fn search_github(query: &str) -> Result<Vec<SearchResult>> {
    let client = reqwest::Client::new();
    let token = crate::core::providers::github::get_github_token();

    let url = format!(
        "https://api.github.com/search/code?q={}+filename:SKILL.md&per_page=6",
        urlencoding_simple(query)
    );

    let mut req = client.get(&url)
        .header("User-Agent", "sklz")
        .header("Accept", "application/vnd.github.v3+json");

    if let Some(ref t) = token {
        req = req.header("Authorization", format!("Bearer {}", t));
    }

    let resp = req.send().await?;
    if !resp.status().is_success() {
        return Ok(Vec::new());
    }

    let json: serde_json::Value = resp.json().await?;
    let items = json.get("items").and_then(|i| i.as_array()).cloned().unwrap_or_default();

    let results: Vec<SearchResult> = items.iter().filter_map(|item| {
        let repo = item.get("repository")?;
        let full_name = repo.get("full_name")?.as_str()?;
        Some(SearchResult {
            id: item.get("name")?.as_str()?.replace("SKILL.md", "").trim_end_matches('/').to_string(),
            name: full_name.to_string(),
            installs: 0,
            source: full_name.to_string(),
        })
    }).collect();

    Ok(results)
}

async fn interactive_search() -> Result<()> {
    println!("Interactive search mode is not yet available in this version.");
    println!("Use: sklz find <query>");
    println!();
    println!("Example: sklz find react");
    Ok(())
}

/// Simple URL encoding for query strings.
fn urlencoding_simple(s: &str) -> String {
    s.replace(' ', "+")
        .replace('&', "%26")
        .replace('=', "%3D")
        .replace('#', "%23")
}