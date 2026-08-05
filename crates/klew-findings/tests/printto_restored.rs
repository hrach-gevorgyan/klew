//! A redirect that is put back is not a run with no log.
//!
//! The defect GPP021 exists for:
//!
//! ```sas
//! proc printto log = "&root/logs/detail.log" new;
//! run;
//!
//! /* ... the rest of the program, and everything the session runs after it */
//! ```
//!
//! Nothing restores the log, so every step from here to the end of the session
//! writes into a file nobody opens. That is a run whose record is missing.
//!
//! The ordinary, correct version:
//!
//! ```sas
//! proc printto log = "&root/logs/detail.log" new;
//! run;
//!
//! proc freq data = work.shift;      /* the step with 40 MB of cell notes */
//!    tables a * b / out = work.f;
//! run;
//!
//! proc printto;                     /* log back where it belongs */
//! run;
//! ```
//!
//! That is a programmer keeping one noisy step out of the reviewer's way, and
//! it is what a good study does. Reporting both identically at Critical means
//! the card cannot be trusted, and the one that matters is the one nobody
//! looks at twice.

mod common;

use common::{context_for, load_files, only};

fn findings(source: &str) -> Vec<klew_model::Finding> {
    let project = load_files(
        vec![(
            "programs/tlf/t_14_3_09_labshift.sas".to_string(),
            source.as_bytes().to_vec(),
        )],
        None,
        0,
    );
    let context = context_for(&project, Default::default(), Vec::new());
    only(&klew_findings::evaluate(&context), "GPP021")
}

const NOISY_STEP: &str = "proc freq data = work.shift noprint;\n\
                             tables TRT01PN * SHIFTCAT / out = work.f;\n\
                          run;\n";

#[test]
fn a_redirect_that_is_never_restored_is_the_finding() {
    let found = findings(&format!(
        "proc printto log = \"&root/logs/detail.log\" new;\n\
         run;\n\n{NOISY_STEP}"
    ));

    assert_eq!(found.len(), 1, "{found:?}");
}

#[test]
fn a_redirect_put_back_afterwards_is_ordinary_practice() {
    let found = findings(&format!(
        "proc printto log = \"&root/logs/detail.log\" new;\n\
         run;\n\n{NOISY_STEP}\n\
         proc printto;\n\
         run;\n"
    ));

    assert!(
        found.is_empty(),
        "the log is back where it belongs: {found:?}"
    );
}

#[test]
fn restoring_only_the_listing_does_not_restore_the_log() {
    // `proc printto print=;` puts the listing back and leaves the log
    // redirected. A bare `proc printto;` restores both; this restores one.
    let found = findings(&format!(
        "proc printto log = \"&root/logs/detail.log\" new;\n\
         run;\n\n{NOISY_STEP}\n\
         proc printto print = print;\n\
         run;\n"
    ));

    assert_eq!(found.len(), 1, "the log is still away: {found:?}");
}

#[test]
fn restoring_before_redirecting_does_not_count() {
    // Order matters. A `proc printto;` at the top of the program, then a
    // redirect that runs to the end of the file, is the defect — the restore
    // happened before there was anything to restore.
    let found = findings(&format!(
        "proc printto;\n\
         run;\n\n\
         proc printto log = \"&root/logs/detail.log\" new;\n\
         run;\n\n{NOISY_STEP}"
    ));

    assert_eq!(found.len(), 1, "{found:?}");
}
