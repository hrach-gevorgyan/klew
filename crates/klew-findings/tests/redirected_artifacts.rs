//! A program claims the log and listing it actually wrote.
//!
//! Artifacts are matched to programs by file stem, which is right for a batch
//! submit: `30_qc.sas` leaves `30_qc.log` and `30_qc.lst` beside it. But a
//! program that redirects its own output names the file itself:
//!
//! ```sas
//! proc printto log="qc_adsl_run1.log" print="qc_adsl_run1.lst" new;
//! ```
//!
//! Both files exist. Neither stem matches. RUN001 said the program had no log
//! and RUN002 said the comparison kept no listing, both at High, on every QC
//! program in a shop that names its output this way — the shops that are more
//! organised, not less. Two wrong rows per program on the two rules an auditor
//! reads first is the failure that discredits the rest of the report.
//!
//! Klew already read the redirect: GPP021 reports it. The redirect target now
//! feeds the artifact lookup, so the same statement answers both questions.

mod common;

use common::{context_for, load_files, only};
use klew_model::{ArtifactKind, RunArtifact};

const REDIRECTED: &str = "proc printto log=\"qc_adsl_run1.log\" print=\"qc_adsl_run1.lst\" new;\n\
                          run;\n\
                          \n\
                          proc compare base=adam.adsl compare=qc.adsl listall;\n\
                          run;\n\
                          \n\
                          proc printto;\n\
                          run;\n";

/// `PROC COMPARE` with no redirect at all — the batch-submit shape.
const PLAIN: &str = "proc compare base=adam.adsl compare=qc.adsl listall;\n\
                     run;\n";

fn artifact(path: &str, kind: ArtifactKind) -> RunArtifact {
    RunArtifact {
        path: path.to_string(),
        kind,
        // Deliberately unmatched: no program has this stem, which is exactly
        // the situation the redirect has to resolve.
        program: None,
        bytes: 120,
        modified: None,
    }
}

fn run(source: &str, artifacts: Vec<RunArtifact>) -> Vec<klew_model::Finding> {
    let project = load_files(
        vec![("programs/30_qc.sas".to_string(), source.as_bytes().to_vec())],
        None,
        0,
    );
    let mut context = context_for(&project, Default::default(), Vec::new());
    context.artifacts = artifacts;
    klew_findings::evaluate(&context)
}

#[test]
fn a_redirected_log_is_the_programs_log() {
    let found = run(
        REDIRECTED,
        vec![
            artifact("logs/qc_adsl_run1.log", ArtifactKind::Log),
            artifact("logs/qc_adsl_run1.lst", ArtifactKind::Listing),
        ],
    );

    assert!(
        only(&found, "RUN001").is_empty(),
        "the log is named in the program itself: {:?}",
        only(&found, "RUN001")
    );
}

#[test]
fn a_redirected_listing_is_the_programs_listing() {
    let found = run(
        REDIRECTED,
        vec![
            artifact("logs/qc_adsl_run1.log", ArtifactKind::Log),
            artifact("logs/qc_adsl_run1.lst", ArtifactKind::Listing),
        ],
    );

    assert!(
        only(&found, "RUN002").is_empty(),
        "the listing is named in the program itself: {:?}",
        only(&found, "RUN002")
    );
}

#[test]
fn the_redirect_only_claims_the_file_it_names() {
    // The near-miss that keeps the fix from becoming "any artifact counts".
    // This program redirects to `qc_adsl_run1`, and the only listing on disk
    // belongs to a different run. Nothing here shows what this comparison
    // found, and the rule must still say so.
    let found = run(
        REDIRECTED,
        vec![
            artifact("logs/qc_adsl_run1.log", ArtifactKind::Log),
            artifact("logs/some_other_program.lst", ArtifactKind::Listing),
        ],
    );

    assert_eq!(
        only(&found, "RUN002").len(),
        1,
        "a listing from another run is not this comparison's evidence"
    );
}

#[test]
fn a_program_that_redirects_nothing_is_still_matched_by_stem() {
    // The ordinary case has to keep working: batch submit leaves `30_qc.log`
    // beside `30_qc.sas` and nothing in the source says so.
    let mut log = artifact("logs/30_qc.log", ArtifactKind::Log);
    log.program = Some("programs/30_qc.sas".to_string());
    let mut lst = artifact("logs/30_qc.lst", ArtifactKind::Listing);
    lst.program = Some("programs/30_qc.sas".to_string());

    let found = run(PLAIN, vec![log, lst]);

    assert!(only(&found, "RUN001").is_empty(), "{found:?}");
    assert!(only(&found, "RUN002").is_empty(), "{found:?}");
}

#[test]
fn a_redirected_log_is_not_an_orphan() {
    // The other half of the same bug. A log named by `printto` matches no
    // program's stem, so RUN003 called it "a log for a program that does not
    // exist" — about a log whose program is three lines above the statement
    // that named it.
    let found = run(
        REDIRECTED,
        vec![artifact("logs/qc_adsl_run1.log", ArtifactKind::Log)],
    );

    assert!(
        only(&found, "RUN003").is_empty(),
        "a program in this study asked for that name: {:?}",
        only(&found, "RUN003")
    );
}

#[test]
fn a_log_nothing_in_the_study_asked_for_is_still_an_orphan() {
    let found = run(
        REDIRECTED,
        vec![artifact("logs/somebody_elses.log", ArtifactKind::Log)],
    );

    assert_eq!(only(&found, "RUN003").len(), 1, "{found:?}");
}

#[test]
fn a_program_with_no_output_anywhere_still_reports() {
    // And the rules must not be quietly defused by the change.
    let found = run(
        PLAIN,
        vec![
            artifact("logs/10_adsl.log", ArtifactKind::Log),
            artifact("logs/10_adsl.lst", ArtifactKind::Listing),
        ],
    );

    assert_eq!(only(&found, "RUN001").len(), 1, "{found:?}");
    assert_eq!(only(&found, "RUN002").len(), 1, "{found:?}");
}
