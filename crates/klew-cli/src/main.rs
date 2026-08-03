//! The `klew` binary.
//!
//! Only `klew graph` exists so far, and it is a throwaway (`ROADMAP.md`): the
//! real report is Phase 7. It exists because four phases produced nothing
//! visible, and because looking at a real study's lineage is the fastest way
//! to notice the graph is wrong.

use std::{path::PathBuf, process::ExitCode};

use klew_cli::{
    discover::discover,
    mermaid::{self, Options},
};
use klew_graph::{build, ProgramInput};
use klew_lexer::lex;
use klew_model::FileId;
use klew_sas::{parse_project, ParsedFile, SourceFile};

const USAGE: &str = "\
klew — local-first static analysis for clinical programming codebases

USAGE:
    klew graph <project-directory> [OPTIONS]

OPTIONS:
    --output <file>     write the diagram to a file instead of stdout
    --all               include macros, libraries and macro variables,
                        not just programs and datasets
    --max-nodes <n>     cap the diagram size (default 300); anything
                        dropped is reported, never silently omitted
    --help              show this message

The diagram is Mermaid. Paste it into any Mermaid viewer, or a Markdown
file that renders it.

Solid arrows are references Klew could verify. Dotted arrows and red
nodes are references it could not — a name assembled at run time, or a
macro variable it cannot resolve. They are drawn differently on purpose:
the picture must not imply more certainty than the analysis has.
";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();

    if args.is_empty() || args.iter().any(|a| a == "--help" || a == "-h") {
        println!("{USAGE}");
        return ExitCode::SUCCESS;
    }

    match args[0].as_str() {
        "graph" => match graph_command(&args[1..]) {
            Ok(()) => ExitCode::SUCCESS,
            Err(message) => {
                eprintln!("error: {message}");
                ExitCode::FAILURE
            }
        },
        other => {
            eprintln!("error: unknown command `{other}`\n\n{USAGE}");
            ExitCode::FAILURE
        }
    }
}

fn graph_command(args: &[String]) -> Result<(), String> {
    let mut root: Option<PathBuf> = None;
    let mut output: Option<PathBuf> = None;
    let mut options = Options::default();

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--all" => options.all_kinds = true,
            "--output" => {
                i += 1;
                output = Some(PathBuf::from(
                    args.get(i).ok_or("--output needs a file path")?,
                ));
            }
            "--max-nodes" => {
                i += 1;
                options.max_nodes = args
                    .get(i)
                    .ok_or("--max-nodes needs a number")?
                    .parse()
                    .map_err(|_| "--max-nodes needs a number")?;
            }
            other if other.starts_with('-') => {
                return Err(format!("unknown option `{other}`"));
            }
            other => root = Some(PathBuf::from(other)),
        }
        i += 1;
    }

    // One of the only two fatal errors there is (`ARCHITECTURE.md`).
    let root = root.ok_or("no project directory given")?;
    if !root.is_dir() {
        return Err(format!("{} is not a directory", root.display()));
    }

    let (files, notes) = discover(&root);
    for note in &notes {
        eprintln!("skipped: {note}");
    }
    if files.is_empty() {
        return Err(format!("no .sas files under {}", root.display()));
    }

    let lexed: Vec<_> = files
        .iter()
        .enumerate()
        .map(|(i, file)| lex(FileId(i as u32), &file.bytes))
        .collect();

    let sources: Vec<SourceFile> = files
        .iter()
        .zip(&lexed)
        .enumerate()
        .map(|(i, (file, lexed))| SourceFile {
            file: FileId(i as u32),
            path: &file.path,
            lexed,
        })
        .collect();

    let parsed: Vec<ParsedFile> = parse_project(&sources);

    let inputs: Vec<ProgramInput> = sources
        .iter()
        .zip(&parsed)
        .map(|(source, parsed)| ProgramInput {
            file: source.file,
            path: source.path,
            parsed,
        })
        .collect();

    let graph = build(&inputs);
    let rendered = mermaid::render(&graph, options);

    match &output {
        Some(path) => {
            // The other fatal error.
            std::fs::write(path, &rendered.diagram)
                .map_err(|e| format!("cannot write {}: {e}", path.display()))?;
            eprintln!("wrote {}", path.display());
        }
        None => println!("{}", rendered.diagram),
    }

    summarize(&graph, files.len(), rendered.omitted);
    Ok(())
}

/// Goes to stderr so the diagram can be piped without the summary in it.
fn summarize(graph: &klew_graph::ProjectGraph, file_count: usize, omitted: usize) {
    let datasets = graph
        .entities()
        .iter()
        .filter(|e| e.kind == klew_model::EntityKind::Dataset)
        .count();

    eprintln!(
        "\n{file_count} programs, {datasets} datasets, {} edges",
        graph.edges().len()
    );

    match graph.resolution_coverage() {
        Some(coverage) => eprintln!(
            "resolution coverage: {:.1}% of dataset references could be verified",
            coverage * 100.0
        ),
        None => eprintln!("resolution coverage: no dataset references found"),
    }

    let cycles = graph.cycles();
    if !cycles.is_empty() {
        eprintln!("{} circular dependency group(s):", cycles.len());
        for cycle in cycles.iter().take(5) {
            let names: Vec<&str> = cycle
                .iter()
                .filter_map(|id| graph.entity(*id))
                .map(|e| e.name.as_str())
                .collect();
            eprintln!("  {}", names.join(" -> "));
        }
    }

    if !graph.diagnostics().is_empty() {
        eprintln!(
            "{} diagnostic(s) — things Klew could not fully interpret",
            graph.diagnostics().len()
        );
    }

    if omitted > 0 {
        eprintln!(
            "{omitted} node(s) left out of the diagram by --max-nodes; \
             the busiest were kept"
        );
    }
}
