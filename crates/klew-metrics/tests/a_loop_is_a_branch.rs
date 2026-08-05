//! An iterative DO is a decision point; a DO block is not.
//!
//! ```sas
//! do i = 1 to dim(vars);      /* a loop: the body may run 0..n times */
//!    ...
//! end;
//!
//! if trtemfl = "Y" then do;   /* not a loop: the IF is the decision */
//!    ...
//! end;
//! ```
//!
//! The complexity counter matched `if when while until and or` and missed the
//! iterative form entirely, so an array pass over thirty parameters scored the
//! same as a straight-line assignment. Array loops are where a lot of real
//! derivation lives — every BDS transpose-by-hand is one — and RISK002 could
//! not see them.
//!
//! `do while` and `do until` were already counted through their own keywords,
//! so only the `do var =` form was missing.

use klew_lexer::lex;
use klew_metrics::cyclomatic_complexity;
use klew_model::FileId;

fn complexity(source: &str) -> u32 {
    let lexed = lex(FileId(0), source.as_bytes());
    cyclomatic_complexity(&lexed.tokens, &lexed.source)
}

#[test]
fn an_iterative_do_is_a_branch() {
    // One path through, plus the loop.
    let source = "data work.x;\n\
                     array vals{*} aval1-aval30;\n\
                     do i = 1 to dim(vals);\n\
                        vals{i} = vals{i} * 2;\n\
                     end;\n\
                  run;\n";
    assert_eq!(complexity(source), 2);
}

#[test]
fn a_do_block_under_an_if_is_not_a_second_branch() {
    // The IF is the decision. The DO just groups the statements it guards,
    // and counting both would double every conditional in every program.
    let source = "data work.x;\n\
                     set adam.adae;\n\
                     if trtemfl = \"Y\" then do;\n\
                        flag = 1;\n\
                        count + 1;\n\
                     end;\n\
                  run;\n";
    assert_eq!(complexity(source), 2, "the IF, and nothing else");
}

#[test]
fn do_while_and_do_until_are_counted_once_each() {
    // Through their own keyword, not through `do`.
    let while_src = "data work.x;\n   do while (more);\n      set a;\n   end;\nrun;\n";
    let until_src = "data work.x;\n   do until (done);\n      set a;\n   end;\nrun;\n";
    assert_eq!(complexity(while_src), 2);
    assert_eq!(complexity(until_src), 2);
}

#[test]
fn straight_line_code_is_one() {
    let source = "data adam.adsl;\n\
                     set sdtm.dm;\n\
                     trt01p = arm;\n\
                     age = input(agecrf, 3.);\n\
                  run;\n";
    assert_eq!(complexity(source), 1);
}

#[test]
fn plain_sql_does_not_branch() {
    // `select` here is a clause, not a SAS SELECT statement, and there is no
    // condition in it at all.
    let source = "proc sql;\n\
                     create table work.a as\n\
                     select usubjid, age from sdtm.dm;\n\
                  quit;\n";
    assert_eq!(complexity(source), 1);
}
