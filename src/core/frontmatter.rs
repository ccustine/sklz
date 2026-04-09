// Copyright 2026 Metastacks LLC
// SPDX-License-Identifier: Apache-2.0

use anyhow::{bail, Result};
use crate::core::types::SkillMeta;
use std::collections::HashMap;
use serde::Deserializer;

/// Parse YAML frontmatter from a SKILL.md file.
/// Returns (SkillMeta, body) where body is the markdown content after the closing ---.
/// Uses serde_yml for YAML parsing. Deliberately avoids gray-matter style JS eval.
pub fn parse_frontmatter(content: &str) -> Result<(SkillMeta, String)> {
    let content = content.trim_start_matches('\u{feff}'); // strip BOM

    if !content.starts_with("---") {
        bail!("No YAML frontmatter found (must start with ---)");
    }

    let after_first = &content[3..];
    let end_idx = after_first.find("\n---")
        .ok_or_else(|| anyhow::anyhow!("No closing --- for frontmatter"))?;

    let yaml_str = &after_first[..end_idx];
    let body_start = 3 + end_idx + 4; // skip "---" + "\n---"
    let body = if body_start < content.len() {
        // Skip the newline after closing ---
        let rest = &content[body_start..];
        rest.strip_prefix('\n').unwrap_or(rest).to_string()
    } else {
        String::new()
    };

    let raw: RawFrontmatter = serde_yml::from_str(yaml_str)
        .map_err(|e| anyhow::anyhow!("Invalid YAML frontmatter: {}", e))?;

    validate_name(&raw.name)?;
    validate_description(&raw.description)?;

    let meta = SkillMeta {
        name: raw.name,
        description: raw.description,
        license: raw.license,
        compatibility: raw.compatibility,
        metadata: raw.metadata,
        allowed_tools: raw.allowed_tools,
    };

    Ok((meta, body))
}

/// Deserialize `allowed-tools` from either a plain string or a YAML list.
/// Lists are joined with a space to match the single-string representation.
fn deserialize_allowed_tools<'de, D>(de: D) -> Result<Option<String>, D::Error>
where
    D: Deserializer<'de>,
{
    use serde::de::{self, SeqAccess, Visitor};
    use std::fmt;

    struct AllowedToolsVisitor;

    impl<'de> Visitor<'de> for AllowedToolsVisitor {
        type Value = Option<String>;

        fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
            write!(f, "a string or a sequence of strings")
        }

        fn visit_str<E: de::Error>(self, v: &str) -> Result<Self::Value, E> {
            Ok(Some(v.to_string()))
        }

        fn visit_string<E: de::Error>(self, v: String) -> Result<Self::Value, E> {
            Ok(Some(v))
        }

        fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
            let mut parts = Vec::new();
            while let Some(item) = seq.next_element::<String>()? {
                parts.push(item);
            }
            if parts.is_empty() {
                Ok(None)
            } else {
                Ok(Some(parts.join(" ")))
            }
        }

        fn visit_none<E: de::Error>(self) -> Result<Self::Value, E> {
            Ok(None)
        }

        fn visit_unit<E: de::Error>(self) -> Result<Self::Value, E> {
            Ok(None)
        }
    }

    de.deserialize_any(AllowedToolsVisitor)
}

#[derive(serde::Deserialize)]
struct RawFrontmatter {
    name: String,
    #[serde(default)]
    description: String,
    license: Option<String>,
    compatibility: Option<String>,
    metadata: Option<HashMap<String, String>>,
    #[serde(rename = "allowed-tools", default, deserialize_with = "deserialize_allowed_tools")]
    allowed_tools: Option<String>,
}

fn validate_name(name: &str) -> Result<()> {
    if name.is_empty() || name.len() > 64 {
        bail!("Skill name must be 1-64 characters, got {}", name.len());
    }

    let re = regex::Regex::new(r"^[a-z0-9]([a-z0-9-]{0,62}[a-z0-9])?$").unwrap();
    if !re.is_match(name) {
        bail!(
            "Invalid skill name '{}': must be lowercase letters, numbers, and hyphens only. \
             No leading/trailing hyphens, no consecutive hyphens.",
            name
        );
    }

    if name.contains("--") {
        bail!("Invalid skill name '{}': consecutive hyphens not allowed", name);
    }

    Ok(())
}

fn validate_description(desc: &str) -> Result<()> {
    if desc.is_empty() {
        bail!("Skill description is required");
    }
    if desc.len() > 1024 {
        bail!("Skill description must be 1-1024 characters, got {}", desc.len());
    }
    Ok(())
}