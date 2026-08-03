//! Clone detection over normalized token windows.
//!
//! `RULES-CATALOG.md` warns that clinical SAS is full of boilerplate headers,
//! and that without care DUP001 produces nothing but noise. Two decisions
//! follow from that:
//!
//!   - **Comments are stripped before hashing.** The headers every program in
//!     a study shares are comments, so they cannot form a clone group at all.
//!     This is the single most important normalization step.
//!   - **Literals are normalized, identifiers are not.** A block copied and
//!     retuned — same derivation, different cut-off — is a real clone worth
//!     reporting. A block that merely has the same *shape* while working on
//!     different variables is not, and normalizing identifiers away would
//!     collapse the two.

use std::collections::HashMap;

use klew_lexer::{LexResult, Token, TokenKind};
use klew_model::{FileId, SourceSpan};

/// One occurrence of a duplicated run.
#[derive(Debug, Clone, PartialEq)]
pub struct CloneOccurrence {
    pub file: FileId,
    pub span: SourceSpan,
    /// Position within the file's significant-token sequence, for merging.
    pub start: usize,
    pub length: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CloneGroup {
    pub id: u32,
    /// Length of the duplicated run, in normalized tokens.
    pub token_count: u32,
    pub occurrences: Vec<CloneOccurrence>,
}

/// A file to search for clones.
#[derive(Debug, Clone, Copy)]
pub struct CloneUnit<'a> {
    pub file: FileId,
    pub lexed: &'a LexResult,
}

/// Finds runs of at least `min_tokens` normalized tokens appearing in more
/// than one place.
///
/// Overlapping windows in one file are merged, so a 90-token copy is reported
/// once at its true length rather than forty times at the window size.
pub fn find_clones(units: &[CloneUnit], min_tokens: usize) -> Vec<CloneGroup> {
    find_clones_with(units, min_tokens, false)
}

/// As [`find_clones`], optionally folding identifiers as well as literals.
///
/// With `fold_names`, two blocks that differ only in the variables and
/// datasets they name hash the same — the near-duplicate DUP002 looks for.
/// Structure is preserved because SAS keywords are left alone, so a data step
/// still cannot match a PROC SQL.
///
/// Far more aggressive than the exact pass, so it needs a longer minimum: at
/// short lengths every `data x; set y; run;` in the study is a match, which is
/// true and useless.
pub fn find_clones_with(
    units: &[CloneUnit],
    min_tokens: usize,
    fold_names: bool,
) -> Vec<CloneGroup> {
    if min_tokens == 0 {
        return Vec::new();
    }

    let normalized: Vec<(FileId, Vec<NormalizedToken>)> = units
        .iter()
        .map(|unit| (unit.file, normalize_with(unit.lexed, fold_names)))
        .collect();

    // Window signature -> the places it occurs. The signature is the sequence
    // itself rather than a hash, so a hash collision cannot invent a clone.
    let mut windows: HashMap<Vec<u64>, Vec<(usize, usize)>> = HashMap::new();

    for (file_index, (_, tokens)) in normalized.iter().enumerate() {
        if tokens.len() < min_tokens {
            continue;
        }
        for start in 0..=(tokens.len() - min_tokens) {
            let signature: Vec<u64> = tokens[start..start + min_tokens]
                .iter()
                .map(|t| t.hash)
                .collect();
            windows
                .entry(signature)
                .or_default()
                .push((file_index, start));
        }
    }

    // Consecutive windows have *different* signatures, so a long copy shows up
    // as a chain of one-position-apart matches rather than one long one.
    // Grouping matched pairs by their diagonal — the constant offset between
    // the two copies — and merging along it recovers the true length. Without
    // this every clone is reported at exactly the window size, which
    // understates a 200-token copy by an order of magnitude and makes the
    // DUP001 cost estimate meaningless.
    let mut diagonals: HashMap<(usize, usize, isize), Vec<usize>> = HashMap::new();

    for places in windows.values() {
        if places.len() < 2 {
            continue;
        }
        for (i, (left_file, left_start)) in places.iter().enumerate() {
            for (right_file, right_start) in places.iter().skip(i + 1) {
                let delta = *left_start as isize - *right_start as isize;
                if *left_file == *right_file && delta == 0 {
                    continue;
                }
                diagonals
                    .entry((*left_file, *right_file, delta))
                    .or_default()
                    .push(*left_start);
            }
        }
    }

    // Each run is a matched pair of regions; a block copied three times shows
    // up as three runs that share regions, and the union below rejoins them.
    let mut regions: Vec<(usize, usize, usize)> = Vec::new();
    let mut links: Vec<(usize, usize)> = Vec::new();

    // Sorted, because the regions below are interned in iteration order and a
    // HashMap gives a different one each run. Everything downstream — which
    // group survives pruning, which occurrence is first — inherits that.
    let mut ordered_diagonals: Vec<_> = diagonals.into_iter().collect();
    ordered_diagonals.sort_by_key(|((left, right, delta), _)| (*left, *right, *delta));

    for ((left_file, right_file, delta), mut starts) in ordered_diagonals {
        starts.sort_unstable();
        starts.dedup();

        let mut index = 0;
        while index < starts.len() {
            let first = starts[index];
            let mut last = first;
            while index + 1 < starts.len() && starts[index + 1] <= last + 1 {
                index += 1;
                last = starts[index];
            }
            index += 1;

            let length = last - first + min_tokens;
            let right_start = (first as isize - delta).max(0) as usize;

            let left_region = intern_region(&mut regions, (left_file, first, length));
            let right_region = intern_region(&mut regions, (right_file, right_start, length));
            links.push((left_region, right_region));
        }
    }

    let components = connected_components(regions.len(), &links);
    let mut by_component: HashMap<usize, Vec<usize>> = HashMap::new();
    for (region, component) in components.iter().enumerate() {
        by_component.entry(*component).or_default().push(region);
    }

    let mut groups: Vec<CloneGroup> = Vec::new();

    let mut ordered_components: Vec<_> = by_component.into_iter().collect();
    ordered_components.sort_by_key(|(component, _)| *component);

    for (_, members) in &ordered_components {
        let mut occurrences: Vec<CloneOccurrence> = members
            .iter()
            .filter_map(|region| {
                let (file_index, start, length) = regions[*region];
                let (file, tokens) = normalized.get(file_index)?;
                let first = tokens.get(start)?;
                let last = tokens.get(start + length - 1)?;
                Some(CloneOccurrence {
                    file: *file,
                    span: SourceSpan {
                        file: *file,
                        line_start: first.span.line_start,
                        line_end: last.span.line_end,
                        col_start: first.span.col_start,
                        col_end: last.span.col_end,
                    },
                    start,
                    length,
                })
            })
            .collect();

        occurrences.sort_by_key(|o| (o.file.0, o.start));

        // One copy can produce several overlapping regions, because the same
        // block matches on more than one diagonal. Without merging them, a
        // block duplicated once reports as five occurrences and the DUP001
        // cost estimate multiplies by four copies that do not exist.
        let mut merged: Vec<CloneOccurrence> = Vec::new();
        for occurrence in occurrences {
            match merged.last_mut() {
                Some(last)
                    if last.file == occurrence.file
                        && occurrence.start <= last.start + last.length =>
                {
                    let end = (occurrence.start + occurrence.length).max(last.start + last.length);
                    last.length = end - last.start;
                    last.span.line_end = last.span.line_end.max(occurrence.span.line_end);
                }
                _ => merged.push(occurrence),
            }
        }
        let occurrences = merged;

        if occurrences.len() < 2 {
            continue;
        }

        let token_count = occurrences
            .iter()
            .map(|o| o.length)
            .min()
            .unwrap_or(min_tokens) as u32;

        groups.push(CloneGroup {
            id: 0,
            token_count,
            occurrences,
        });
    }

    // Keep the longest clone covering a given location and drop the rest, so
    // one copied block is one finding rather than a family of nested ones.
    //
    // The tie-break down to the first occurrence's position is not cosmetic:
    // the groups arrive in HashMap order, and without a total ordering the
    // pruning below keeps a different member of a tied set on each run. That
    // makes the finding list — and so `audit.json` — differ between two runs
    // over identical input.
    groups.sort_by(|a, b| {
        b.token_count
            .cmp(&a.token_count)
            .then_with(|| b.occurrences.len().cmp(&a.occurrences.len()))
            .then_with(|| {
                let left = a.occurrences.first().map(|o| (o.file.0, o.start));
                let right = b.occurrences.first().map(|o| (o.file.0, o.start));
                left.cmp(&right)
            })
    });

    let mut kept: Vec<CloneGroup> = Vec::new();
    for group in groups {
        let overlaps_kept = group.occurrences.iter().any(|occurrence| {
            kept.iter().any(|existing| {
                existing.occurrences.iter().any(|other| {
                    other.file == occurrence.file
                        && occurrence.start < other.start + other.length
                        && other.start < occurrence.start + occurrence.length
                })
            })
        });
        if !overlaps_kept {
            kept.push(group);
        }
    }

    for (index, group) in kept.iter_mut().enumerate() {
        group.id = index as u32;
    }
    kept.sort_by_key(|g| g.id);
    kept
}

/// Total duplicated tokens per file, for the risk score.
pub fn duplicated_tokens(groups: &[CloneGroup]) -> HashMap<FileId, usize> {
    let mut out: HashMap<FileId, usize> = HashMap::new();
    for group in groups {
        for occurrence in &group.occurrences {
            *out.entry(occurrence.file).or_default() += occurrence.length;
        }
    }
    out
}

/// Reuses an identical or containing region rather than adding a duplicate,
/// so a block copied three times yields three regions and not six.
fn intern_region(
    regions: &mut Vec<(usize, usize, usize)>,
    candidate: (usize, usize, usize),
) -> usize {
    if let Some(index) = regions.iter().position(|existing| {
        existing.0 == candidate.0
            && existing.1 <= candidate.1
            && candidate.1 + candidate.2 <= existing.1 + existing.2
    }) {
        return index;
    }
    regions.push(candidate);
    regions.len() - 1
}

/// Union-find over region links, so the copies of one block end up in one
/// group however many pairs the diagonal scan produced.
fn connected_components(count: usize, links: &[(usize, usize)]) -> Vec<usize> {
    let mut parent: Vec<usize> = (0..count).collect();

    fn find(parent: &mut [usize], mut node: usize) -> usize {
        while parent[node] != node {
            parent[node] = parent[parent[node]];
            node = parent[node];
        }
        node
    }

    for (left, right) in links {
        let (a, b) = (find(&mut parent, *left), find(&mut parent, *right));
        if a != b {
            parent[a] = b;
        }
    }

    (0..count).map(|node| find(&mut parent, node)).collect()
}

struct NormalizedToken {
    hash: u64,
    span: SourceSpan,
}

/// Drops trivia, folds case, and replaces literals with a placeholder for
/// their kind.
fn normalize(lexed: &LexResult) -> Vec<NormalizedToken> {
    normalize_with(lexed, false)
}

fn normalize_with(lexed: &LexResult, fold_names: bool) -> Vec<NormalizedToken> {
    lexed
        .tokens
        .iter()
        .filter(|token| !token.is_trivia())
        .map(|token| NormalizedToken {
            hash: hash_token_with(token, &lexed.source, fold_names),
            span: token.span,
        })
        .collect()
}

fn hash_token_with(token: &Token, source: &str, fold_names: bool) -> u64 {
    // A literal's value is not what makes two blocks the same derivation; a
    // threshold changed from 120 to 140 is still the same copied logic.
    let text = match token.kind {
        TokenKind::Str { .. } => "\u{1}str".to_string(),
        TokenKind::Number => "\u{1}num".to_string(),
        // Identifiers fold only for the near-duplicate pass. Keywords never
        // do: that is what keeps a data step from matching a PROC SQL, and
        // without it every block in the study is a near-duplicate of every
        // other.
        TokenKind::Word if fold_names => {
            let word = token.text(source).to_ascii_lowercase();
            if is_sas_keyword(&word) {
                word
            } else {
                "\u{1}name".to_string()
            }
        }
        _ => token.text(source).to_ascii_lowercase(),
    };

    // FNV-1a: no dependency, and collisions cannot invent a clone because the
    // full signature is compared, not just a digest.
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in text.as_bytes() {
        hash ^= *byte as u64;
        hash = hash.wrapping_mul(0x1000_0000_01b3);
    }
    hash
}

/// How much of two programs is the same code, 0.0–1.0.
///
/// The measure behind QC010. Double programming only validates anything if
/// the two implementations are independent; if the QC programmer started from
/// a copy of the DEV program, `PROC COMPARE` passes and proves nothing. No
/// other tool looks for this, and it reaches regulators.
///
/// Jaccard overlap of normalized k-token shingles. Normalized, so renaming a
/// variable or changing a threshold does not disguise a copy; shingles rather
/// than a token bag, so two programs that use the same vocabulary in a
/// different order do not look alike.
///
/// Returns `None` when either program is too short to shingle, which is not
/// the same as "independent" and must not be reported as such.
pub fn similarity(a: &LexResult, b: &LexResult, k: usize) -> Option<f32> {
    let left = shingles(a, k);
    let right = shingles(b, k);
    if left.is_empty() || right.is_empty() {
        return None;
    }

    let shared = left.intersection(&right).count();
    let total = left.union(&right).count();
    if total == 0 {
        return None;
    }
    Some(shared as f32 / total as f32)
}

/// Hashes of every window of `k` consecutive normalized tokens.
fn shingles(lexed: &LexResult, k: usize) -> std::collections::HashSet<u64> {
    let tokens = normalize(lexed);
    let mut out = std::collections::HashSet::new();
    if tokens.len() < k || k == 0 {
        return out;
    }
    for window in tokens.windows(k) {
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        for token in window {
            hash ^= token.hash;
            hash = hash.wrapping_mul(0x1000_0000_01b3);
        }
        out.insert(hash);
    }
    out
}

/// Words that carry structure rather than naming something.
///
/// Kept deliberately generous. A keyword wrongly folded as a name loses the
/// structure that stops unrelated blocks matching; a name wrongly kept as a
/// keyword only makes the near-duplicate pass a little stricter, which is the
/// safer direction to be wrong in.
fn is_sas_keyword(word: &str) -> bool {
    matches!(
        word,
        // Step and statement
        "data" | "set" | "merge" | "update" | "modify" | "by" | "run" | "quit" | "proc"
        | "output" | "keep" | "drop" | "rename" | "length" | "label" | "format" | "informat"
        | "retain" | "array" | "where" | "if" | "then" | "else" | "do" | "end" | "while"
        | "until" | "select" | "when" | "otherwise" | "return" | "stop" | "delete" | "put"
        | "input" | "infile" | "datalines" | "cards" | "attrib" | "call" | "link"
        // SQL
        | "create" | "table" | "as" | "from" | "join" | "left" | "right" | "inner" | "outer"
        | "full" | "on" | "group" | "having" | "order" | "union" | "insert" | "into"
        | "values" | "distinct" | "count" | "sum" | "mean" | "min" | "max" | "case"
        // Macro
        | "%macro" | "%mend" | "%let" | "%if" | "%then" | "%else" | "%do" | "%end" | "%put"
        | "%local" | "%global" | "%to" | "%by"
        // Operators written as words
        | "and" | "or" | "not" | "eq" | "ne" | "gt" | "lt" | "ge" | "le" | "in"
    )
}
