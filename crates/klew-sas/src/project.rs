//! Whole-project parsing: `%include` resolution and the transitive scope it
//! creates.
//!
//! SAS compiles included text as if it were typed in place, so a program that
//! includes a macro library can call anything that library defines. Analysing
//! each file alone breaks lineage at exactly the point a reviewer looks: the
//! macro that produced ADSL lives in another file, so ADSL appears never to
//! have been written.
//!
//! Facts extracted from an included body belong to the *including* program —
//! it is the thing that causes the write — while their spans keep pointing at
//! the file the code is actually in, so "open the file, go to the line" still
//! works.

use std::collections::{BTreeSet, HashMap, HashSet};

use klew_lexer::{LexResult, TokenKind};
use klew_model::FileId;

use crate::{block::BlockKind, structure::StructuralParse};

/// A guard against an include chain that never ends. Real studies nest two or
/// three deep; anything approaching this is a loop the cycle check missed.
pub const MAX_INCLUDE_DEPTH: usize = 32;

/// One lexed file and where it sits in the project.
#[derive(Debug, Clone, Copy)]
pub struct SourceFile<'a> {
    pub file: FileId,
    /// Relative to the project root, which is what `%include` targets are
    /// matched against.
    pub path: &'a str,
    pub lexed: &'a LexResult,
}

/// Normalizes a path for comparison: forward slashes, uppercase, no leading
/// `./`. Case-insensitive because Windows and Linux disagree and the same
/// study gets analysed on both.
pub fn normalize_path(path: &str) -> String {
    path.replace('\\', "/")
        .trim_start_matches("./")
        .to_ascii_uppercase()
}

/// Whether an `%include` target refers to a given file. Includes are written
/// relative to wherever SAS happened to be run from, so matching is by path
/// suffix on a separator boundary rather than by equality — `setup.sas` must
/// not match `not_setup.sas`.
pub fn include_matches(file_path: &str, include_target: &str) -> bool {
    let file = normalize_path(file_path);
    let target = normalize_path(include_target);

    if file == target {
        return true;
    }
    match file.len().checked_sub(target.len()) {
        Some(offset) if offset > 0 => {
            file.ends_with(&target) && file.as_bytes().get(offset - 1) == Some(&b'/')
        }
        _ => false,
    }
}

/// The `%include` targets in one file, as written.
pub fn include_targets(lexed: &LexResult, structure: &StructuralParse) -> Vec<String> {
    let mut out = Vec::new();

    for block in structure.all_blocks() {
        if !matches!(block.kind, BlockKind::Include) {
            continue;
        }
        let range =
            block.tokens.start as usize..(block.tokens.end as usize).min(lexed.tokens.len());
        let target = lexed.tokens[range]
            .iter()
            .filter(|t| !t.is_trivia())
            .nth(1)
            .filter(|t| {
                matches!(
                    t.kind,
                    TokenKind::Str { .. } | TokenKind::Word | TokenKind::NameLiteral { .. }
                )
            })
            .map(|t| {
                t.text(&lexed.source)
                    .trim_matches(|c| c == '"' || c == '\'')
                    .to_string()
            });

        if let Some(target) = target {
            if !target.is_empty() {
                out.push(target);
            }
        }
    }

    out
}

/// Files each program pulls in, transitively, not counting itself.
///
/// A circular include resolves to the union of the cycle rather than looping:
/// SAS would recurse until it gave up, and reporting the cycle is `klew-graph`'s
/// job, not a reason to refuse to analyse the files.
pub fn include_closures(
    files: &[SourceFile],
    structures: &HashMap<FileId, StructuralParse>,
) -> HashMap<FileId, BTreeSet<FileId>> {
    let direct: HashMap<FileId, Vec<FileId>> = files
        .iter()
        .map(|source| {
            let targets = structures
                .get(&source.file)
                .map(|structure| include_targets(source.lexed, structure))
                .unwrap_or_default();

            let resolved = targets
                .iter()
                .filter_map(|target| {
                    files
                        .iter()
                        .find(|candidate| include_matches(candidate.path, target))
                        .map(|candidate| candidate.file)
                })
                .collect();

            (source.file, resolved)
        })
        .collect();

    files
        .iter()
        .map(|source| {
            let mut reached = BTreeSet::new();
            let mut queue = vec![(source.file, 0usize)];
            let mut seen: HashSet<FileId> = HashSet::from([source.file]);

            while let Some((current, depth)) = queue.pop() {
                if depth >= MAX_INCLUDE_DEPTH {
                    continue;
                }
                for included in direct.get(&current).into_iter().flatten() {
                    if seen.insert(*included) {
                        reached.insert(*included);
                        queue.push((*included, depth + 1));
                    }
                }
            }

            (source.file, reached)
        })
        .collect()
}
