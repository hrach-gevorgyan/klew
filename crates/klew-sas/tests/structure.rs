//! Block boundaries and nesting. Every assertion names concrete blocks and the
//! lines they span, because "it parsed" is not a test.

use klew_lexer::lex;
use klew_model::{DiagnosticKind, FileId};
use klew_sas::{parse_structure, Block, BlockKind, StructuralParse, Terminator};

fn parse(source: &str) -> StructuralParse {
    let lexed = lex(FileId(0), source.as_bytes());
    parse_structure(FileId(0), &lexed)
}

/// `(depth, label, first line, last line, terminator)` for every block, in
/// source order, parents before children.
fn outline(parse: &StructuralParse) -> Vec<(usize, String, u32, u32, Terminator)> {
    fn walk(block: &Block, depth: usize, out: &mut Vec<(usize, String, u32, u32, Terminator)>) {
        out.push((
            depth,
            block.label(),
            block.span.line_start,
            block.span.line_end,
            block.terminator,
        ));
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

fn diagnostic_kinds(parse: &StructuralParse) -> Vec<DiagnosticKind> {
    parse.diagnostics.iter().map(|d| d.kind).collect()
}

// ------------------------------------------------------------------- steps

#[test]
fn a_data_step_spans_from_data_to_run() {
    let parse = parse("data adsl;\n   set sdtm.dm;\nrun;\n");

    assert_eq!(
        outline(&parse),
        vec![(0, "data step".to_string(), 1, 3, Terminator::Run)]
    );
    assert!(parse.diagnostics.is_empty());
}

#[test]
fn proc_name_is_recorded_uppercased() {
    let parse = parse("proc SoRt data=a out=b;\n   by x;\nrun;\n");

    assert_eq!(
        outline(&parse),
        vec![(0, "proc SORT".to_string(), 1, 3, Terminator::Run)]
    );
}

#[test]
fn proc_sql_is_closed_by_quit() {
    let parse = parse("proc sql;\n   create table a as select * from b;\nquit;\n");

    assert_eq!(
        outline(&parse),
        vec![(0, "proc SQL".to_string(), 1, 3, Terminator::Quit)]
    );
}

#[test]
fn an_unknown_proc_is_still_a_block_with_its_name() {
    // CONSTRAINTS.md C8: record the name, extract nothing, do not error.
    let parse = parse("proc lifetest data=adam.adtte;\n   time aval * cnsr(1);\nrun;\n");

    assert_eq!(
        outline(&parse),
        vec![(0, "proc LIFETEST".to_string(), 1, 3, Terminator::Run)]
    );
    assert!(
        parse.diagnostics.is_empty(),
        "an unknown proc is not an error in pass 1"
    );
}

#[test]
fn the_word_data_inside_a_step_is_not_a_new_step() {
    // `data=` is an option here, not a statement.
    let parse = parse("proc print data=adsl;\n   var usubjid;\nrun;\n");

    assert_eq!(
        outline(&parse),
        vec![(0, "proc PRINT".to_string(), 1, 3, Terminator::Run)]
    );
}

// ---------------------------------------------------------- implicit close

#[test]
fn a_step_is_closed_by_the_next_step_with_a_diagnostic() {
    let parse = parse(concat!(
        "data one;\n",   // 1
        "   set a;\n",   // 2
        "\n",            // 3
        "data two;\n",   // 4
        "   set one;\n", // 5
        "run;\n",        // 6
    ));

    assert_eq!(
        outline(&parse),
        vec![
            (
                0,
                "data step".to_string(),
                1,
                2,
                Terminator::ImplicitNextStep
            ),
            (0, "data step".to_string(), 4, 6, Terminator::Run),
        ]
    );
    assert_eq!(
        diagnostic_kinds(&parse),
        vec![DiagnosticKind::MissingStepTerminator],
        "normal SAS, but the user should still be told"
    );
}

#[test]
fn a_chain_of_implicit_terminations_keeps_every_step() {
    let parse = parse(concat!(
        "data a;\n set x;\n",                // 1-2
        "data b;\n set a;\n",                // 3-4
        "proc sort data=b out=c;\n by k;\n", // 5-6
        "data d;\n set c;\nrun;\n",          // 7-9
    ));

    let kinds: Vec<String> = outline(&parse).iter().map(|b| b.1.clone()).collect();
    assert_eq!(
        kinds,
        vec!["data step", "data step", "proc SORT", "data step"],
        "no step may be lost to implicit termination"
    );
    assert_eq!(diagnostic_kinds(&parse).len(), 3);
}

#[test]
fn an_unclosed_step_at_end_of_file_is_still_a_block() {
    let parse = parse("data a;\n   set b;\n");

    // Ends on line 2, the last line with code on it — not line 3, which holds
    // only the trailing newline.
    assert_eq!(
        outline(&parse),
        vec![(0, "data step".to_string(), 1, 2, Terminator::EndOfFile)]
    );
    assert_eq!(
        diagnostic_kinds(&parse),
        vec![DiagnosticKind::MissingStepTerminator]
    );
}

#[test]
fn run_with_no_open_step_is_reported_not_ignored() {
    let parse = parse("run;\nquit;\n");

    assert!(parse.blocks.is_empty());
    assert_eq!(
        diagnostic_kinds(&parse),
        vec![
            DiagnosticKind::UnknownConstruct,
            DiagnosticKind::UnknownConstruct
        ]
    );
}

// ----------------------------------------------------------------- macros

#[test]
fn steps_inside_a_macro_are_its_children() {
    let parse = parse(concat!(
        "%macro build(inds=, outds=);\n", // 1
        "   data &outds;\n",              // 2
        "      set &inds;\n",             // 3
        "   run;\n",                      // 4
        "   proc sort data=&outds;\n",    // 5
        "      by usubjid;\n",            // 6
        "   run;\n",                      // 7
        "%mend build;\n",                 // 8
    ));

    assert_eq!(
        outline(&parse),
        vec![
            (0, "macro BUILD".to_string(), 1, 8, Terminator::Mend),
            (1, "data step".to_string(), 2, 4, Terminator::Run),
            (1, "proc SORT".to_string(), 5, 7, Terminator::Run),
        ]
    );
    assert!(parse.diagnostics.is_empty());
}

#[test]
fn macro_parameters_are_captured_with_their_defaults() {
    let parse = parse("%macro m(one, two=, three=usubjid xx);\n%mend;\n");

    let Some(BlockKind::MacroDef { name, params }) = parse.blocks.first().map(|b| b.kind.clone())
    else {
        panic!("expected a macro definition, got {:?}", parse.blocks);
    };

    assert_eq!(name, "M");
    assert_eq!(params.len(), 3);
    assert_eq!(params[0].name, "ONE");
    assert_eq!(params[0].default, None, "positional parameters have no `=`");
    assert_eq!(params[1].name, "TWO");
    assert_eq!(params[1].default.as_deref(), Some(""));
    assert_eq!(params[2].name, "THREE");
    assert_eq!(params[2].default.as_deref(), Some("usubjid xx"));
}

#[test]
fn a_macro_defined_inside_a_macro_nests() {
    let parse = parse(concat!(
        "%macro outer(study=);\n", // 1
        "   %macro inner(s=);\n",  // 2
        "      data work.i;\n",    // 3
        "         set a;\n",       // 4
        "      run;\n",            // 5
        "   %mend inner;\n",       // 6
        "   data work.o;\n",       // 7
        "      set b;\n",          // 8
        "   run;\n",               // 9
        "%mend outer;\n",          // 10
    ));

    assert_eq!(
        outline(&parse),
        vec![
            (0, "macro OUTER".to_string(), 1, 10, Terminator::Mend),
            (1, "macro INNER".to_string(), 2, 6, Terminator::Mend),
            (2, "data step".to_string(), 3, 5, Terminator::Run),
            (1, "data step".to_string(), 7, 9, Terminator::Run),
        ],
        "inner must be a child of outer, not its sibling"
    );
}

#[test]
fn a_step_left_open_at_mend_is_closed_and_reported() {
    let parse = parse(concat!(
        "%macro m;\n",    // 1
        "   data a;\n",   // 2
        "      set b;\n", // 3
        "%mend m;\n",     // 4
    ));

    assert_eq!(
        outline(&parse),
        vec![
            (0, "macro M".to_string(), 1, 4, Terminator::Mend),
            (
                1,
                "data step".to_string(),
                2,
                3,
                Terminator::ImplicitMacroEnd
            ),
        ]
    );
    assert_eq!(
        diagnostic_kinds(&parse),
        vec![DiagnosticKind::MissingStepTerminator]
    );
}

#[test]
fn a_macro_without_mend_swallows_what_follows_and_says_so() {
    // broken_study/missing_mend.sas in miniature: the second definition opens
    // inside the first, which is exactly what SAS does.
    let parse = parse(concat!(
        "%macro first(a=);\n",    // 1
        "   data x;\n",           // 2
        "      set y;\n",         // 3
        "   run;\n",              // 4
        "%macro second(b=);\n",   // 5
        "   proc sort data=x;\n", // 6
        "      by k;\n",          // 7
        "   run;\n",              // 8
        "%mend second;\n",        // 9
    ));

    assert_eq!(
        outline(&parse),
        vec![
            (0, "macro FIRST".to_string(), 1, 9, Terminator::EndOfFile),
            (1, "data step".to_string(), 2, 4, Terminator::Run),
            (1, "macro SECOND".to_string(), 5, 9, Terminator::Mend),
            (2, "proc SORT".to_string(), 6, 8, Terminator::Run),
        ]
    );
    assert_eq!(
        diagnostic_kinds(&parse),
        vec![DiagnosticKind::MissingStepTerminator],
        "%macro FIRST is never closed"
    );
}

#[test]
fn mend_with_no_open_macro_is_reported() {
    let parse = parse("%mend;\n");
    assert!(parse.blocks.is_empty());
    assert_eq!(
        diagnostic_kinds(&parse),
        vec![DiagnosticKind::UnknownConstruct]
    );
}

// ---------------------------------------------------- single-statement kinds

#[test]
fn single_statement_blocks_are_recognised_with_their_names() {
    let parse = parse(concat!(
        "%let studyid = ABC-001;\n",             // 1
        "libname raw \"/data/study/raw\";\n",    // 2
        "filename incl \"macros/setup.sas\";\n", // 3
        "%include \"macros/setup.sas\";\n",      // 4
    ));

    assert_eq!(
        outline(&parse),
        vec![
            (0, "%let STUDYID".to_string(), 1, 1, Terminator::Semicolon),
            (0, "libname RAW".to_string(), 2, 2, Terminator::Semicolon),
            (0, "filename INCL".to_string(), 3, 3, Terminator::Semicolon),
            (0, "%include".to_string(), 4, 4, Terminator::Semicolon),
        ]
    );
    assert!(parse.diagnostics.is_empty());
}

#[test]
fn a_let_inside_a_macro_belongs_to_that_macro() {
    let parse = parse("%macro m;\n   %let x = 1;\n%mend;\n");

    assert_eq!(
        outline(&parse),
        vec![
            (0, "macro M".to_string(), 1, 3, Terminator::Mend),
            (1, "%let X".to_string(), 2, 2, Terminator::Semicolon),
        ]
    );
}

// ------------------------------------------------------------- robustness

#[test]
fn a_semicolon_inside_a_string_does_not_end_a_statement() {
    let parse = parse("data a;\n   x = \"run; data b;\";\nrun;\n");

    assert_eq!(
        outline(&parse),
        vec![(0, "data step".to_string(), 1, 3, Terminator::Run)],
        "the run; inside the string must not close the step"
    );
}

#[test]
fn datalines_content_cannot_open_a_step() {
    let parse = parse(concat!(
        "data raw;\n",             // 1
        "   input x $;\n",         // 2
        "   datalines;\n",         // 3
        "data not_a_step; run;\n", // 4
        ";\n",                     // 5
        "run;\n",                  // 6
    ));

    assert_eq!(
        outline(&parse),
        vec![(0, "data step".to_string(), 1, 6, Terminator::Run)]
    );
}

#[test]
fn an_empty_file_produces_nothing_and_no_diagnostics() {
    let parse = parse("");
    assert!(parse.blocks.is_empty());
    assert!(parse.diagnostics.is_empty());
}

#[test]
fn a_file_of_comments_produces_nothing() {
    let parse = parse("/* just a header */\n* and a note ;\n");
    assert!(parse.blocks.is_empty());
    assert!(parse.diagnostics.is_empty());
}

#[test]
fn deeply_nested_macros_stop_at_the_depth_limit_without_recursing() {
    let source = "%macro m;\n".repeat(klew_sas::MAX_NESTING_DEPTH + 50);
    let parse = parse(&source);

    assert!(parse
        .diagnostics
        .iter()
        .any(|d| d.kind == DiagnosticKind::RecursionLimitReached));
}

#[test]
fn binary_content_produces_diagnostics_but_no_panic() {
    let lexed = lex(FileId(0), b"\x00\x01\x02SAS\xff\xfe\x00data a;\x00run;\x00");
    let parse = parse_structure(FileId(0), &lexed);
    // The point is only that we got here at all.
    let _ = parse.blocks.len();
}

// ------------------------------------------------- macro calls end statements

#[test]
fn a_macro_call_without_a_semicolon_does_not_swallow_the_next_definition() {
    // A macro invocation needs no terminating semicolon in SAS, and real code
    // routinely omits it. Every macro defined after such a call was being
    // lost — the definition, its dataset references and its call edges.
    let parse = parse(
        "%macro a(x);\n   %put &x;\n%mend a;\n\n%a(1)\n\n%macro b(y);\n   %put &y;\n%mend b;\n",
    );

    assert_eq!(
        outline(&parse),
        vec![
            (0, "macro A".to_string(), 1, 3, Terminator::Mend),
            (0, "macro B".to_string(), 7, 9, Terminator::Mend),
        ]
    );
    assert!(
        parse.diagnostics.is_empty(),
        "no orphaned %mend: {:?}",
        diagnostic_kinds(&parse)
    );
}

#[test]
fn a_macro_call_with_no_arguments_also_ends_the_statement() {
    let parse = parse("%setup\n\ndata adsl;\n   set sdtm.dm;\nrun;\n");

    assert_eq!(
        outline(&parse),
        vec![(0, "data step".to_string(), 3, 5, Terminator::Run)]
    );
}

#[test]
fn a_macro_call_with_nested_parentheses_consumes_its_whole_argument_list() {
    let parse = parse("%flag(inds=%upcase(a), outds=b)\n\ndata x;\nrun;\n");

    assert_eq!(
        outline(&parse),
        vec![(0, "data step".to_string(), 3, 4, Terminator::Run)]
    );
}

#[test]
fn a_closing_paren_inside_a_string_does_not_end_the_argument_list() {
    let parse = parse("%label(text=\"a) b\", out=c)\n\ndata x;\nrun;\n");

    assert_eq!(
        outline(&parse),
        vec![(0, "data step".to_string(), 3, 4, Terminator::Run)]
    );
}

#[test]
fn a_macro_statement_is_not_an_invocation() {
    // The near-miss that matters. `%put` is a macro *statement* and runs to
    // its semicolon. Treating it as a call would end the statement right
    // after `%put`, and the next word would be read as the start of one —
    // opening a data step that does not exist.
    let parse = parse("%put Data is fine;\n\ndata x;\nrun;\n");

    assert_eq!(
        outline(&parse),
        vec![(0, "data step".to_string(), 3, 4, Terminator::Run)],
        "only the real data step"
    );
}

#[test]
fn a_macro_call_inside_a_statement_does_not_end_it() {
    // `%suffix(1)` here is mid-statement, not at a statement boundary, so it
    // must not terminate anything. Only calls in statement position do.
    let parse = parse("data out%suffix(1);\n   set a;\nrun;\n");

    assert_eq!(
        outline(&parse),
        vec![(0, "data step".to_string(), 1, 3, Terminator::Run)]
    );
}

#[test]
fn a_macro_defined_mid_statement_nests_and_does_not_close_the_step() {
    // Found by running Klew against real (PHUSE) code: a `%macro`/`%mend`
    // pair generating a `merge` list from inside the statement itself,
    // `data a; merge %macro sets; ... %mend sets; %sets; ; by lab; run;`.
    //
    // The macro layer runs before Base SAS is even parsed (CLAUDE.md's "two
    // interleaved languages"), so `%macro` here does not sit at a statement
    // boundary and must not be read as one ending the merge statement — SAS
    // itself does not end it. Before this fix `%macro` was only recognised
    // at statement start, so this definition was invisible entirely: no
    // MacroDef block, a spurious "%mend with no open macro" diagnostic, and
    // every dataset reference in its body silently missing from the graph.
    let parse = parse(concat!(
        "data a;\n",         // 1
        "   merge\n",        // 2
        "   %macro sets;\n", // 3
        "   %mend sets;\n",  // 4
        "   %sets;\n",       // 5
        "   ;\n",            // 6
        "   by lab;\n",      // 7
        "run;\n",            // 8
    ));

    assert_eq!(
        outline(&parse),
        vec![
            (0, "data step".to_string(), 1, 8, Terminator::Run),
            (1, "macro SETS".to_string(), 3, 4, Terminator::Mend),
        ],
        "the macro definition is a child of the step, and the step is still \
         the one `run;` closes"
    );
    assert!(
        parse.diagnostics.is_empty(),
        "no missing-terminator or stray-%mend diagnostics: {:?}",
        parse.diagnostics
    );
}
