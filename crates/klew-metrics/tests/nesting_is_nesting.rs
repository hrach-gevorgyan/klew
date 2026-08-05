//! Nesting depth must measure nesting, not how much SQL a program contains.
//!
//! `SELECT` is two different words in SAS:
//!
//! ```sas
//! /* The SAS statement — opens a block, closed by END. */
//! select (upcase(paramcd));
//!    when ("ALT") grade = 1;
//!    otherwise    grade = 0;
//! end;
//!
//! /* The SQL clause — opens nothing, and there is no END anywhere. */
//! proc sql;
//!    create table work.a as
//!    select usubjid, age from sdtm.dm;
//! quit;
//! ```
//!
//! The depth counter treated both as a block open. Every `PROC SQL` step in a
//! program added a level that never came back down, so three ordinary SQL
//! steps measured three levels deep with no nested logic at all, and a
//! program with real nesting *plus* SQL reported the sum of the two.
//!
//! Which means MAINT002 has been reporting SQL step count as nesting depth,
//! and a modern study is mostly SQL. The programs it named were the ones that
//! queried the most, not the ones hardest to follow.
//!
//! `END=` has the same shape from the other side:
//!
//! ```sas
//! data work.last;
//!    set adam.adsl end = eof;   /* names the last-record flag */
//!    if eof then put "done";
//! run;
//! ```
//!
//! That `end` closes nothing. Inside a DO block it closed one anyway.

use klew_lexer::lex;
use klew_metrics::max_nesting_depth;
use klew_model::FileId;

fn depth(source: &str) -> u32 {
    let lexed = lex(FileId(0), source.as_bytes());
    max_nesting_depth(&lexed.tokens, &lexed.source)
}

const THREE_SQL_STEPS: &str = "proc sql;\n\
                                  create table work.a as\n\
                                  select usubjid, age from sdtm.dm;\n\
                               quit;\n\
                               \n\
                               proc sql;\n\
                                  create table work.b as\n\
                                  select distinct usubjid from sdtm.ae;\n\
                               quit;\n\
                               \n\
                               proc sql;\n\
                                  create table work.c as\n\
                                  select * from sdtm.vs;\n\
                               quit;\n";

const THREE_REAL_LEVELS: &str = "data work.x;\n\
                                    set adam.adlb;\n\
                                    if a then do;\n\
                                       if b then do;\n\
                                          if c then do;\n\
                                             x = 1;\n\
                                          end;\n\
                                       end;\n\
                                    end;\n\
                                 run;\n";

#[test]
fn plain_sql_is_not_nested() {
    assert_eq!(
        depth(THREE_SQL_STEPS),
        0,
        "no block is opened anywhere here"
    );
}

#[test]
fn sql_does_not_add_to_real_nesting() {
    // Three levels, whatever else the program does.
    assert_eq!(depth(&format!("{THREE_SQL_STEPS}\n{THREE_REAL_LEVELS}")), 3);
    assert_eq!(depth(&format!("{THREE_REAL_LEVELS}\n{THREE_SQL_STEPS}")), 3);
}

#[test]
fn the_sas_select_statement_still_opens_a_block() {
    // The line the fix must not cross. This is a real level and CTCAE grading
    // is written this way in every study.
    let source = "data work.graded;\n\
                     set adam.adlb;\n\
                     select (upcase(paramcd));\n\
                        when (\"ALT\") do;\n\
                           if aval > 3 * anrhi then grade = 3;\n\
                        end;\n\
                        otherwise grade = 0;\n\
                     end;\n\
                  run;\n";
    assert_eq!(depth(source), 2, "the select, and the do inside its when");
}

#[test]
fn a_select_with_no_expression_still_opens_a_block() {
    // `select;` with the condition on each `when` is the other legal form.
    let source = "data work.x;\n\
                     select;\n\
                        when (a = 1) x = 1;\n\
                        otherwise    x = 0;\n\
                     end;\n\
                  run;\n";
    assert_eq!(depth(source), 1);
}

#[test]
fn end_naming_a_last_record_flag_closes_nothing() {
    let source = "data work.x;\n\
                     if first.usubjid then do;\n\
                        set adam.adsl end = eof;\n\
                        if eof then put \"done\";\n\
                     end;\n\
                  run;\n";
    assert_eq!(depth(source), 1, "the DO is still open across the SET");
}

#[test]
fn real_nesting_is_still_counted() {
    assert_eq!(depth(THREE_REAL_LEVELS), 3);
}
