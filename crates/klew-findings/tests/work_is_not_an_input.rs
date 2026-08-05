//! WORK cannot be a starting input.
//!
//! TRACE004 answers "what does this study take as given" by listing datasets
//! read here and written nowhere here. That is right for `SDTM.DM` and
//! `RAW.DEMOG`. It is impossible for `WORK.NEVER_BUILT`: WORK is emptied at
//! the end of every session, so nothing in it can have come from outside.
//!
//! ```text
//! TRACE004 [Info] 4 starting inputs to this study
//!    - SDTM.DM            <- real
//!    - RAW.DEMOG          <- real
//!    - WORK.NEVER_BUILT   <- impossible
//!    - SASHELP.CLASS      <- real, SAS ships it
//! ```
//!
//! `data work.summary; set work.never_built;` is a program reading nothing — a
//! deleted step, a typo, or a dependency on something run by hand earlier —
//! and filing it under "nothing to fix if that is expected" is the worst place
//! for it. The viewer card showing these was removed for the same reason; the
//! rule kept emitting them into the JSON and the checklist.
//!
//! SASHELP stays. It genuinely is created outside the study, and naming it is
//! the honest answer to the question the rule asks.

mod common;

use common::{context_for, load_files, only};

const SOURCE: &str = "data adam.adsl;\n\
                         set sdtm.dm;\n\
                         merge raw.demog;\n\
                         by usubjid;\n\
                      run;\n\
                      \n\
                      data work.summary;\n\
                         set work.never_built;\n\
                         keep usubjid;\n\
                      run;\n\
                      \n\
                      proc print data=sashelp.class;\n\
                      run;\n";

fn inputs() -> Vec<String> {
    let project = load_files(
        vec![(
            "programs/10_derive.sas".to_string(),
            SOURCE.as_bytes().to_vec(),
        )],
        None,
        0,
    );
    let context = context_for(&project, Default::default(), Vec::new());
    only(&klew_findings::evaluate(&context), "TRACE004")
        .iter()
        .flat_map(|f| {
            if f.instances.is_empty() {
                vec![f.title.clone()]
            } else {
                f.instances.iter().map(|i| i.label.clone()).collect()
            }
        })
        .collect()
}

#[test]
fn a_work_dataset_nothing_builds_is_not_a_starting_input() {
    let found = inputs();
    assert!(
        !found.iter().any(|i| i.to_uppercase().contains("WORK.")),
        "WORK is emptied every session and cannot come from outside: {found:?}"
    );
}

#[test]
fn the_real_inputs_are_still_listed() {
    // The line the exclusion must not cross: the rule's whole job is answering
    // what the study takes as given.
    let found = inputs();
    for name in ["SDTM.DM", "RAW.DEMOG"] {
        assert!(
            found.iter().any(|i| i.contains(name)),
            "{name} is created outside this study: {found:?}"
        );
    }
}

#[test]
fn a_sas_supplied_library_is_still_a_starting_input() {
    let found = inputs();
    assert!(
        found.iter().any(|i| i.contains("SASHELP")),
        "SAS ships it, which is still somewhere else: {found:?}"
    );
}

#[test]
fn a_work_dataset_this_study_does_build_was_never_a_finding_either() {
    // Guards the obvious: the exclusion is about the library, and a WORK
    // dataset with a writer was already filtered out by the `written` set. If
    // this ever fires, the two filters have started disagreeing.
    let project = load_files(
        vec![(
            "programs/10_derive.sas".to_string(),
            b"data work.built;\n   set sdtm.dm;\nrun;\n\
              data work.next;\n   set work.built;\nrun;\n"
                .to_vec(),
        )],
        None,
        0,
    );
    let context = context_for(&project, Default::default(), Vec::new());
    let found = only(&klew_findings::evaluate(&context), "TRACE004");

    assert!(
        !found
            .iter()
            .any(|f| f.title.to_uppercase().contains("WORK.BUILT")),
        "{found:?}"
    );
}
