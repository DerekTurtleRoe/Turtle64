//! Batch rename of verified-good dumps to their No-Intro (DAT) names.
//!
//! Planning is separate from execution so the UI can show a dry-run
//! preview. Nothing is ever overwritten: a rename whose destination already
//! exists (or is claimed by another planned rename) is skipped.

use crate::export::{ScanRecord, ScanStatus};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RenameAction {
    Rename,
    AlreadyNamed,
    /// Destination exists, or another file in this batch claims it.
    Conflict(String),
}

#[derive(Debug, Clone)]
pub struct RenamePlan {
    pub from: PathBuf,
    pub to: PathBuf,
    pub action: RenameAction,
}

/// Replaces characters that are invalid in file names on any supported
/// platform, strips control characters and trailing dots/spaces, and avoids
/// Windows reserved device names. Returns `None` if nothing usable remains.
pub fn sanitize_file_name(name: &str) -> Option<String> {
    let cleaned: String = name
        .chars()
        .map(|c| if matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') || c.is_control() { '_' } else { c })
        .collect();
    let cleaned = cleaned.trim_matches(|c: char| c == '.' || c == ' ').to_string();
    if cleaned.is_empty() {
        return None;
    }
    let stem = cleaned.split('.').next().unwrap_or("").to_ascii_uppercase();
    let reserved = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (stem.len() == 4 && (stem.starts_with("COM") || stem.starts_with("LPT")) && stem.as_bytes()[3].is_ascii_digit());
    Some(if reserved { format!("_{cleaned}") } else { cleaned })
}

/// Builds the rename plan for every verified record. The new name is the DAT
/// game name plus the file's existing extension.
pub fn plan_renames(records: &[ScanRecord]) -> Vec<RenamePlan> {
    let mut claimed: HashSet<PathBuf> = HashSet::new();
    let mut plans = Vec::new();
    for r in records.iter().filter(|r| r.status == ScanStatus::Verified) {
        let Some(dat_name) = &r.dat_name else { continue };
        let ext = r.path.extension().map(|e| e.to_string_lossy().to_string());
        let wanted = match &ext {
            Some(e) => format!("{dat_name}.{e}"),
            None => dat_name.clone(),
        };
        let Some(new_name) = sanitize_file_name(&wanted) else { continue };
        let to = r.path.with_file_name(&new_name);
        let action = classify(&r.path, &to, &mut claimed);
        plans.push(RenamePlan { from: r.path.clone(), to, action });
    }
    plans
}

fn classify(from: &Path, to: &Path, claimed: &mut HashSet<PathBuf>) -> RenameAction {
    let key = PathBuf::from(to.to_string_lossy().to_lowercase());
    if from == to {
        claimed.insert(key);
        return RenameAction::AlreadyNamed;
    }
    if claimed.contains(&key) {
        return RenameAction::Conflict("another file in this batch would get the same name (duplicate dump)".into());
    }
    if std::fs::symlink_metadata(to).is_ok() {
        return RenameAction::Conflict("a file with that name already exists".into());
    }
    claimed.insert(key);
    RenameAction::Rename
}

/// Performs the planned renames and returns one result per `Rename` entry.
/// A hard link reserves the destination without overwriting; this requires
/// filesystem hard-link support. If removing the original fails, both names
/// remain and the error reports the partial operation.
pub fn execute(plans: &[RenamePlan]) -> Vec<(PathBuf, PathBuf, Result<(), String>)> {
    plans
        .iter()
        .filter(|p| p.action == RenameAction::Rename)
        .map(|p| {
            let result = std::fs::symlink_metadata(&p.from).map_err(|e| e.to_string()).and_then(|metadata| {
                if !metadata.file_type().is_file() {
                    return Err("source is not a regular file".to_string());
                }
                std::fs::hard_link(&p.from, &p.to).map_err(|e| format!("cannot create destination without overwriting: {e}"))?;
                std::fs::remove_file(&p.from)
                    .map_err(|e| format!("destination created, but could not remove original; both names remain: {e}"))
            });
            (p.from.clone(), p.to.clone(), result)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn verified(path: &Path, name: &str) -> ScanRecord {
        let mut r = ScanRecord::from_error(path.to_path_buf(), String::new());
        r.status = ScanStatus::Verified;
        r.error = None;
        r.dat_name = Some(name.to_string());
        r
    }

    #[test]
    fn sanitizes_names() {
        assert_eq!(sanitize_file_name("Zelda: Ocarina/Time?.z64").as_deref(), Some("Zelda_ Ocarina_Time_.z64"));
        assert_eq!(sanitize_file_name("CON.z64").as_deref(), Some("_CON.z64"));
        assert_eq!(sanitize_file_name(" . ").as_deref(), None);
    }

    #[test]
    fn plans_renames_and_detects_conflicts() {
        let dir = std::env::temp_dir().join(format!("turtle64_rename_test_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let a = dir.join("a.z64");
        let b = dir.join("b.z64");
        let c = dir.join("Game (USA).z64");
        let taken = dir.join("Taken (USA).z64");
        for p in [&a, &b, &c, &taken] {
            std::fs::write(p, b"x").unwrap();
        }
        let recs = vec![
            verified(&a, "Game One (USA)"),
            verified(&b, "Game One (USA)"),
            verified(&c, "Game (USA)"),
            verified(&dir.join("d.z64"), "Taken (USA)"),
        ];
        let plans = plan_renames(&recs);
        assert_eq!(plans[0].action, RenameAction::Rename);
        assert!(matches!(plans[1].action, RenameAction::Conflict(_)));
        assert_eq!(plans[2].action, RenameAction::AlreadyNamed);
        assert!(matches!(plans[3].action, RenameAction::Conflict(_)));

        let results = execute(&plans);
        assert_eq!(results.len(), 1);
        assert!(results[0].2.is_ok());
        assert!(dir.join("Game One (USA).z64").exists() && !a.exists() && b.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn skips_non_verified() {
        let mut r = verified(Path::new("x.z64"), "N");
        r.status = ScanStatus::BadDump;
        assert!(plan_renames(&[r]).is_empty());
    }

    #[test]
    fn refuses_destination_created_after_preview() {
        let dir = std::env::temp_dir().join(format!("turtle64_rename_race_{}_{}", std::process::id(), line!()));
        std::fs::create_dir_all(&dir).unwrap();
        let from = dir.join("source.z64");
        let to = dir.join("Game.z64");
        std::fs::write(&from, b"source").unwrap();
        let plans = plan_renames(&[verified(&from, "Game")]);
        assert_eq!(plans[0].action, RenameAction::Rename);
        std::fs::write(&to, b"existing").unwrap();
        assert!(execute(&plans)[0].2.is_err());
        assert_eq!(std::fs::read(&from).unwrap(), b"source");
        assert_eq!(std::fs::read(&to).unwrap(), b"existing");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
