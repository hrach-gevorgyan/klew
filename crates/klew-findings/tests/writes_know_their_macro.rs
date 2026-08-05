//! A write knows whether it came from the program's own code or from a macro.
//!
//! Facts from an included macro body belong to the including program — running
//! `90_run_all.sas` really does write `arch.snapshot`, so the lineage is right
//! and stays as it is. What was missing is *how*. The extractor built a
//! `StepContext { step_kind: MacroBody }` when it expanded a macro, then threw
//! it away the moment the walk reached the DATA step inside, which built its
//! own context from scratch. Every write looked like the program's own.
//!
//! That cost more than tidiness:
//!
//! * A driver is recognised by including several programs and writing no data
//!   of its own. A driver that calls one macro appeared to write data, so it
//!   was not a driver — which silently disabled DEAD004 and the run-order card
//!   for every study whose `run_all` calls macros rather than only including
//!   programs.
//! * `writes_data` on a macro entity was always false, which is why RISK001
//!   fired on nothing until it was rewritten to read the macro's body.
//!
//! `via_macro` now rides on the step context, so a consumer can ask which of
//! the two it is instead of guessing from a span in another file.

mod common;

use common::{context_for, load_files};

const DRIVER: &str = "/* Driver: includes programs, and calls one macro. */\n\
                      %include \"macros/m_lib.sas\";\n\
                      %include \"programs/10_adsl.sas\";\n\
                      %include \"programs/20_adae.sas\";\n\
                      %archive_outputs();\n";

const LIBRARY: &str = "%macro archive_outputs();\n\
                          data arch.snapshot;\n\
                             set adam.adsl;\n\
                          run;\n\
                       %mend archive_outputs;\n";

fn project() -> common::Project {
    load_files(
        vec![
            ("macros/m_lib.sas".to_string(), LIBRARY.as_bytes().to_vec()),
            (
                "programs/10_adsl.sas".to_string(),
                b"data adam.adsl;\n   set sdtm.dm;\nrun;\n".to_vec(),
            ),
            (
                "programs/20_adae.sas".to_string(),
                b"data adam.adae;\n   set sdtm.ae;\nrun;\n".to_vec(),
            ),
            (
                "programs/90_run_all.sas".to_string(),
                DRIVER.as_bytes().to_vec(),
            ),
        ],
        None,
        0,
    )
}

/// Every `Writes` edge as (writer name, dataset name, the macro it came
/// through).
fn writes(context: &klew_findings::AnalysisContext) -> Vec<(String, String, Option<String>)> {
    context
        .graph
        .edges()
        .iter()
        .filter(|e| e.kind == klew_model::EdgeKind::Writes)
        .map(|e| {
            (
                context.display_name(e.from),
                context.display_name(e.to),
                e.context.as_ref().and_then(|c| c.via_macro.clone()),
            )
        })
        .collect()
}

#[test]
fn a_write_from_a_macro_body_names_the_macro() {
    let project = project();
    let context = context_for(&project, Default::default(), Vec::new());

    let snapshot = writes(&context)
        .into_iter()
        .find(|(_, dataset, _)| dataset.contains("SNAPSHOT"))
        .expect("the driver writes arch.snapshot through the macro");

    assert!(
        snapshot.0.to_uppercase().contains("90_RUN_ALL"),
        "the write still belongs to the program that causes it: {snapshot:?}"
    );
    assert_eq!(
        snapshot.2.as_deref().map(str::to_uppercase),
        Some("ARCHIVE_OUTPUTS".to_string()),
        "and now says which macro it came through: {snapshot:?}"
    );
}

#[test]
fn a_write_in_the_programs_own_code_names_no_macro() {
    let project = project();
    let context = context_for(&project, Default::default(), Vec::new());

    let adsl = writes(&context)
        .into_iter()
        .find(|(_, dataset, _)| dataset.contains("ADSL"))
        .expect("10_adsl.sas writes adam.adsl");

    assert_eq!(adsl.2, None, "no macro involved: {adsl:?}");
}

#[test]
fn a_driver_that_calls_a_macro_is_still_a_driver() {
    // The bug this cost. `90_run_all.sas` includes three files and writes
    // nothing in its own code, which is exactly what a driver is — but the
    // write from inside %archive_outputs made it look like a program that
    // derives data, so Klew found no driver at all and DEAD004 skipped.
    let project = project();
    let context = context_for(&project, Default::default(), Vec::new());

    let check = klew_findings::evaluate_with_checks(&context)
        .1
        .into_iter()
        .find(|c| c.rule.as_str() == "DEAD004")
        .expect("DEAD004 is registered");

    assert!(
        check.ran,
        "a driver that calls a macro is a driver: {:?}",
        check.skipped_because
    );
}
