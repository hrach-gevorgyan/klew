//! The throwaway diagram. Its one real responsibility is not overstating what
//! Klew knows.

use klew_cli::mermaid::{render, Options};
use klew_graph::{build, ProgramInput, ProjectGraph};
use klew_lexer::lex;
use klew_model::FileId;
use klew_sas::{parse_project, ParsedFile, SourceFile};

fn graph_of(files: &[(&str, &str)]) -> ProjectGraph {
    let lexed: Vec<_> = files
        .iter()
        .enumerate()
        .map(|(i, (_, source))| lex(FileId(i as u32), source.as_bytes()))
        .collect();
    let sources: Vec<SourceFile> = files
        .iter()
        .zip(&lexed)
        .enumerate()
        .map(|(i, ((path, _), lexed))| SourceFile {
            file: FileId(i as u32),
            path,
            lexed,
        })
        .collect();
    let parsed: Vec<ParsedFile> = parse_project(&sources);
    let inputs: Vec<ProgramInput> = sources
        .iter()
        .zip(&parsed)
        .map(|(s, p)| ProgramInput {
            file: s.file,
            path: s.path,
            parsed: p,
        })
        .collect();
    build(&inputs)
}

#[test]
fn a_verified_reference_is_a_solid_arrow() {
    let graph = graph_of(&[("a.sas", "data sdtm.dm;\n set raw.demog;\nrun;\n")]);
    let diagram = render(&graph, Options::default()).diagram;

    assert!(diagram.contains("-->|writes|"), "{diagram}");
    assert!(diagram.contains("-->|reads|"), "{diagram}");
    assert!(
        !diagram.contains("-.->"),
        "nothing here is uncertain: {diagram}"
    );
}

#[test]
fn an_unverifiable_reference_is_drawn_differently() {
    // The point of the whole diagram. A name assembled at run time must not
    // look like one Klew confirmed.
    let graph = graph_of(&[("a.sas", "data sdtm.dm;\n set &unknown;\nrun;\n")]);
    let diagram = render(&graph, Options::default()).diagram;

    assert!(diagram.contains("-.->"), "dotted arrow expected: {diagram}");
    assert!(
        diagram.contains(":::unverified"),
        "and a distinct node class: {diagram}"
    );
}

#[test]
fn an_unresolvable_node_shows_what_was_written_not_the_guess() {
    let graph = graph_of(&[("a.sas", "data x;\n set &dsn;\nrun;\n")]);
    let diagram = render(&graph, Options::default()).diagram;

    assert!(
        diagram.contains("&dsn"),
        "show the source text, not a normalized invention: {diagram}"
    );
    assert!(
        !diagram.contains("WORK.&DSN"),
        "the library is unknown too: {diagram}"
    );
}

#[test]
fn the_default_view_is_lineage_only() {
    let graph = graph_of(&[(
        "a.sas",
        "%let x = 1;\nlibname raw \"/data\";\ndata sdtm.dm;\n set raw.demog;\nrun;\n",
    )]);

    let lineage = render(&graph, Options::default()).diagram;
    assert!(!lineage.contains("libname"), "{lineage}");

    let everything = render(
        &graph,
        Options {
            all_kinds: true,
            ..Options::default()
        },
    )
    .diagram;
    assert!(everything.contains("libname"), "{everything}");
}

#[test]
fn truncation_is_reported_rather_than_silent() {
    let sources: Vec<(String, String)> = (0..20)
        .map(|i| {
            (
                format!("p{i}.sas"),
                format!("data out{i};\n set in{i};\nrun;\n"),
            )
        })
        .collect();
    let files: Vec<(&str, &str)> = sources
        .iter()
        .map(|(p, s)| (p.as_str(), s.as_str()))
        .collect();

    let graph = graph_of(&files);
    let rendered = render(
        &graph,
        Options {
            max_nodes: 10,
            ..Options::default()
        },
    );

    assert!(
        rendered.omitted > 0,
        "the caller must be told what was dropped"
    );
}

#[test]
fn label_characters_that_break_mermaid_are_replaced() {
    // A name literal from an Excel extract contains spaces and quotes.
    let graph = graph_of(&[("a.sas", "data work.'ae log'n;\n set raw.'x[1]'n;\nrun;\n")]);
    let diagram = render(&graph, Options::default()).diagram;

    for line in diagram.lines().filter(|l| l.contains(":::")) {
        let label = line.split_once('[').map(|(_, rest)| rest).unwrap_or("");
        assert!(
            !label.contains('"'),
            "unescaped quote would break the diagram: {line}"
        );
    }
}

#[test]
fn an_empty_project_renders_a_valid_empty_diagram() {
    let graph = graph_of(&[("a.sas", "* nothing here ;\n")]);
    let diagram = render(&graph, Options::default()).diagram;
    assert!(diagram.starts_with("graph LR"));
}
