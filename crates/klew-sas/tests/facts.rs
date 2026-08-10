//! The Phase 3 gate, measured rather than asserted loosely:
//!
//!   1. ≥95% correct input/output dataset identification across the corpus.
//!   2. **Zero silent omissions** — if Klew's answer differs from the
//!      hand-written expectation, the file must carry a diagnostic saying so.
//!
//! The second is the one that matters. Accuracy below 100% is a known
//! limitation; a wrong answer with nothing to flag it is a lineage graph that
//! looks authoritative and is not.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::PathBuf,
};

use klew_lexer::lex;
use klew_model::FileId;
use klew_sas::parse_file;
use serde::Deserialize;

#[derive(Debug, Deserialize)]
struct Expectations {
    files: BTreeMap<String, FileExpectation>,
}

#[derive(Debug, Deserialize)]
struct FileExpectation {
    #[serde(default)]
    reads: Vec<String>,
    #[serde(default)]
    writes: Vec<String>,
}

fn fixtures_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/parser")
}

fn load() -> Expectations {
    let path = fixtures_dir().join("expected.toml");
    let text = fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    toml::from_str(&text).unwrap_or_else(|e| panic!("parse {}: {e}", path.display()))
}

struct Outcome {
    name: String,
    expected: BTreeSet<String>,
    actual: BTreeSet<String>,
    diagnostics: usize,
}

impl Outcome {
    fn missing(&self) -> Vec<&String> {
        self.expected.difference(&self.actual).collect()
    }
    fn invented(&self) -> Vec<&String> {
        self.actual.difference(&self.expected).collect()
    }
    fn correct(&self) -> usize {
        self.expected.intersection(&self.actual).count()
    }
}

/// Reads and writes as `R:NAME` / `W:NAME`, so a dataset read where it should
/// have been written counts as both a miss and an invention rather than
/// silently passing.
fn run_corpus() -> Vec<Outcome> {
    let expectations = load();
    let mut outcomes = Vec::new();

    for (name, expected) in &expectations.files {
        let path = fixtures_dir().join(name);
        let bytes = fs::read(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
        let lexed = lex(FileId(0), &bytes);
        let parsed = parse_file(FileId(0), &lexed);

        let mut actual = BTreeSet::new();
        for r in parsed.reads() {
            actual.insert(format!("R:{}", r.name));
        }
        for w in parsed.writes() {
            actual.insert(format!("W:{}", w.name));
        }

        let mut expected_set = BTreeSet::new();
        for r in &expected.reads {
            expected_set.insert(format!("R:{r}"));
        }
        for w in &expected.writes {
            expected_set.insert(format!("W:{w}"));
        }

        outcomes.push(Outcome {
            name: name.clone(),
            expected: expected_set,
            actual,
            diagnostics: parsed.diagnostics.len(),
        });
    }

    outcomes
}

#[test]
fn dataset_identification_is_at_least_95_percent_correct() {
    let outcomes = run_corpus();

    let total_expected: usize = outcomes.iter().map(|o| o.expected.len()).sum();
    let total_correct: usize = outcomes.iter().map(|o| o.correct()).sum();
    let total_invented: usize = outcomes.iter().map(|o| o.invented().len()).sum();

    let recall = total_correct as f64 / total_expected as f64 * 100.0;
    let precision = total_correct as f64 / (total_correct + total_invented).max(1) as f64 * 100.0;

    let mut report = format!(
        "\n{total_correct}/{total_expected} references correct ({recall:.1}% recall), \
         {total_invented} invented ({precision:.1}% precision)\n"
    );
    for outcome in &outcomes {
        let missing = outcome.missing();
        let invented = outcome.invented();
        if missing.is_empty() && invented.is_empty() {
            continue;
        }
        report.push_str(&format!(
            "  {}\n    missing:  {:?}\n    invented: {:?}\n",
            outcome.name, missing, invented
        ));
    }

    // Printed on success too: the gate is a number, and a number nobody looks
    // at drifts. `cargo test -p klew-sas -- --nocapture` shows it.
    println!("{}", report.trim_end());

    assert!(
        recall >= 95.0 && precision >= 95.0,
        "below the Phase 3 gate:{report}"
    );
}

#[test]
fn nothing_is_ever_missed_silently() {
    // The criterion that matters. Klew may fail to interpret a construct; it
    // may not do so without saying anything.
    let outcomes = run_corpus();
    let mut silent = Vec::new();

    for outcome in &outcomes {
        let wrong = !outcome.missing().is_empty() || !outcome.invented().is_empty();
        if wrong && outcome.diagnostics == 0 {
            silent.push(format!(
                "  {}\n    missing:  {:?}\n    invented: {:?}",
                outcome.name,
                outcome.missing(),
                outcome.invented()
            ));
        }
    }

    assert!(
        silent.is_empty(),
        "these files disagree with the expectations and emitted NO diagnostic, \
         which is the failure mode the whole project exists to avoid:\n{}",
        silent.join("\n")
    );
}

#[test]
fn null_step_writes_nothing() {
    let parsed = parse_fixture("null_step.sas");
    let writes: Vec<&str> = parsed.writes().map(|d| d.name.as_str()).collect();
    assert!(
        writes.is_empty(),
        "_NULL_ must never become a dataset, got {writes:?}"
    );
    assert_eq!(
        parsed.reads().map(|d| d.name.as_str()).collect::<Vec<_>>(),
        vec!["ADAM.ADSL"]
    );
}

#[test]
fn dataset_options_are_stripped_from_names() {
    let parsed = parse_fixture("dataset_options.sas");
    for reference in parsed.reads().chain(parsed.writes()) {
        assert!(
            !reference.name.contains('(') && !reference.name.contains('='),
            "option text leaked into the name: {}",
            reference.name
        );
    }
}

#[test]
fn bare_names_normalize_into_work() {
    let parsed = parse_fixture("implicit_last_dataset.sas");
    for reference in parsed.reads().chain(parsed.writes()) {
        assert!(
            reference.name.contains('.'),
            "{} was not normalized to LIB.NAME",
            reference.name
        );
    }
}

#[test]
fn proc_compare_reads_both_of_its_inputs() {
    // base= and compare=. A parser that only knows data= loses the entire QC
    // lineage and reports nothing missing.
    let parsed = parse_fixture("known_procs.sas");
    let reads: BTreeSet<&str> = parsed.reads().map(|d| d.name.as_str()).collect();
    assert!(reads.contains("ADAM.ADSL"), "base= lost: {reads:?}");
    assert!(reads.contains("QC.ADSL"), "compare= lost: {reads:?}");
}

#[test]
fn proc_append_inverts_base_and_data() {
    let parsed = parse_fixture("proc_append_and_view.sas");
    let writes: BTreeSet<&str> = parsed.writes().map(|d| d.name.as_str()).collect();
    let reads: BTreeSet<&str> = parsed.reads().map(|d| d.name.as_str()).collect();

    assert!(
        writes.contains("ADAM.ADAE_ALL"),
        "base= is the write: {writes:?}"
    );
    assert!(reads.contains("ADAM.ADAE"), "data= is the read: {reads:?}");
}

#[test]
fn sql_subqueries_are_not_a_lineage_hole() {
    // The classic PROC SQL omission: tables inside where- and from-subqueries.
    let parsed = parse_fixture("proc_sql_subquery.sas");
    let reads: BTreeSet<&str> = parsed.reads().map(|d| d.name.as_str()).collect();

    for expected in ["ADAM.ADAE", "ADAM.ADSL", "WORK.AE_OF_INTEREST", "SDTM.DM"] {
        assert!(
            reads.contains(expected),
            "{expected} missing from {reads:?}"
        );
    }
}

#[test]
fn sql_update_and_delete_read_as_well_as_write() {
    // Recording only the write produces a false "written but never read".
    let parsed = parse_fixture("proc_sql_insert.sas");
    let reads: BTreeSet<&str> = parsed.reads().map(|d| d.name.as_str()).collect();
    let writes: BTreeSet<&str> = parsed.writes().map(|d| d.name.as_str()).collect();

    assert!(reads.contains("WORK.AE_SUMMARY"), "{reads:?}");
    assert!(writes.contains("WORK.AE_SUMMARY"), "{writes:?}");
}

#[test]
fn passthrough_tables_do_not_become_sas_datasets() {
    let parsed = parse_fixture("sql_passthrough.sas");
    let all: Vec<&str> = parsed
        .reads()
        .chain(parsed.writes())
        .map(|d| d.name.as_str())
        .collect();

    assert!(
        !all.iter().any(|n| n.contains("CLINICAL")),
        "Oracle tables must not become Dataset entities: {all:?}"
    );
    assert!(
        parsed
            .diagnostics
            .iter()
            .any(|d| d.message.contains("pass-through")),
        "and the external source must be reported"
    );
}

#[test]
fn generated_code_is_reported_rather_than_guessed() {
    let parsed = parse_fixture("call_execute.sas");

    let all: Vec<&str> = parsed
        .reads()
        .chain(parsed.writes())
        .map(|d| d.name.as_str())
        .collect();
    assert!(
        !all.iter().any(|n| n.starts_with("SDTM.")),
        "the SDTM names are fragments of a generated string, not references: {all:?}"
    );
    assert!(
        parsed
            .diagnostics
            .iter()
            .filter(|d| d.message.contains("generated at run time"))
            .count()
            >= 3,
        "each generator must be reported"
    );
}

#[test]
fn a_step_naming_no_input_says_so() {
    let parsed = parse_fixture("implicit_last_dataset.sas");
    let count = parsed
        .diagnostics
        .iter()
        .filter(|d| d.message.contains("_LAST_"))
        .count();
    assert!(
        count >= 3,
        "three steps name no input; got {count} diagnostics"
    );
}

#[test]
fn every_fact_carries_a_span_inside_the_file() {
    for name in load().files.keys() {
        let parsed = parse_fixture(name);
        let bytes = fs::read(fixtures_dir().join(name)).expect("read");
        let lines = String::from_utf8_lossy(&bytes).lines().count() as u32;

        for fact in &parsed.facts {
            let span = fact.span();
            assert!(
                span.line_start >= 1 && span.line_end <= lines,
                "{name}: fact at {}-{} outside a {lines}-line file: {fact:?}",
                span.line_start,
                span.line_end
            );
        }
    }
}

fn parse_fixture(name: &str) -> klew_sas::ParsedFile {
    let bytes = fs::read(fixtures_dir().join(name)).unwrap_or_else(|e| panic!("read {name}: {e}"));
    let lexed = lex(FileId(0), &bytes);
    parse_file(FileId(0), &lexed)
}

// --------------------------------------------------------- byte order marks

// The bug this guards, found by running Klew twice over a study and editing a
// file in between: the editor rewrote the file with a UTF-8 byte order mark,
// the mark cleared the lexer's statement-start flag, and the `%macro` on line 1
// stopped being seen as a definition. Klew then reported the macro as
// called-but-never-defined and lost the parameter binding for its entire body,
// degrading the lineage of everything that macro touched.
//
// It reproduced from nothing more than adding a header comment, which is the
// exact remedy DOC001 asks for.

const MACRO_FILE: &str = "\
%macro check_dup(ds=, out=work.dupcheck);
   proc sort data=&ds out=&out;
      by usubjid;
   run;
%mend check_dup;
";

fn defined_macros(source: &str) -> Vec<String> {
    let lexed = lex(FileId(0), source.as_bytes());
    let parsed = parse_file(FileId(0), &lexed);
    parsed
        .facts
        .iter()
        .filter_map(|fact| match fact {
            klew_sas::Fact::DefinesMacro { name, .. } => Some(name.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn a_macro_defined_on_line_one_is_found_with_a_byte_order_mark() {
    let with_mark = format!("\u{feff}{MACRO_FILE}");

    assert_eq!(
        defined_macros(&with_mark),
        defined_macros(MACRO_FILE),
        "a byte order mark must not hide a macro definition"
    );
    assert_eq!(defined_macros(&with_mark), vec!["CHECK_DUP".to_string()]);
}

#[test]
fn a_byte_order_mark_does_not_change_the_facts_of_a_data_step() {
    let program = "data adam.adsl;\n   set sdtm.dm;\nrun;\n";
    let with_mark = format!("\u{feff}{program}");

    let plain = lex(FileId(0), program.as_bytes());
    let marked = lex(FileId(0), with_mark.as_bytes());

    let names = |lexed: &klew_lexer::LexResult| {
        parse_file(FileId(0), lexed)
            .facts
            .iter()
            .filter_map(|fact| match fact {
                klew_sas::Fact::Reads { dataset, .. } | klew_sas::Fact::Writes { dataset, .. } => {
                    Some(dataset.name.clone())
                }
                _ => None,
            })
            .collect::<Vec<_>>()
    };

    assert_eq!(names(&marked), names(&plain));
    assert!(names(&marked).contains(&"ADAM.ADSL".to_string()));
}

// ------------------------------------------------------------- deliverables

// A study exists to produce tables, listings and figures. Modelling only
// datasets meant lineage stopped at the last scratch dataset before the
// output, so the thing the study is *for* never appeared in the graph.

use klew_model::OutputKind;
use klew_sas::ExtractConfig;

fn outputs_of(source: &str) -> Vec<(String, OutputKind, bool)> {
    outputs_with(source, &ExtractConfig::default())
}

fn outputs_with(source: &str, config: &ExtractConfig) -> Vec<(String, OutputKind, bool)> {
    let lexed = lex(FileId(0), source.as_bytes());
    let sources = [klew_sas::SourceFile {
        file: FileId(0),
        path: "p.sas",
        lexed: &lexed,
    }];
    klew_sas::parse_project_with(&sources, config)
        .pop()
        .expect("one file")
        .facts
        .iter()
        .filter_map(|fact| match fact {
            klew_sas::Fact::ProducesOutput {
                name,
                kind,
                resolution,
                ..
            } => Some((
                name.clone(),
                *kind,
                matches!(resolution, klew_model::Resolution::Literal),
            )),
            _ => None,
        })
        .collect()
}

#[test]
fn an_ods_rtf_destination_is_a_deliverable() {
    let found = outputs_of(
        "ods rtf file=\"output/t_ae_summary.rtf\";\nproc print data=x; run;\nods rtf close;\n",
    );
    assert_eq!(
        found,
        vec![("T_AE_SUMMARY.RTF".to_string(), OutputKind::Rtf, true)]
    );
}

#[test]
fn ods_pdf_and_excel_are_recognised_by_their_destination() {
    assert_eq!(
        outputs_of("ods pdf file=\"f_km_plot.pdf\";\n")[0].1,
        OutputKind::Pdf
    );
    assert_eq!(
        outputs_of("ods excel file=\"l_listing.xlsx\";\n")[0].1,
        OutputKind::Excel
    );
}

#[test]
fn proc_export_writes_a_deliverable() {
    let found = outputs_of(
        "proc export data=adam.adsl outfile=\"transfer/adsl.csv\" dbms=csv replace;\nrun;\n",
    );
    assert_eq!(found, vec![("ADSL.CSV".to_string(), OutputKind::Csv, true)]);
}

#[test]
fn closing_a_destination_is_not_a_deliverable() {
    // `ods rtf close;` names the destination but writes nothing. Counting it
    // would double every output in the study.
    assert!(outputs_of("ods rtf close;\n").is_empty());
}

#[test]
fn a_destination_with_no_file_is_not_a_deliverable() {
    // `ods listing;` sends output to the listing, not to a file anyone ships.
    assert!(outputs_of("ods listing;\nods html;\n").is_empty());
}

fn librefs_assigned(source: &str) -> Vec<String> {
    let lexed = lex(FileId(0), source.as_bytes());
    let sources = [klew_sas::SourceFile {
        file: FileId(0),
        path: "p.sas",
        lexed: &lexed,
    }];
    klew_sas::parse_project(&sources)
        .pop()
        .expect("one file")
        .facts
        .iter()
        .filter_map(|fact| match fact {
            klew_sas::Fact::AssignsLibref { libref, .. } => Some(libref.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn a_libname_with_a_path_is_an_assignment() {
    let found = librefs_assigned("libname xpt xport \"out/dm.xpt\";\n");
    assert_eq!(found, vec!["XPT".to_string()]);
}

#[test]
fn libname_clear_is_not_a_second_assignment() {
    // `libname xpt clear;` names the libref but assigns it nowhere - it
    // deassigns whatever `libname xpt xport "...";` pointed at. A macro
    // called once per domain that opens and closes the same transport
    // libref each time (every pgm/transfer/build_xpt_*.sas in this
    // project's own fixtures does exactly that) would otherwise show the
    // libref "assigned" twice per call: once for real, once for closing it.
    let found = librefs_assigned(
        "libname xpt xport \"out/dm.xpt\";\nproc copy in=sdtm out=xpt; run;\nlibname xpt clear;\n",
    );
    assert_eq!(found, vec!["XPT".to_string()], "only the real assignment");
}

#[test]
fn libname_list_is_not_an_assignment_either() {
    // `libname libref list;` prints what a libref already points at. Same
    // shape as clear: it names the libref and assigns it nothing.
    assert!(librefs_assigned("libname sdtm list;\n").is_empty());
}

#[test]
fn a_partly_resolved_output_keeps_the_part_that_did_resolve() {
    // `&file` binds at the call site while `&outpath` is set in a file Klew
    // was not given. The useful answer is the report name, not the raw text.
    let found =
        outputs_of("%let tabname = t_ae_summary;\nods rtf file=\"&outdir/&tabname..rtf\";\n");
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].0, "T_AE_SUMMARY.RTF");
    assert!(!found[0].2, "and is not claimed to be fully resolved");
}

#[test]
fn an_output_whose_whole_name_is_unresolvable_is_diagnosed_not_invented() {
    // Nothing identifying survives here, so the only name Klew could give this
    // is `.RTF` — which every such program would share, inventing a convergence
    // in the lineage graph between deliverables that have nothing to do with
    // each other. That is the confidently-wrong-graph failure the project
    // exists to prevent, so the node is declined.
    //
    // Declined, never silent (C4): a diagnostic says an output is written here
    // and could not be identified.
    let source = "ods rtf file=\"&outdir/&tabname..rtf\";\n";
    assert!(outputs_of(source).is_empty(), "no invented node");

    let lexed = lex(FileId(0), source.as_bytes());
    let parsed = parse_file(FileId(0), &lexed);
    assert!(
        parsed
            .diagnostics
            .iter()
            .any(|d| d.message.contains("output file is written here")),
        "the reader must be told an output exists that Klew could not name: {:?}",
        parsed.diagnostics
    );
}

#[test]
fn an_output_macro_is_not_guessed_at_without_configuration() {
    // Study-specific wrappers cannot be detected by convention, and inventing
    // deliverables from any macro with a `file=` argument would be worse than
    // missing them.
    let source = "%export_rtf(ds=work.ae_table, file=t_ae_summary);\n";
    assert!(outputs_of(source).is_empty());
}

#[test]
fn a_configured_output_macro_produces_a_deliverable() {
    let source = "%export_rtf(ds=work.ae_table, file=t_ae_summary);\n";
    let config = ExtractConfig {
        output_macros: vec![klew_sas::OutputMacro {
            name: "EXPORT_RTF".to_string(),
            file_param: "file".to_string(),
            kind: OutputKind::Rtf,
        }],
    };

    let found = outputs_with(source, &config);
    assert_eq!(
        found,
        vec![("T_AE_SUMMARY".to_string(), OutputKind::Rtf, true)]
    );
}

#[test]
fn a_configured_output_macro_called_positionally_is_not_invented() {
    // Only a named argument can be trusted to be the file. Guessing from
    // position would attach the wrong name to a real deliverable.
    let config = ExtractConfig {
        output_macros: vec![klew_sas::OutputMacro {
            name: "EXPORT_RTF".to_string(),
            file_param: "file".to_string(),
            kind: OutputKind::Rtf,
        }],
    };
    assert!(outputs_with("%export_rtf(work.ae_table, t_ae);\n", &config).is_empty());
}

#[test]
fn the_directory_is_not_part_of_a_deliverables_identity() {
    // Two programs writing the same report to different roots are producing
    // one deliverable, and splitting them would fragment the lineage.
    let a = outputs_of("ods rtf file=\"/prod/out/t_ae.rtf\";\n");
    let b = outputs_of(r#"ods rtf file="C:\dev\out\t_ae.rtf";"#);
    assert_eq!(a[0].0, b[0].0);
    assert_eq!(a[0].0, "T_AE.RTF");
}

#[test]
fn a_deliverable_produced_inside_a_wrapper_macro_takes_the_call_sites_name() {
    // The pattern nearly every study uses: one `%export_rtf`-style macro wraps
    // `ods rtf`, and each caller passes the report name. If the parameter does
    // not bind here, every table in the study collapses into a single
    // meaningless node and the deliverables view is worthless.
    let source = "\
%let outpath = /prod/out;
%macro export_rtf(ds=, file=);
   ods rtf file=\"&outpath./&file..rtf\";
   proc print data=&ds; run;
   ods rtf close;
%mend export_rtf;

%export_rtf(ds=work.ae_table, file=t_ae_summary);
%export_rtf(ds=work.vs_table, file=t_vs_shift);
";

    let mut names: Vec<String> = outputs_of(source).into_iter().map(|o| o.0).collect();
    names.sort();

    assert_eq!(
        names,
        vec!["T_AE_SUMMARY.RTF".to_string(), "T_VS_SHIFT.RTF".to_string()],
        "each call site produces its own deliverable"
    );
}

#[test]
fn a_wrapper_macro_in_an_included_file_still_binds_the_call_sites_name() {
    // The realistic layout: the export macro lives in a macro library that
    // programs %include. If binding only works when the macro is in the same
    // file, it does not work at all for a real study.
    let lib = r#"%macro export_rtf(ds=, file=);
   ods rtf file="&outpath.\&file..rtf";
   proc print data=&ds; run;
   ods rtf close;
%mend export_rtf;
"#;
    let program = "\
%include \"macros/m_export_rtf.sas\";
%let outpath = /prod/out;
%export_rtf(ds=work.ae_table, file=t_ae_summary);
";

    let lib_lexed = lex(FileId(0), lib.as_bytes());
    let prog_lexed = lex(FileId(1), program.as_bytes());
    let sources = [
        klew_sas::SourceFile {
            file: FileId(0),
            path: "macros/m_export_rtf.sas",
            lexed: &lib_lexed,
        },
        klew_sas::SourceFile {
            file: FileId(1),
            path: "programs/11_tlf.sas",
            lexed: &prog_lexed,
        },
    ];

    let parsed = klew_sas::parse_project(&sources);
    let names: Vec<String> = parsed[1]
        .facts
        .iter()
        .filter_map(|fact| match fact {
            klew_sas::Fact::ProducesOutput { name, .. } => Some(name.clone()),
            _ => None,
        })
        .collect();

    assert_eq!(
        names,
        vec!["T_AE_SUMMARY.RTF".to_string()],
        "the calling program's deliverable must carry the name it passed"
    );
}

#[test]
fn an_unquoted_argument_containing_spaces_does_not_break_the_other_bindings() {
    // Real call sites look like this — a title passed as bare text with spaces
    // and no quotes, which is legal SAS. If the argument parser loses its place
    // on that, every later parameter goes unbound and the deliverable ends up
    // named after the macro variable instead of the report.
    let source = r#"%let outpath = /prod/out;
%macro export_rtf(ds=, file=, title2=);
   ods rtf file="&outpath./&file..rtf";
   proc print data=&ds; run;
%mend export_rtf;

%export_rtf(ds=work.ae_table, file=t_ae_summary, title2=Treatment-Emergent Adverse Events by SOC);
"#;

    let names: Vec<String> = outputs_of(source).into_iter().map(|o| o.0).collect();
    assert_eq!(names, vec!["T_AE_SUMMARY.RTF".to_string()]);
}

#[test]
fn a_file_of_uncalled_macros_parses_identically_every_time() {
    // The bug this guards: uncalled macros were walked in `HashMap` order, so
    // their facts came out in a different order on each run and every finding
    // derived from them moved. It hid for as long as the fixtures had only two
    // uncalled macros, where two runs usually agree by chance.
    //
    // Twenty runs, because one repeat proves nothing about a hash order that
    // happens to be stable for a given set of keys within a process.
    let source = "\
%macro helper_a(data=, out=); data &out; set &data; run; %mend helper_a;
%macro helper_b(data=, out=); data &out; set &data; run; %mend helper_b;
%macro helper_c(data=, out=); data &out; set &data; run; %mend helper_c;
%macro helper_d(data=, out=); data &out; set &data; run; %mend helper_d;
%macro helper_e(data=, out=); data &out; set &data; run; %mend helper_e;
%macro helper_f(data=, out=); data &out; set &data; run; %mend helper_f;
%macro helper_g(data=, out=); data &out; set &data; run; %mend helper_g;
%macro helper_h(data=, out=); data &out; set &data; run; %mend helper_h;
";

    let spans = || {
        let lexed = lex(FileId(0), source.as_bytes());
        parse_file(FileId(0), &lexed)
            .facts
            .iter()
            .map(|fact| {
                (
                    format!("{fact:?}").chars().take(24).collect::<String>(),
                    fact.span().line_start,
                )
            })
            .collect::<Vec<_>>()
    };

    let first = spans();
    assert!(first.len() > 8, "the macro bodies must actually be walked");

    for run in 1..20 {
        assert_eq!(
            first,
            spans(),
            "run {run} produced facts in a different order"
        );
    }
}
