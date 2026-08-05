//! A macro library is not a program that failed to run.
//!
//! DEAD004 reports programs no driver reaches. A file whose every step sits
//! inside a `%macro` is never reached that way and never should be — it is
//! `%include`d, and defining things for other programs is the whole of its
//! job. "Nothing runs macros/m_legacy.sas" is true and means nothing.
//!
//! It was also a second row about a file DEAD001 already covered, and covered
//! better: "macros/m_legacy.sas (5 of 5) is entirely unused — check, then
//! retire the file." That is the finding. DEAD004's row described the file's
//! category wrongly and added nothing.
//!
//! Klew already knew how to tell. `is_macro_library` was written so RUN001
//! would not demand a log from a file with no runnable steps; DEAD004 now asks
//! the same question of the same helper.

mod common;

use common::{context_for, load_files, only};

/// Includes only, and writes nothing of its own — the two things Klew requires
/// before it will treat a file as the driver.
///
/// A `%build_adsl()` call here would disqualify it: writes are attributed to
/// the program that includes the macro, not to the macro, so a driver that
/// calls one appears to write data itself.
const DRIVER: &str = "/* The production driver. */\n\
                      %include \"programs/10_adam_adsl.sas\";\n\
                      %include \"programs/20_adam_adae.sas\";\n";

/// Every step inside a `%macro`, and no driver includes it.
const ORPHAN_LIBRARY: &str = "%macro legacy_flags(inds=);\n\
                                 data work.flagged;\n\
                                    set &inds;\n\
                                    oldflag = 1;\n\
                                 run;\n\
                              %mend legacy_flags;\n";

/// Steps at the top level, and no driver includes it — a real finding.
const ORPHAN_PROGRAM: &str = "/* An ad-hoc listing somebody ran by hand. */\n\
                              data work.adhoc;\n\
                                 set adam.adsl;\n\
                                 where age > 65;\n\
                              run;\n\
                              \n\
                              proc print data=work.adhoc;\n\
                              run;\n";

fn findings(extra: Vec<(&str, &str)>) -> Vec<klew_model::Finding> {
    let mut files = vec![
        (
            "programs/90_run_all.sas".to_string(),
            DRIVER.as_bytes().to_vec(),
        ),
        (
            "programs/10_adam_adsl.sas".to_string(),
            b"data adam.adsl;\n   set sdtm.dm;\nrun;\n".to_vec(),
        ),
        (
            "programs/20_adam_adae.sas".to_string(),
            b"data adam.adae;\n   set sdtm.ae;\nrun;\n".to_vec(),
        ),
    ];
    for (path, source) in extra {
        files.push((path.to_string(), source.as_bytes().to_vec()));
    }
    let project = load_files(files, None, 0);
    let context = context_for(&project, Default::default(), Vec::new());
    only(&klew_findings::evaluate(&context), "DEAD004")
}

#[test]
fn a_macro_library_no_driver_includes_is_not_reported_as_unrun() {
    let found = findings(vec![("macros/m_legacy.sas", ORPHAN_LIBRARY)]);

    assert!(
        !found
            .iter()
            .flat_map(|f| f.instances.iter())
            .any(|i| i.label.contains("m_legacy"))
            && !found.iter().any(|f| f.title.contains("m_legacy")),
        "a library is included, never run: {found:?}"
    );
}

#[test]
fn a_program_with_real_steps_that_nothing_runs_is_still_reported() {
    // The line the exclusion must not cross.
    let found = findings(vec![("programs/16_adhoc.sas", ORPHAN_PROGRAM)]);

    assert!(
        found
            .iter()
            .flat_map(|f| f.instances.iter())
            .any(|i| i.label.contains("16_adhoc"))
            || found.iter().any(|f| f.title.contains("16_adhoc")),
        "this one really is a program nothing runs: {found:?}"
    );
}

#[test]
fn the_exclusion_does_not_silence_the_rule_altogether() {
    let found = findings(vec![
        ("macros/m_legacy.sas", ORPHAN_LIBRARY),
        ("programs/16_adhoc.sas", ORPHAN_PROGRAM),
    ]);

    let rows: Vec<&String> = found
        .iter()
        .flat_map(|f| f.instances.iter())
        .map(|i| &i.label)
        .collect();

    assert!(
        !found.is_empty(),
        "the ad-hoc program is still a finding: {found:?}"
    );
    assert!(
        !rows.iter().any(|r| r.contains("m_legacy")),
        "and the library is not: {rows:?}"
    );
}
