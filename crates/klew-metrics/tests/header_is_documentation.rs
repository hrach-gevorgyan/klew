//! A header block is the documentation, and it has to be counted.
//!
//! This is how every documented SAS program in the world is written:
//!
//! ```sas
//! /*--------------------------------------------------------------------
//!   Study    : DEMO001
//!   Program  : 54_adlb.sas
//!   Purpose  : Build ADLB in BDS structure.
//!   Inputs   : SDTM.LB, ADAM.ADSL
//!   Author   : Statistical Programming
//!   --------------------------------------------------------------------
//!   One row per subject, parameter and analysis visit. Baseline is the
//!   last non-missing result on or before first dose.
//!   --------------------------------------------------------------------*/
//!
//! data adam.adlb;
//!    set sdtm.lb;
//! run;
//! ```
//!
//! The comment ratio counted none of it. `line_counts` began the span at the
//! first *non-trivia* token, and comments are trivia — so the span started at
//! `data` and every line of the header fell outside it. A twenty-three line
//! header on a hundred-line macro produced a ratio of four per cent, from the
//! two inline comments further down.
//!
//! Which means DOC003 and RISK002 have been reporting well-documented
//! programs as undocumented for as long as they have existed, and the studies
//! that would score worst are the ones that put the most into their headers.

use klew_lexer::lex;
use klew_metrics::line_counts;
use klew_model::FileId;

fn ratio(source: &str) -> f32 {
    let lexed = lex(FileId(0), source.as_bytes());
    line_counts(&lexed.tokens).comment_ratio()
}

fn loc(source: &str) -> u32 {
    let lexed = lex(FileId(0), source.as_bytes());
    line_counts(&lexed.tokens).loc
}

const HEADER: &str = "/*----------------------------------------------------------\n\
                        Study    : DEMO001\n\
                        Program  : 54_adlb.sas\n\
                        Purpose  : Build ADLB in BDS structure.\n\
                        Author   : Statistical Programming\n\
                        ----------------------------------------------------------\n\
                        One row per subject, parameter and analysis visit.\n\
                        ----------------------------------------------------------*/\n";

const BODY: &str = "data adam.adlb;\n\
                       set sdtm.lb;\n\
                       aval = lbstresn;\n\
                    run;\n";

#[test]
fn a_header_block_counts_as_documentation() {
    // Eight header lines, four of code. Anyone reading this file would call
    // it well documented.
    let measured = ratio(&format!("{HEADER}{BODY}"));
    assert!(
        measured > 0.5,
        "eight lines of header over twelve total, and the ratio is {measured}"
    );
}

#[test]
fn the_file_is_as_long_as_it_looks() {
    // The span starts at the header, so the length is the length of the file
    // rather than the length of the part after the documentation.
    //
    // Eight header lines and four of code, and the trailing newline puts the
    // last token's end on line 13 — the span is measured from token positions,
    // not from a line count, and the file genuinely has a thirteenth position.
    // Without the fix this was 5: the four code lines and the same trailing
    // newline, with the whole header outside the measurement.
    assert_eq!(loc(&format!("{HEADER}{BODY}")), 13);
}

#[test]
fn a_file_with_no_header_still_scores_zero() {
    // The line the fix must not cross. This is what DOC003 exists to find.
    assert_eq!(ratio(BODY), 0.0);
}

#[test]
fn a_blank_line_between_header_and_code_does_not_lose_the_header() {
    // Every real program has one.
    let measured = ratio(&format!("{HEADER}\n{BODY}"));
    assert!(measured > 0.5, "{measured}");
}

#[test]
fn inline_comments_still_count_too() {
    let measured = ratio(
        "data adam.adlb;\n\
            set sdtm.lb;\n\
            /* ALT and AST are graded against the upper limit only. */\n\
            aval = lbstresn;\n\
         run;\n",
    );
    assert!(measured > 0.15 && measured < 0.25, "{measured}");
}
