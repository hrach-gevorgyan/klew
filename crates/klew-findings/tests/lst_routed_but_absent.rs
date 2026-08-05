//! "You kept no .lst" and "the .lst is not on disk" are different findings.
//!
//! The program that keeps nothing:
//!
//! ```sas
//! proc compare base = adam.adlb compare = qc.adlb;
//! run;
//! ```
//!
//! Nothing routes the output anywhere, so what the comparison found exists
//! only in a return code. Telling this programmer to route it to a file is
//! exactly right.
//!
//! The program that keeps it, where the run did not:
//!
//! ```sas
//! ods listing file = "&root/qc/compare/qc_t_14_3_01.lst";
//! proc compare base = tfl.t_14_3_01 compare = qc.t_14_3_01 listall;
//! run;
//! ods listing close;
//! ```
//!
//! The code is right and the file is missing. Klew told this programmer to
//! "route the .lst to a file and keep it with the other QC evidence" — advice
//! to add code that is already on the screen in front of them. That is how a
//! report loses a reader.
//!
//! Both still report: in each case there is no evidence a comparison passed.
//! What changes is what the finding asks somebody to do.

mod common;

use common::{context_for, load_files, only};
use klew_model::{ArtifactKind, RunArtifact};

const KEEPS_NOTHING: &str = "proc compare base = adam.adlb compare = qc.adlb listall;\n\
                             run;\n";

const ROUTES_IT: &str = "ods listing file = \"&root/qc/compare/qc_adlb.lst\";\n\
                         \n\
                         proc compare base = adam.adlb compare = qc.adlb listall;\n\
                         run;\n\
                         \n\
                         ods listing close;\n";

fn run(source: &str, lst_on_disk: bool) -> Vec<klew_model::Finding> {
    let project = load_files(
        vec![("qc/qc_adlb.sas".to_string(), source.as_bytes().to_vec())],
        None,
        0,
    );
    let mut context = context_for(&project, Default::default(), Vec::new());

    // A .lst from some other program, so the rule has listings to reason about
    // either way and is not skipping for want of any.
    context.artifacts = vec![RunArtifact {
        path: "qc/compare/qc_adae.lst".to_string(),
        kind: ArtifactKind::Listing,
        program: None,
        bytes: 480,
        modified: None,
    }];
    if lst_on_disk {
        context.artifacts.push(RunArtifact {
            path: "qc/compare/qc_adlb.lst".to_string(),
            kind: ArtifactKind::Listing,
            program: Some("qc/qc_adlb.sas".to_string()),
            bytes: 512,
            modified: None,
        });
    }

    only(&klew_findings::evaluate(&context), "RUN002")
}

#[test]
fn a_program_that_routes_nothing_is_told_to_route_it() {
    let found = run(KEEPS_NOTHING, false);
    assert_eq!(found.len(), 1, "{found:?}");

    let remedy = found[0].remedy.clone().unwrap_or_default().to_lowercase();
    assert!(
        remedy.contains("route") || remedy.contains("ods"),
        "tell them to keep it: {remedy}"
    );
}

#[test]
fn a_program_that_routes_it_is_not_told_to_add_what_it_has() {
    // Same finding — there is still no evidence — but the remedy must be
    // about the run, not about the code.
    let found = run(ROUTES_IT, false);
    assert_eq!(found.len(), 1, "{found:?}");

    let remedy = found[0].remedy.clone().unwrap_or_default().to_lowercase();
    assert!(
        !remedy.contains("route the .lst to a file"),
        "the program already does that: {remedy}"
    );
    assert!(
        remedy.contains("ran") || remedy.contains("run") || remedy.contains("kept"),
        "point at the run instead: {remedy}"
    );
}

#[test]
fn a_comparison_whose_lst_is_on_disk_is_not_reported() {
    assert!(run(ROUTES_IT, true).is_empty());
    assert!(run(KEEPS_NOTHING, true).is_empty());
}
