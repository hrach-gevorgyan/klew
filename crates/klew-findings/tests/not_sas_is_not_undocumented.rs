//! A file that is not SAS cannot be missing a header comment.
//!
//! `broken_study/programs/not_really_sas.sas` is a compiled SAS catalog that
//! somebody saved with the wrong extension:
//!
//! ```text
//!  SAS   ..  CATALOG         binary payload
//! ```
//!
//! DOC001 reported it as "does not say what it is for". True, and meaningless:
//! there is nothing in it to document, and no header anybody could add would
//! help. The finding asks a person to edit a binary file.
//!
//! RUN005 used to catch this and said the right thing — "a .sas file that
//! holds no SAS code" — and was removed as folder housekeeping rather than
//! audit evidence. Removing it left the documentation rules to fire on the
//! same files with worse wording, which is a poorer outcome than either
//! keeping it or having neither.
//!
//! So the documentation family now asks first whether there is any SAS here.
//! A file with no step, no macro and no statement is not an undocumented
//! program; it is not a program.

mod common;

use common::{context_for, load_files, only};

fn doc_findings(source: &[u8]) -> Vec<klew_model::Finding> {
    let project = load_files(
        vec![("programs/10_thing.sas".to_string(), source.to_vec())],
        None,
        0,
    );
    let context = context_for(&project, Default::default(), Vec::new());
    let all = klew_findings::evaluate(&context);
    let mut out = only(&all, "DOC001");
    out.extend(only(&all, "DOC003"));
    out
}

#[test]
fn a_compiled_catalog_saved_as_sas_is_not_undocumented() {
    let found = doc_findings(b" SAS   \x00\x01  CATALOG         binary payload      \n");
    assert!(
        found.is_empty(),
        "there is nothing here to document: {found:?}"
    );
}

#[test]
fn a_file_of_nothing_but_a_transfer_note_is_not_undocumented() {
    // The other shape this takes: a text file that landed in the programs
    // folder. No steps, nothing to explain.
    let found = doc_findings(b"Transferred from the CRO 2024-02-14.\nContact: data management.\n");
    assert!(found.is_empty(), "{found:?}");
}

#[test]
fn a_real_program_with_no_header_is_still_reported() {
    // The line the guard must not cross. This is what DOC001 exists for.
    let found = doc_findings(
        b"data adam.adsl;\n   set sdtm.dm;\n   trt01p = arm;\nrun;\n\n\
          proc sort data = adam.adsl;\n   by usubjid;\nrun;\n",
    );
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].rule.as_str(), "DOC001");
}

#[test]
fn a_file_of_only_comments_is_not_reported_either() {
    // It is all documentation and no code. Whatever else that is, it is not
    // an undocumented program.
    let found = doc_findings(
        b"/* Superseded by 12_adam_adae.sas at the 2024-02 cut.\n   \
          Kept for the audit trail; do not run. */\n",
    );
    assert!(found.is_empty(), "{found:?}");
}
