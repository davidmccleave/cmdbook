use std::collections::{HashMap, HashSet};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::Command;

pub struct Executable {
    pub name: String,
    pub description: String,
}

/// Enumerate every executable reachable via $PATH (first match per name wins,
/// same as shell resolution order) and attach a one-line description pulled
/// from the system's `apropos` (whatis) database where available.
pub fn scan() -> Vec<Executable> {
    let descriptions = load_descriptions();
    let mut seen = HashSet::new();
    let mut result = Vec::new();

    for dir in path_dirs() {
        let entries = match fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(_) => continue,
        };

        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if seen.contains(&name) {
                continue;
            }

            let path = entry.path();
            let meta = match fs::metadata(&path) {
                Ok(meta) => meta,
                Err(_) => continue,
            };
            if !meta.is_file() || meta.permissions().mode() & 0o111 == 0 {
                continue;
            }

            seen.insert(name.clone());
            let description = descriptions
                .get(&name)
                .cloned()
                .unwrap_or_else(|| "No description available".to_string());
            result.push(Executable { name, description });
        }
    }

    result.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    result
}

fn path_dirs() -> Vec<PathBuf> {
    let path_var = std::env::var("PATH").unwrap_or_default();
    let home = std::env::var("HOME").unwrap_or_default();
    let mut dirs = Vec::new();
    let mut seen = HashSet::new();

    for raw in path_var.split(':') {
        if raw.is_empty() {
            continue;
        }
        let expanded = if raw == "~" {
            home.clone()
        } else if let Some(rest) = raw.strip_prefix("~/") {
            format!("{home}/{rest}")
        } else {
            raw.to_string()
        };
        let trimmed = expanded.trim_end_matches('/').to_string();
        if seen.insert(trimmed.clone()) {
            dirs.push(PathBuf::from(trimmed));
        }
    }

    dirs
}

/// Dump the whole whatis database in one shot (`apropos .` matches every
/// entry) rather than shelling out per-executable, which would be far too
/// slow across thousands of binaries.
fn load_descriptions() -> HashMap<String, String> {
    let output = match Command::new("apropos").arg(".").output() {
        Ok(output) => output,
        Err(_) => return HashMap::new(),
    };
    let text = String::from_utf8_lossy(&output.stdout);

    // name -> (section priority, description)
    let mut map: HashMap<String, (u8, String)> = HashMap::new();

    for line in text.lines() {
        let Some((names_part, desc_part)) = split_apropos_line(line) else {
            continue;
        };
        let description = desc_part.trim();
        if description.is_empty() {
            continue;
        }

        for name_entry in names_part.split(',') {
            let Some((name, section)) = split_name_section(name_entry.trim()) else {
                continue;
            };
            if name.is_empty() {
                continue;
            }

            let priority = section_priority(&section);
            let should_insert = match map.get(&name) {
                Some((existing_priority, _)) => priority > *existing_priority,
                None => true,
            };
            if should_insert {
                map.insert(name, (priority, description.to_string()));
            }
        }
    }

    map.into_iter().map(|(name, (_, desc))| (name, desc)).collect()
}

/// apropos lines look like `name(1), alias(1)  -  description text`. Find the
/// first `)` that is followed (after whitespace) by a `-`, since that marks
/// the boundary between the name list and the description.
fn split_apropos_line(line: &str) -> Option<(&str, &str)> {
    let mut search_from = 0;
    while let Some(rel) = line[search_from..].find(')') {
        let paren_pos = search_from + rel;
        let after = line[paren_pos + 1..].trim_start();
        if let Some(rest) = after.strip_prefix('-') {
            if rest.is_empty() || rest.starts_with(' ') {
                return Some((&line[..=paren_pos], rest.trim_start()));
            }
        }
        search_from = paren_pos + 1;
    }
    None
}

fn split_name_section(entry: &str) -> Option<(String, String)> {
    let open = entry.rfind('(')?;
    let close = entry.rfind(')')?;
    if close <= open {
        return None;
    }
    let name = entry[..open].trim().to_string();
    let section = entry[open + 1..close].trim().to_string();
    Some((name, section))
}

fn section_priority(section: &str) -> u8 {
    match section.chars().next() {
        Some('1') => 3,
        Some('6') | Some('8') => 2,
        _ => 1,
    }
}
