//! SAFE010 knows how joins are written now, not only how they were.
//!
//! The rule caught `merge` with no `by` and nothing else. Most joins in a
//! modern study are SQL, and the SQL form of the same mistake — two tables
//! listed in `FROM`, separated by a comma, with nothing relating them — is a
//! cartesian product: every row of one against every row of the other. A
//! thousand subjects and fifty thousand adverse events silently becomes fifty
//! million rows, and the step succeeds.
//!
//! Three near-misses, because a false positive here would be loud. A comma
//! join *with* a `where` is an inner join and is how a great deal of correct
//! SAS is written. `CROSS JOIN` is the same product asked for on purpose. And
//! one table with a comma in its select list is not a join at all.

mod common;

use common::{context_for, load_files};

fn findings(source: &str) -> Vec<klew_model::Finding> {
    let project = load_files(
        vec![(
            "programs/01_join.sas".to_string(),
            source.as_bytes().to_vec(),
        )],
        None,
        0,
    );
    let context = context_for(&project, Default::default(), Vec::new());
    common::only(&klew_findings::evaluate(&context), "SAFE010")
}

#[test]
fn a_comma_join_with_nothing_relating_the_tables_is_a_cartesian_product() {
    let found = findings(
        "proc sql;\n\
         create table work.everything as\n\
         select a.usubjid, b.aeterm\n\
         from sdtm.dm as a, sdtm.ae as b;\n\
         quit;\n",
    );

    assert_eq!(found.len(), 1, "one finding: {found:?}");
    assert!(
        found[0].title.to_lowercase().contains("join"),
        "and it is about the join: {}",
        found[0].title
    );
}

#[test]
fn a_comma_join_with_a_where_is_an_inner_join() {
    // The near-miss that matters most. This is ordinary, correct SAS.
    let found = findings(
        "proc sql;\n\
         create table work.joined as\n\
         select a.usubjid, b.aeterm\n\
         from sdtm.dm as a, sdtm.ae as b\n\
         where a.usubjid = b.usubjid;\n\
         quit;\n",
    );

    assert!(found.is_empty(), "a where relates them: {found:?}");
}

#[test]
fn a_cross_join_is_asked_for_on_purpose() {
    let found = findings(
        "proc sql;\n\
         create table work.grid as\n\
         select * from work.visits cross join work.params;\n\
         quit;\n",
    );

    assert!(found.is_empty(), "cross join is deliberate: {found:?}");
}

#[test]
fn a_join_with_an_on_clause_is_fine() {
    let found = findings(
        "proc sql;\n\
         create table work.joined as\n\
         select a.usubjid, b.aeterm\n\
         from sdtm.dm as a inner join sdtm.ae as b\n\
         on a.usubjid = b.usubjid;\n\
         quit;\n",
    );

    assert!(
        found.is_empty(),
        "an on clause says what to match: {found:?}"
    );
}

#[test]
fn one_table_with_commas_in_the_select_list_is_not_a_join() {
    let found = findings(
        "proc sql;\n\
         create table work.small as\n\
         select usubjid, age, sex, race\n\
         from sdtm.dm;\n\
         quit;\n",
    );

    assert!(found.is_empty(), "the commas are columns: {found:?}");
}

#[test]
fn the_merge_form_still_reports() {
    // The half that already worked has to keep working.
    let found = findings("data work.bad;\n   merge sdtm.dm sdtm.ae;\nrun;\n");
    assert_eq!(found.len(), 1);
}
