//! The `klew` binary.
//!
//! `klew audit` is the real command: it runs every phase and writes
//! `audit.json` and the self-contained `audit.html`.
//!
//! `klew graph` remains from before the report existed. It prints a Mermaid
//! diagram and is kept because piping lineage into a Markdown file is
//! occasionally the fastest way to eyeball a graph, not because the report
//! needs it.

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
    klew audit  <project-directory> [OPTIONS]
    klew impact <project-directory> <dataset-or-output>
    klew graph  <project-directory> [OPTIONS]

`klew impact ADAM.ADSL` answers the question a spec change raises: what has
to be re-run, and which deliverables could move. Names are matched without
regard to case, and a bare member name matches any library.

AUDIT OPTIONS:
    --output-dir <dir>  where to write audit.json and audit.html (default: .)
    --no-snippets       omit source text from the report, keeping spans, for
                        when the report travels under looser controls than
                        the code it describes
    --logs <dir>        a directory of .log files from a real run. Optional:
                        without it Klew reports that no logs were given,
                        never that no errors were found
    --now <unix>        fix the clock, for a reproducible run
    --review <file>     a report somebody has reviewed, to carry its decisions
                        forward. Without it, an audit.html already in the
                        output folder is used, so re-running never loses a
                        decision

Open the report and set a finding to In review or Closed as you work through
them, then press Save report. The decisions are stored inside the report
itself — there is no file to keep beside the study — and the next run reads
them back out of it. Closing needs a reason, who closed it and when; a close
with no rationale is refused. Closed findings stay in the report, marked as
closed: they are never hidden, and only they come out of the count.

HOW MUCH IS READ
    Every .sas under the study, by default. Nothing is missed, and an archive
    folder or a vendor drop is read as part of the study — so anything no
    program here builds is reported as unexplained.

    A study whose structure is written down can say so instead:

        [layout]
        mode     = \"declared\"
        programs = [\"pgm/sdtm\", \"pgm/adam\", \"pgm/tlf\"]
        qc       = [\"pgm/qc\"]
        logs     = [\"logs\", \"saslogs\"]
        output   = [\"output/tables\", \"output/listings\"]

    Then only those folders are read, and the run says how many .sas files it
    left outside them. Detection fills this in as a starting point; it is a
    suggestion, never an answer, because every study is laid out differently.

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
        "audit" => match audit_command(&args[1..]) {
            Ok(()) => ExitCode::SUCCESS,
            Err(message) => {
                eprintln!("error: {message}");
                ExitCode::FAILURE
            }
        },
        "impact" => match impact_command(&args[1..]) {
            Ok(()) => ExitCode::SUCCESS,
            Err(message) => {
                eprintln!("error: {message}");
                ExitCode::FAILURE
            }
        },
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

/// `klew impact <project> <name>` — what breaks if this changes.
///
/// Prints to stdout in the shape a change-control form wants, because that is
/// where the answer ends up.
fn impact_command(args: &[String]) -> Result<(), String> {
    let root = PathBuf::from(args.first().ok_or("no project directory given")?);
    let wanted = args
        .get(1)
        .ok_or("no dataset or output named; try `klew impact <project> ADAM.ADSL`")?
        .to_ascii_uppercase();

    if !root.is_dir() {
        return Err(format!("{} is not a directory", root.display()));
    }

    let (files, _) = discover(&root);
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

    let config = klew_cli::config::Config::load_from_project(&root).map_err(|e| e.to_string())?;
    let parsed: Vec<ParsedFile> = klew_sas::parse_project_with(
        &sources,
        &klew_sas::ExtractConfig {
            output_macros: config.output_macros.clone(),
        },
    );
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

    // A bare member name matches any library, because nobody says
    // "ADAM.ADSL" out loud when they mean ADSL.
    let matches: Vec<&klew_model::Entity> = graph
        .entities()
        .iter()
        .filter(|e| {
            matches!(
                e.kind,
                klew_model::EntityKind::Dataset | klew_model::EntityKind::Output
            )
        })
        .filter(|e| {
            e.name == wanted
                || e.name
                    .split_once('.')
                    .is_some_and(|(_, member)| member == wanted)
        })
        .collect();

    let entity = match matches.len() {
        0 => {
            return Err(format!(
                "no dataset or output called `{wanted}` in {}",
                root.display()
            ))
        }
        1 => matches[0],
        _ => {
            let names: Vec<&str> = matches.iter().map(|e| e.name.as_str()).collect();
            return Err(format!(
                "`{wanted}` is ambiguous — did you mean {}?",
                names.join(", ")
            ));
        }
    };

    let downstream = graph.lineage_forward(entity.id);
    let named = |kind: klew_model::EntityKind| -> Vec<String> {
        let mut out: Vec<String> = downstream
            .iter()
            .filter_map(|id| graph.entity(*id))
            .filter(|e| e.kind == kind)
            // The walk goes through placeholders; naming one as something to
            // re-run does not help anyone filling in a change-control form.
            .filter(|e| !e.is_synthetic)
            .map(|e| e.name.clone())
            .collect();
        out.sort();
        out
    };

    let programs = named(klew_model::EntityKind::Program);
    let outputs = named(klew_model::EntityKind::Output);
    let datasets = named(klew_model::EntityKind::Dataset);

    println!("Impact of a change to {}", entity.name);
    println!("Project: {}", root.display());
    println!();

    if programs.is_empty() && outputs.is_empty() {
        println!("Nothing downstream. Either this is a final deliverable, or");
        println!("nothing in the scanned code reads it.");
        return Ok(());
    }

    println!(
        "{} program(s) to re-run, {} dataset(s) rebuilt, {} deliverable(s) affected:",
        programs.len(),
        datasets.len(),
        outputs.len()
    );
    println!();

    println!("Programs to re-run:");
    for name in &programs {
        println!("    {name}");
    }

    if !outputs.is_empty() {
        println!();
        println!("Deliverables whose numbers could move:");
        for name in &outputs {
            println!("    {name}");
        }
    }

    if !datasets.is_empty() {
        println!();
        println!("Datasets rebuilt:");
        for name in &datasets {
            println!("    {name}");
        }
    }

    Ok(())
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

fn audit_command(args: &[String]) -> Result<(), String> {
    let mut root: Option<PathBuf> = None;
    let mut output = PathBuf::from(".");
    let mut include_snippets = true;
    let mut logs: Option<PathBuf> = None;
    let mut review_from: Option<PathBuf> = None;
    // The system clock unless `--now` overrides it. This defaulted to zero,
    // so every report Klew has produced was stamped 1 January 1970 -- a report
    // that cannot say when it was produced is one nobody can file.
    let mut now = unix_now();

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--no-snippets" => include_snippets = false,
            "--logs" => {
                i += 1;
                logs = Some(PathBuf::from(
                    args.get(i).ok_or("--logs needs a directory")?,
                ));
            }
            "--output-dir" => {
                i += 1;
                output = PathBuf::from(args.get(i).ok_or("--output-dir needs a path")?);
            }
            "--review" => {
                i += 1;
                review_from = Some(PathBuf::from(
                    args.get(i).ok_or("--review needs a reviewed audit.html")?,
                ));
            }
            "--now" => {
                i += 1;
                now = args
                    .get(i)
                    .ok_or("--now needs a unix timestamp")?
                    .parse()
                    .map_err(|_| "--now needs a unix timestamp")?;
            }
            other if other.starts_with('-') => return Err(format!("unknown option `{other}`")),
            other => root = Some(PathBuf::from(other)),
        }
        i += 1;
    }

    // The first of the only two fatal errors (ARCHITECTURE.md).
    let root = root.ok_or("no project directory given")?;
    if !root.is_dir() {
        return Err(format!("{} is not a directory", root.display()));
    }

    let mut config =
        klew_cli::config::Config::load_from_project(&root).map_err(|error| error.to_string())?;

    // Wall clock from here: the caller measures, never the analysis. Started
    // after the arguments are parsed and before the first file is opened, so
    // the number is the work rather than the process.
    let started = std::time::Instant::now();

    let (files, other, notes) = klew_cli::discover::discover_all(&root);
    for note in &notes {
        eprintln!("skipped: {note}");
    }
    if files.is_empty() {
        return Err(format!("no .sas files under {}", root.display()));
    }

    // Several rules are only correct once they know which folder is which, so
    // the structure is settled before anything reads it. Detection is printed
    // rather than applied quietly: a guess nobody sees is a guess nobody can
    // correct.
    let sas_paths: Vec<String> = files.iter().map(|f| f.path.clone()).collect();
    let configured = !config.layout.is_empty();
    config.layout = klew_cli::layout::resolve(&config.layout, &sas_paths, &other);
    report_layout(&config.layout, configured);

    // What the two modes mean in practice, said before the run rather than
    // left for the reader to infer from the findings.
    //
    // Reading everything misses nothing and takes in an archive folder, a
    // vendor drop and somebody's scratch directory along with the study — and
    // every file the study does not build then shows up as unexplained.
    // Reading only the declared folders is quiet and leaves things out. Both
    // are honest; neither is guessable, so both say what they did.
    let files = match config.scan {
        klew_cli::config::ScanMode::Everything => {
            if !other.is_empty() {
                eprintln!(
                    "reading everything under the study: {} SAS file(s) and {} other \
                     file(s) seen. Anything here that no program builds is reported as \
                     unexplained — set [layout] mode = \"declared\" to read only the \
                     folders you name.",
                    files.len(),
                    other.len()
                );
            }
            files
        }
        klew_cli::config::ScanMode::Declared => {
            let (inside, outside): (Vec<_>, Vec<_>) = files
                .into_iter()
                .partition(|file| config.layout.area(&file.path).is_some());
            if !outside.is_empty() {
                // Named, not just counted. "17 programs were not read" is a
                // fact about the audit, and the reader has to be able to see
                // whether the one they care about is among them.
                let mut names: Vec<&str> = outside.iter().map(|f| f.path.as_str()).collect();
                names.sort_unstable();
                eprintln!(
                    "reading declared folders only: {} SAS file(s) outside them were not \
                     read, starting with {}",
                    names.len(),
                    names.iter().take(3).copied().collect::<Vec<_>>().join(", ")
                );
            }
            inside
        }
    };

    // Where the decisions come from, in the order a person would expect.
    //
    // A reviewed report first, because that is what the reviewer actually
    // handed back: one file, with the decisions inside it. `--review` names one
    // explicitly; otherwise the report about to be overwritten in the output
    // folder is the one being replaced, and its decisions must survive that.
    //
    // A malformed record stops the run either way. Ignoring it would mean
    // reporting findings the reviewer believes they have already closed, which
    // is exactly how a report loses its readers.
    let previous = review_from.clone().or_else(|| {
        let beside = output.join("audit.html");
        beside.is_file().then_some(beside)
    });

    let reviews = match &previous {
        Some(path) => {
            let record = klew_cli::review::ReviewRecord::from_report(path)
                .map_err(|error| format!("{}: {error}", path.display()))?;
            if !record.is_empty() {
                eprintln!(
                    "{}: {} in review, {} closed, carried forward",
                    path.display(),
                    record.in_review(),
                    record.closed()
                );
            }
            record
        }
        // No previous report. `klew-review.json` beside the study is still read
        // — it is the same record, and a team that keeps it in version control
        // rather than passing reports around should not be broken for it.
        None => {
            let record =
                klew_cli::review::ReviewRecord::load(&root).map_err(|error| error.to_string())?;
            if !record.is_empty() {
                eprintln!(
                    "{}: {} in review, {} closed",
                    klew_cli::review::FILE_NAME,
                    record.in_review(),
                    record.closed()
                );
            }
            record
        }
    };

    let mut audit = klew_cli::audit::run(
        &root,
        &files,
        &config,
        &klew_cli::audit::AuditOptions {
            include_snippets,
            now,
            reviews,
            logs,
            other_paths: other.clone(),
        },
    );

    // Stamped, not measured inside: `audit::run` returns identical bytes for
    // identical code, and it stays that way.
    audit.duration_ms = started.elapsed().as_millis() as u64;
    audit.platform = format!("{} {}", std::env::consts::OS, std::env::consts::ARCH);

    let json = klew_report::render_json(&audit).map_err(|e| format!("cannot write JSON: {e}"))?;
    let html = klew_report::render_html(&audit).map_err(|e| format!("cannot write HTML: {e}"))?;

    std::fs::create_dir_all(&output)
        .map_err(|e| format!("cannot create {}: {e}", output.display()))?;

    // The second fatal error.
    let json_path = output.join("audit.json");
    let html_path = output.join("audit.html");
    std::fs::write(&json_path, &json)
        .map_err(|e| format!("cannot write {}: {e}", json_path.display()))?;
    std::fs::write(&html_path, &html)
        .map_err(|e| format!("cannot write {}: {e}", html_path.display()))?;

    eprintln!("wrote {}", json_path.display());
    eprintln!("wrote {}", html_path.display());
    report_summary(&audit, include_snippets);
    Ok(())
}

fn report_summary(audit: &klew_model::AuditResult, include_snippets: bool) {
    use klew_model::{FindingKind, Severity};

    let metrics = &audit.metrics;
    // Closed findings are out of the count and still in the report. A count
    // that included them could not go down when a reviewer dispositioned
    // something, which is the one thing the review record exists to let them
    // do. In review stays in: somebody looking at a finding has not dealt with
    // it, and a count that said otherwise could be driven to zero without a
    // line of SAS changing.
    let problems: Vec<_> = audit
        .findings
        .iter()
        .filter(|f| f.kind == FindingKind::Problem && !f.is_closed())
        .collect();
    let limits = audit
        .findings
        .iter()
        .filter(|f| f.kind == FindingKind::Limitation)
        .count();

    let plural = |n: u32, word: &str| {
        if n == 1 {
            format!("{n} {word}")
        } else {
            format!("{n} {word}s")
        }
    };
    // Split rather than totalled. A lead knows roughly how many datasets
    // their study has, and that number is the permanent ones — `WORK` scratch
    // outnumbers them four to one here. One total covering both is a figure
    // nobody recognises, and a figure nobody recognises makes every other
    // number on the page suspect (D031).
    let permanent = audit
        .entities
        .iter()
        .filter(|e| {
            e.kind == klew_model::EntityKind::Dataset
                && !e.is_synthetic
                && !e.name.starts_with("WORK.")
                && e.name.contains('.')
        })
        .count() as u32;
    eprintln!(
        "\n{} read, {} in libraries, {} in WORK",
        plural(metrics.program_count, "program"),
        plural(permanent, "dataset"),
        metrics.work_dataset_count
    );
    eprintln!("{} to fix", plural(problems.len() as u32, "thing"));

    // Counted from the findings themselves. A roll-up that counted
    // limitations too would say a study has more to fix than it does, and a
    // limitation is not a thing to fix.
    for severity in [
        Severity::Critical,
        Severity::High,
        Severity::Medium,
        Severity::Low,
        Severity::Info,
    ] {
        let count = problems.iter().filter(|f| f.severity == severity).count();
        if count > 0 {
            eprintln!("  {count:>4} {severity:?}");
        }
    }

    let status_count = |status| {
        audit
            .findings
            .iter()
            .filter(|f| f.status() == status)
            .count()
    };
    let looking = status_count(klew_model::ReviewStatus::InReview);
    let closed = status_count(klew_model::ReviewStatus::Closed);
    if looking > 0 {
        eprintln!("{looking} finding(s) in review — counted above, not yet dealt with");
    }
    if closed > 0 {
        eprintln!("{closed} finding(s) closed by a reviewer — in the report, out of the count");
    }

    if limits > 0 {
        eprintln!(
            "\n{limits} thing(s) Klew could not follow — not defects, listed \
             separately in the report"
        );
    }
    eprintln!(
        "\ncode identity: {} ({})",
        audit.project.code_identity, audit.project.hash_algorithm
    );
    if !audit.diagnostics.is_empty() {
        eprintln!("{} note(s) from reading the files", audit.diagnostics.len());
    }
    if !include_snippets {
        eprintln!("source snippets omitted (--no-snippets); spans are retained");
    }
}

/// Prints the folder structure the run will use.
///
/// Detection guesses, and a guess nobody sees is a guess nobody can correct.
/// Printing it makes the first thing a reader checks Klew's reading of their
/// study — and the message names the config block, so disagreeing with it takes
/// one edit rather than a search through the docs.
/// Seconds since the Unix epoch, UTC.
///
/// Zero if the clock is set before 1970, which is a machine problem rather than
/// a Klew problem — and a report stamped with the epoch is one the reader can
/// see is wrong, which beats refusing to run over a clock nobody set.
fn unix_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|since| since.as_secs() as i64)
        .unwrap_or(0)
}

fn report_layout(layout: &klew_model::Layout, configured: bool) {
    if layout.is_empty() {
        eprintln!(
            "layout: no recognised folders. Rules that depend on knowing setup \
             from production code will treat every program the same. Set \
             [layout] in klew.toml to fix that."
        );
        return;
    }

    let source = if configured {
        "from klew.toml"
    } else {
        "detected"
    };
    let mut parts: Vec<String> = Vec::new();
    for (area, prefix) in layout.entries() {
        parts.push(format!("{}={prefix}", area.label()));
    }
    eprintln!("layout ({source}): {}", parts.join("  "));
}
