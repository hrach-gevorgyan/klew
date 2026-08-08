//! A scratch export is not a deliverable that went missing.
//!
//! ```sas
//! /* adhoc/2024_02_14_relab_request.sas */
//! proc export data = adam.adlb
//!             outfile = "C:\temp\demo001_relab\adlb_corrected.csv"
//!             dbms = csv replace;
//! run;
//! ```
//!
//! Klew reported `ADLB_CORRECTED.CSV` as "a deliverable with no file in the
//! output folder". It was never a deliverable. It is a one-off dump to a temp
//! directory on somebody's laptop, written while the formal rerun was being
//! scheduled, and it is not supposed to be in `output/` — it is not supposed
//! to exist a week later at all.
//!
//! HARD001 already reports that path, correctly, as a location that only works
//! on one machine. RUN006 adding "and it is missing from the output folder" is
//! a second row about the same line that asks for the wrong thing.
//!
//! The test is where the file was written, not what it is called: a path that
//! leaves the study cannot be a deliverable of it.

mod common;

use common::{context_for, load_files, only};
use klew_model::{ArtifactKind, RunArtifact};

fn findings(source: &str) -> Vec<klew_model::Finding> {
    let project = load_files(
        vec![("adhoc/one_off.sas".to_string(), source.as_bytes().to_vec())],
        None,
        0,
    );
    let mut context = context_for(&project, Default::default(), Vec::new());

    // An output folder with something in it, so the rule has a folder to
    // reason about and is not skipping for want of one.
    context.artifacts = vec![RunArtifact {
        path: "output/t_14_1_01_disp.rtf".to_string(),
        kind: ArtifactKind::Output,
        program: None,
        bytes: 4096,
        modified: None,
    }];

    only(&klew_findings::evaluate(&context), "RUN006")
}

#[test]
fn an_export_to_a_temp_folder_is_not_a_missing_deliverable() {
    let found = findings(
        "data work.corrected;\n   set adam.adlb;\nrun;\n\n\
         proc export data = work.corrected\n\
                     outfile = \"C:\\temp\\demo001_relab\\adlb_corrected.csv\"\n\
                     dbms = csv replace;\n\
         run;\n",
    );

    assert!(
        found.is_empty(),
        "a temp-folder dump is not a submission deliverable: {found:?}"
    );
}

#[test]
fn an_export_to_a_server_share_is_not_one_either() {
    let found = findings(
        "data work.x;\n   set adam.adlb;\nrun;\n\n\
         proc export data = work.x\n\
                     outfile = \"\\\\partner-ftp\\incoming\\demo001_lb.csv\"\n\
                     dbms = csv replace;\n\
         run;\n",
    );

    assert!(found.is_empty(), "{found:?}");
}

#[test]
fn a_deliverable_written_into_the_output_folder_is_still_reported() {
    // The line the exclusion must not cross. This one belongs in the
    // submission and is not there.
    let found = findings(
        "data work.res;\n   set adam.adsl;\nrun;\n\n\
         ods rtf file = \"output/t_14_9_99_extra.rtf\" style = journal;\n\
         proc report data = work.res nowd;\n\
            column USUBJID;\n\
         run;\n\
         ods rtf close;\n",
    );

    assert_eq!(found.len(), 1, "{found:?}");
}
