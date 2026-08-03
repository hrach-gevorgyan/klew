//! `%include`-aware scope: a program is analysed with the macros it actually
//! has in scope, because SAS compiles included text as if it were typed in
//! place.

use klew_lexer::{lex, LexResult};
use klew_model::{DiagnosticKind, FileId, Resolution};
use klew_sas::{parse_project, Fact, ParsedFile, SourceFile};

fn parse(files: &[(&str, &str)]) -> Vec<ParsedFile> {
    let lexed: Vec<LexResult> = files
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

    parse_project(&sources)
}

fn writes(parsed: &ParsedFile) -> Vec<&str> {
    let mut out: Vec<&str> = parsed.writes().map(|d| d.name.as_str()).collect();
    out.sort();
    out
}

fn reads(parsed: &ParsedFile) -> Vec<&str> {
    let mut out: Vec<&str> = parsed.reads().map(|d| d.name.as_str()).collect();
    out.sort();
    out
}

const LIBRARY: &str = "\
%macro derive(inds=, outds=);
   data &outds;
      set &inds;
   run;
%mend derive;
";

#[test]
fn a_macro_from_an_included_file_binds_at_the_call_site() {
    // The whole point. Without this, ADAM.ADSL is never written and the
    // lineage chain breaks where a reviewer would look.
    let parsed = parse(&[
        ("macros/lib.sas", LIBRARY),
        (
            "programs/01.sas",
            "%include \"macros/lib.sas\";\n%derive(inds=sdtm.dm, outds=adam.adsl);\n",
        ),
    ]);

    assert_eq!(writes(&parsed[1]), vec!["ADAM.ADSL"]);
    assert_eq!(reads(&parsed[1]), vec!["SDTM.DM"]);
}

#[test]
fn each_call_site_binds_its_own_arguments() {
    let parsed = parse(&[
        ("macros/lib.sas", LIBRARY),
        (
            "programs/01.sas",
            "%include \"macros/lib.sas\";\n%derive(inds=sdtm.dm, outds=adam.adsl);\n\
             %derive(inds=sdtm.ae, outds=adam.adae);\n",
        ),
    ]);

    assert_eq!(writes(&parsed[1]), vec!["ADAM.ADAE", "ADAM.ADSL"]);
    assert_eq!(reads(&parsed[1]), vec!["SDTM.AE", "SDTM.DM"]);
}

#[test]
fn facts_belong_to_the_calling_program_but_spans_stay_in_the_macro_file() {
    // The program causes the write; the code lives elsewhere. Both halves
    // matter: attribute it to the caller for lineage, keep the span where the
    // text is so "open the file, go to the line" works.
    let parsed = parse(&[
        ("macros/lib.sas", LIBRARY),
        (
            "programs/01.sas",
            "%include \"macros/lib.sas\";\n%derive(inds=sdtm.dm, outds=adam.adsl);\n",
        ),
    ]);

    let write = parsed[1]
        .facts
        .iter()
        .find(|f| matches!(f, Fact::Writes { .. }))
        .expect("the call produces a write");

    assert_eq!(
        write.span().file,
        FileId(0),
        "the span points at macros/lib.sas, where the data statement is"
    );
    assert_eq!(parsed[1].file, FileId(1), "the fact belongs to the caller");
}

#[test]
fn a_macro_library_alone_reports_unbound_names_not_silence() {
    // Nothing calls %derive, so it is walked once with parameters unbound.
    // Reporting nothing at all would hide a whole file's worth of lineage.
    let parsed = parse(&[("macros/lib.sas", LIBRARY)]);

    let references: Vec<&Resolution> = parsed[0]
        .facts
        .iter()
        .filter_map(|f| f.dataset())
        .map(|d| &d.resolution)
        .collect();

    assert_eq!(references.len(), 2, "one write and one read, both unbound");
    assert!(references
        .iter()
        .all(|r| matches!(r, Resolution::Unresolvable { .. })));
}

#[test]
fn a_called_macro_is_not_also_walked_unbound() {
    // Otherwise the library file contributes phantom &OUTDS nodes alongside
    // the real ones the caller produced.
    let parsed = parse(&[
        ("macros/lib.sas", LIBRARY),
        (
            "programs/01.sas",
            "%include \"macros/lib.sas\";\n%derive(inds=sdtm.dm, outds=adam.adsl);\n",
        ),
    ]);

    assert!(
        parsed[0].facts.iter().filter_map(|f| f.dataset()).count() == 0,
        "the library file contributes its definition, not a second copy of the facts"
    );
}

#[test]
fn scope_does_not_leak_to_a_program_that_does_not_include_the_library() {
    let parsed = parse(&[
        ("macros/lib.sas", LIBRARY),
        (
            "programs/01.sas",
            "%include \"macros/lib.sas\";\n%derive(inds=sdtm.dm, outds=adam.adsl);\n",
        ),
        // No %include: SAS would fail to resolve %derive here too.
        (
            "programs/02.sas",
            "%derive(inds=sdtm.ae, outds=adam.adae);\n",
        ),
    ]);

    assert!(
        writes(&parsed[2]).is_empty(),
        "without the include the macro is not in scope: {:?}",
        writes(&parsed[2])
    );
    assert!(
        parsed[2]
            .facts
            .iter()
            .any(|f| matches!(f, Fact::CallsMacro { .. })),
        "but the call is still recorded, so TRACE003 can report it"
    );
}

#[test]
fn includes_are_followed_transitively() {
    let parsed = parse(&[
        ("macros/lib.sas", LIBRARY),
        (
            "config/setup.sas",
            "%include \"macros/lib.sas\";\n%let x = 1;\n",
        ),
        (
            "programs/01.sas",
            "%include \"config/setup.sas\";\n%derive(inds=sdtm.dm, outds=adam.adsl);\n",
        ),
    ]);

    assert_eq!(
        writes(&parsed[2]),
        vec!["ADAM.ADSL"],
        "the macro is two includes away"
    );
}

#[test]
fn a_circular_include_terminates() {
    // mstd_setup and mstd_util include each other, which is in messy_study
    // because it happens. Reporting the cycle is the graph's job; refusing to
    // analyse the files is not an option.
    let parsed = parse(&[
        (
            "a.sas",
            "%include \"b.sas\";\n%macro from_a;\n data one;\n  set two;\n run;\n%mend;\n%from_b;\n",
        ),
        (
            "b.sas",
            "%include \"a.sas\";\n%macro from_b;\n data three;\n  set four;\n run;\n%mend;\n%from_a;\n",
        ),
    ]);

    assert_eq!(writes(&parsed[0]), vec!["WORK.THREE"], "a calls %from_b");
    assert_eq!(writes(&parsed[1]), vec!["WORK.ONE"], "b calls %from_a");
}

#[test]
fn a_missing_include_is_reported_and_does_not_stop_the_program() {
    let parsed = parse(&[(
        "programs/01.sas",
        "%include \"macros/does_not_exist.sas\";\ndata sdtm.dm;\n set raw.demog;\nrun;\n",
    )]);

    assert_eq!(
        writes(&parsed[0]),
        vec!["SDTM.DM"],
        "the rest of the program is still analysed"
    );
    assert!(parsed[0]
        .facts
        .iter()
        .any(|f| matches!(f, Fact::Includes { .. })));
}

#[test]
fn recursion_through_an_included_macro_stops() {
    let parsed = parse(&[
        (
            "macros/lib.sas",
            "%macro ping(n=);\n data work.p&n;\n  set a;\n run;\n %pong(n=&n);\n%mend;\n\
             %macro pong(n=);\n %ping(n=&n);\n%mend;\n",
        ),
        (
            "programs/01.sas",
            "%include \"macros/lib.sas\";\n%ping(n=1);\n",
        ),
    ]);

    assert!(
        parsed[1]
            .diagnostics
            .iter()
            .any(|d| d.kind == DiagnosticKind::RecursionLimitReached),
        "mutual recursion must be reported, not followed"
    );
}
