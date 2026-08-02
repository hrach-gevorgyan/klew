//! The Phase 2 gate: every macro definition and step boundary in
//! `fixtures/parser/` matched against `expected_blocks.toml`, which was written
//! by hand from reading the SAS.
//!
//! The comparison is exact and ordered. A block Klew finds that the file does
//! not list is as much a failure as one it misses — an invented step is a
//! lineage edge attached to code that does not exist.

use std::{collections::BTreeMap, fs, path::PathBuf};

use klew_lexer::lex;
use klew_model::FileId;
use klew_sas::{parse_structure, Block, StructuralParse, Terminator};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
struct Expectations {
    files: BTreeMap<String, FileExpectation>,
}

#[derive(Debug, Deserialize)]
struct FileExpectation {
    blocks: Vec<ExpectedBlock>,
    diagnostics: Vec<String>,
}

#[derive(Debug, Deserialize, PartialEq)]
struct ExpectedBlock {
    depth: usize,
    block: String,
    start: u32,
    end: u32,
    terminator: String,
}

fn fixtures_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/parser")
}

fn load_expectations() -> Expectations {
    let path = fixtures_dir().join("expected_blocks.toml");
    let text = fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    toml::from_str(&text).unwrap_or_else(|e| panic!("parse {}: {e}", path.display()))
}

fn actual_blocks(parse: &StructuralParse) -> Vec<ExpectedBlock> {
    fn walk(block: &Block, depth: usize, out: &mut Vec<ExpectedBlock>) {
        out.push(ExpectedBlock {
            depth,
            block: block.label(),
            start: block.span.line_start,
            end: block.span.line_end,
            terminator: format!("{:?}", block.terminator),
        });
        for child in &block.children {
            walk(child, depth + 1, out);
        }
    }

    let mut out = Vec::new();
    for block in &parse.blocks {
        walk(block, 0, &mut out);
    }
    out
}

/// One line per block, so a failure reads as a diff rather than a wall of
/// derived structs.
fn render(blocks: &[ExpectedBlock]) -> String {
    blocks
        .iter()
        .map(|b| {
            format!(
                "{}{} [{}-{}] {}",
                "  ".repeat(b.depth),
                b.block,
                b.start,
                b.end,
                b.terminator
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn every_block_boundary_matches_the_hand_written_expectations() {
    let expectations = load_expectations();
    let mut failures = Vec::new();

    for (name, expected) in &expectations.files {
        let path = fixtures_dir().join(name);
        let bytes = fs::read(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
        let lexed = lex(FileId(0), &bytes);
        let parse = parse_structure(FileId(0), &lexed);
        let actual = actual_blocks(&parse);

        if actual != expected.blocks {
            failures.push(format!(
                "\n{name}\n  expected:\n{}\n  actual:\n{}",
                indent(&render(&expected.blocks)),
                indent(&render(&actual)),
            ));
        }

        let actual_diagnostics: Vec<String> = parse
            .diagnostics
            .iter()
            .map(|d| format!("{:?}", d.kind))
            .collect();
        if actual_diagnostics != expected.diagnostics {
            failures.push(format!(
                "\n{name} diagnostics\n  expected: {:?}\n  actual:   {:?}\n  messages: {:?}",
                expected.diagnostics,
                actual_diagnostics,
                parse
                    .diagnostics
                    .iter()
                    .map(|d| d.message.as_str())
                    .collect::<Vec<_>>()
            ));
        }
    }

    assert!(
        failures.is_empty(),
        "{} fixture(s) disagree with expected_blocks.toml:{}",
        failures.len(),
        failures.join("")
    );
}

fn indent(text: &str) -> String {
    text.lines()
        .map(|l| format!("    {l}"))
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn the_expectations_cover_every_parser_fixture() {
    // A fixture with no expectations is a fixture that proves nothing, and it
    // would be invisible in the test above.
    let expectations = load_expectations();

    let mut missing: Vec<String> = Vec::new();
    for entry in fs::read_dir(fixtures_dir())
        .expect("read fixtures/parser")
        .flatten()
    {
        let path = entry.path();
        if path.extension().is_some_and(|e| e == "sas") {
            let name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or_default()
                .to_string();
            if !expectations.files.contains_key(&name) {
                missing.push(name);
            }
        }
    }
    missing.sort();

    assert!(
        missing.is_empty(),
        "these fixtures have no entry in expected_blocks.toml: {missing:?}"
    );
}

#[test]
fn spans_of_every_block_point_at_real_lines() {
    let expectations = load_expectations();

    for name in expectations.files.keys() {
        let path = fixtures_dir().join(name);
        let bytes = fs::read(&path).expect("read fixture");
        let line_count = String::from_utf8_lossy(&bytes).lines().count() as u32;

        let lexed = lex(FileId(0), &bytes);
        let parse = parse_structure(FileId(0), &lexed);

        for block in parse.all_blocks() {
            assert!(
                block.span.line_start >= 1 && block.span.line_end <= line_count,
                "{name}: {} spans {}-{} but the file has {line_count} lines",
                block.label(),
                block.span.line_start,
                block.span.line_end
            );
            assert!(
                block.span.line_end >= block.span.line_start,
                "{name}: {} ends before it starts",
                block.label()
            );
        }
    }
}

#[test]
fn no_project_fixture_panics_or_loses_its_file() {
    // Pass 1 over every project fixture, including broken_study. The gate here
    // is only that a malformed file yields diagnostics and a partial result —
    // block-level expectations for these projects arrive in Phase 4.
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/projects");
    let mut checked = 0;

    for path in walk_sas(&root) {
        let bytes = fs::read(&path).expect("read fixture");
        let lexed = lex(FileId(0), &bytes);
        let parse = parse_structure(FileId(0), &lexed);

        for block in parse.all_blocks() {
            assert!(
                block.tokens.end as usize <= lexed.tokens.len(),
                "{}: block token range runs past the token stream",
                path.display()
            );
            assert!(
                block.tokens.start < block.tokens.end,
                "{}: empty block token range",
                path.display()
            );
        }
        checked += 1;
    }

    assert!(checked > 40, "expected the project corpus, saw {checked}");
}

#[test]
fn broken_files_produce_diagnostics_rather_than_silence() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/projects/broken_study/programs");

    for (name, expected_kind) in [
        ("missing_mend.sas", "MissingStepTerminator"),
        ("truncated.sas", "MissingStepTerminator"),
    ] {
        let bytes = fs::read(root.join(name)).expect("read fixture");
        let lexed = lex(FileId(0), &bytes);
        let parse = parse_structure(FileId(0), &lexed);

        let kinds: Vec<String> = parse
            .diagnostics
            .iter()
            .map(|d| format!("{:?}", d.kind))
            .collect();

        assert!(
            kinds.iter().any(|k| k == expected_kind),
            "{name}: expected a {expected_kind}, got {kinds:?}"
        );
    }
}

#[test]
fn an_unterminated_macro_still_yields_the_steps_inside_it() {
    // The failure that matters: giving up on the file and reporting nothing.
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/projects/broken_study/programs/missing_mend.sas");
    let bytes = fs::read(path).expect("read fixture");
    let lexed = lex(FileId(0), &bytes);
    let parse = parse_structure(FileId(0), &lexed);

    let labels: Vec<String> = parse.all_blocks().iter().map(|b| b.label()).collect();
    assert!(
        labels.contains(&"macro DERIVE_FLAGS".to_string()),
        "got {labels:?}"
    );
    assert!(labels.contains(&"data step".to_string()), "got {labels:?}");
    assert!(
        labels.contains(&"macro SECOND_MACRO".to_string()),
        "the second definition opens inside the first, as SAS does: {labels:?}"
    );
    assert!(
        parse
            .all_blocks()
            .iter()
            .any(|b| b.terminator == Terminator::EndOfFile),
        "DERIVE_FLAGS is never closed"
    );
}

fn walk_sas(dir: &PathBuf) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let Ok(entries) = fs::read_dir(dir) else {
        return out;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            out.extend(walk_sas(&path));
        } else if path.extension().is_some_and(|e| e == "sas") {
            out.push(path);
        }
    }
    out
}
