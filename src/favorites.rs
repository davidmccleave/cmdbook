use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::PathBuf;

fn favorites_path() -> PathBuf {
    let config_dir = std::env::var("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| {
            let home = std::env::var("HOME").unwrap_or_default();
            PathBuf::from(home).join(".config")
        });
    config_dir.join("cmdbook").join("favorites.txt")
}

pub fn load() -> HashSet<String> {
    match fs::read_to_string(favorites_path()) {
        Ok(contents) => contents
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .map(String::from)
            .collect(),
        Err(_) => HashSet::new(),
    }
}

pub fn save(favorites: &HashSet<String>) -> io::Result<()> {
    let path = favorites_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut names: Vec<&str> = favorites.iter().map(String::as_str).collect();
    names.sort();
    fs::write(path, names.join("\n"))
}
