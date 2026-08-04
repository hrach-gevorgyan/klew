//! Finding the SAS files in a project directory.

use std::{
    fs,
    path::{Path, PathBuf},
};

/// Directories that never contain study code and would only add noise.
const SKIPPED: &[&str] = &["target", "node_modules", ".git", ".svn", "__pycache__"];

#[derive(Debug)]
pub struct DiscoveredFile {
    /// Relative to the project root, forward slashes — this is the program's
    /// identity in the graph and in the report.
    pub path: String,
    pub bytes: Vec<u8>,
}

/// Walks a project directory for `.sas` files, in a stable order.
///
/// Unreadable files are skipped with a note rather than failing the run: a
/// permission problem on one file is not a reason to refuse to analyse the
/// other nine hundred (`CONSTRAINTS.md` C8).
pub fn discover(root: &Path) -> (Vec<DiscoveredFile>, Vec<String>) {
    let (found, _, notes) = discover_all(root);
    (found, notes)
}

/// As [`discover`], and also the project-relative paths of everything that is
/// not a `.sas` file.
///
/// Those paths are never read — only their names matter. Layout detection needs
/// them because a folder holding RTFs and a folder holding programs can have
/// the same name, and what is in it is the only thing that says which is which.
pub fn discover_all(root: &Path) -> (Vec<DiscoveredFile>, Vec<String>, Vec<String>) {
    let mut found = Vec::new();
    let mut other = Vec::new();
    let mut notes = Vec::new();
    walk(root, root, &mut found, &mut other, &mut notes);
    found.sort_by(|a, b| a.path.cmp(&b.path));
    other.sort();
    (found, other, notes)
}

fn walk(
    dir: &Path,
    root: &Path,
    found: &mut Vec<DiscoveredFile>,
    other: &mut Vec<String>,
    notes: &mut Vec<String>,
) {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) => {
            notes.push(format!("{}: {error}", dir.display()));
            return;
        }
    };

    let mut paths: Vec<PathBuf> = entries.flatten().map(|entry| entry.path()).collect();
    paths.sort();

    for path in paths {
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default()
            .to_string();

        if path.is_dir() {
            if SKIPPED.contains(&name.as_str()) || name.starts_with('.') {
                continue;
            }
            walk(&path, root, found, other, notes);
            continue;
        }

        let is_sas = path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("sas"));
        if !is_sas {
            other.push(relative(&path, root));
            continue;
        }

        match fs::read(&path) {
            Ok(bytes) => found.push(DiscoveredFile {
                path: relative(&path, root),
                bytes,
            }),
            Err(error) => notes.push(format!("{}: {error}", path.display())),
        }
    }
}

fn relative(path: &Path, root: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}
