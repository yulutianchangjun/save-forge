//! Locating the game's save files.
//!
//! Steam keeps them at `<steam>/userdata/<account id>/582010/remote/SAVEDATA1000`.
//! The Steam root comes from the registry when available, then from the usual
//! install locations; every drive is probed for a portable Steam install, and
//! Steam library folders are followed through `libraryfolders.vdf`.

use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::crypto;
use crate::model::edit::hunter_names;

pub const APP_ID: &str = "582010";
pub const SAVE_NAME: &str = "SAVEDATA1000";

#[derive(Debug, Clone, Serialize)]
pub struct SaveCandidate {
    pub path: String,
    /// Steam account id (the folder under `userdata`).
    pub account_id: u32,
    pub size: u64,
    pub modified_ms: u64,
    pub names: Vec<String>,
    pub hash_ok: bool,
    pub regions_ok: bool,
    /// True for the save the app currently has open.
    pub current: bool,
}

fn steam_roots_from_registry() -> Vec<PathBuf> {
    #[cfg(windows)]
    {
        use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
        use winreg::RegKey;
        let mut out = Vec::new();
        if let Ok(key) = RegKey::predef(HKEY_CURRENT_USER).open_subkey("Software\\Valve\\Steam") {
            if let Ok(path) = key.get_value::<String, _>("SteamPath") {
                out.push(PathBuf::from(path.replace('/', "\\")));
            }
        }
        if let Ok(key) = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey("SOFTWARE\\WOW6432Node\\Valve\\Steam") {
            if let Ok(path) = key.get_value::<String, _>("InstallPath") {
                out.push(PathBuf::from(path.replace('/', "\\")));
            }
        }
        out
    }
    #[cfg(not(windows))]
    {
        Vec::new()
    }
}

fn steam_roots_from_drives() -> Vec<PathBuf> {
    let mut out = Vec::new();
    for letter in b'C'..=b'Z' {
        let root = PathBuf::from(format!("{}:\\", letter as char));
        for candidate in ["Steam", "Program Files (x86)\\Steam", "Program Files\\Steam", "Games\\Steam"] {
            let p = root.join(candidate);
            if p.join("userdata").is_dir() || p.join("steamapps").is_dir() {
                out.push(p);
            }
        }
    }
    out
}

/// Extra library folders declared by each Steam root.
fn library_roots(steam: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let vdf = steam.join("steamapps").join("libraryfolders.vdf");
    if let Ok(text) = std::fs::read_to_string(&vdf) {
        for line in text.lines() {
            let line = line.trim();
            if !line.starts_with("\"path\"") {
                continue;
            }
            if let Some(value) = line.split('"').nth(3) {
                let p = PathBuf::from(value.replace("\\\\", "\\"));
                if p.is_dir() {
                    out.push(p);
                }
            }
        }
    }
    out
}

fn modified_ms(path: &Path) -> u64 {
    std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Reads header fields without keeping the 11 MB image around.
fn probe(path: &Path) -> Option<(Vec<String>, bool, bool)> {
    let mut raw = std::fs::read(path).ok()?;
    if raw.len() != crypto::SAVE_SIZE {
        return None;
    }
    let report = crypto::decrypt(&mut raw).ok()?;
    let names = hunter_names(&raw);
    Some((names, report.hash_ok, report.regions.iter().all(|r| r.checksum_ok)))
}

/// Every candidate save found on this machine, newest first.
pub fn scan(current: Option<&Path>) -> Vec<SaveCandidate> {
    let mut roots: Vec<PathBuf> = Vec::new();
    roots.extend(steam_roots_from_registry());
    roots.extend(steam_roots_from_drives());
    for steam in roots.clone() {
        roots.extend(library_roots(&steam));
    }

    let mut seen = std::collections::BTreeSet::new();
    let mut out = Vec::new();

    for steam in roots {
        let userdata = steam.join("userdata");
        let Ok(entries) = std::fs::read_dir(&userdata) else { continue };
        for entry in entries.flatten() {
            let Ok(account) = entry.file_name().to_string_lossy().parse::<u32>() else { continue };
            let path = entry.path().join(APP_ID).join("remote").join(SAVE_NAME);
            if !path.is_file() {
                continue;
            }
            let key = path.to_string_lossy().to_lowercase();
            if !seen.insert(key) {
                continue;
            }
            let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
            let (names, hash_ok, regions_ok) = match probe(&path) {
                Some(v) => v,
                None => (vec!["—".into(), "—".into(), "—".into()], false, false),
            };
            out.push(SaveCandidate {
                current: current.map(|c| c == path).unwrap_or(false),
                path: path.display().to_string(),
                account_id: account,
                size,
                modified_ms: modified_ms(&path),
                names,
                hash_ok,
                regions_ok,
            });
        }
    }

    out.sort_by(|a, b| b.modified_ms.cmp(&a.modified_ms));
    out
}
