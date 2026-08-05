//! RISK001 can see a macro that derives data.
//!
//! D040 narrowed the rule so a well-reused utility macro would stop being
//! reported as a risk: fan-in on `%std_titles` counts how widely a good idea
//! was reused, and only fan-in on something that *derives* counts how many
//! results one mistake reaches. The intent was right. The test was
//! `writes_data(macro_id)` — does the macro entity own a `Writes` edge — and
//! writes are attributed to the program file, never to the macro:
//!
//! ```text
//! abc001_study    macros=47 | with Writes edge=0 | highest macro fan-in=ASSERT_EXISTS=40
//! messy_study     macros= 7 | with Writes edge=0
//! broken_study    macros= 8 | with Writes edge=0
//! ```
//!
//! Zero in every study. The macro half of the rule fired on nothing, anywhere,
//! and the only other thing it can report is a dataset with fan-in over ten,
//! with ADSL — the one that always qualifies — explicitly excluded.
//!
//! The question is answered from the macro's own body instead: does it contain
//! a step that creates a named dataset? `data _null_`, `%put`, a `title`
//! statement and an `ods` call all say no, which is what keeps the utility
//! macros out.

mod common;

use common::{context_for, load_files, only};

/// `count` programs, each including and calling `macro_name`.
fn callers(count: usize, macro_source: &str, macro_name: &str) -> Vec<(String, Vec<u8>)> {
    let mut files = vec![(
        "macros/m_shared.sas".to_string(),
        macro_source.as_bytes().to_vec(),
    )];
    for i in 1..=count {
        let n = format!("{i:02}");
        files.push((
            format!("programs/{n}_adam_p{n}.sas"),
            format!(
                "%include \"macros/m_shared.sas\";\n\
                 \n\
                 data work.p{n}_in;\n\
                    set sdtm.raw{n};\n\
                 run;\n\
                 \n\
                 %{macro_name}(inds=work.p{n}_in, outds=adam.ad{n});\n"
            )
            .into_bytes(),
        ));
    }
    files
}

fn findings(files: Vec<(String, Vec<u8>)>) -> Vec<klew_model::Finding> {
    let project = load_files(files, None, 0);
    let context = context_for(&project, Default::default(), Vec::new());
    only(&klew_findings::evaluate(&context), "RISK001")
}

const DERIVES: &str = "%macro derive_flags(inds=, outds=);\n\
                          data &outds;\n\
                             set &inds;\n\
                             if not missing(aval) and aval > 0 then flagn = 1;\n\
                             else flagn = 0;\n\
                          run;\n\
                       %mend derive_flags;\n";

/// The shape D040 exists to keep quiet: widely called, and it cannot put a
/// wrong number anywhere.
const TITLES_ONLY: &str = "%macro std_titles(inds=, outds=);\n\
                              title1 \"Protocol ABC-001\";\n\
                              title2 \"&outds\";\n\
                              %put NOTE: titles set for &inds;\n\
                           %mend std_titles;\n";

/// Also quiet: it reads and stops the run, and creates nothing.
const ASSERTS: &str = "%macro assert_exists(inds=, outds=);\n\
                          data _null_;\n\
                             set &inds nobs=n;\n\
                             if n = 0 then abort cancel;\n\
                             stop;\n\
                          run;\n\
                       %mend assert_exists;\n";

#[test]
fn a_derivation_macro_many_programs_call_is_reported() {
    let found = findings(callers(12, DERIVES, "derive_flags"));

    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0].title.contains("DERIVE_FLAGS"),
        "and it names the macro: {}",
        found[0].title
    );
}

#[test]
fn the_finding_matches_the_severity_the_rule_declares() {
    // The rule declared Medium and then always overrode to High or Critical,
    // so the checklist row understated every finding beneath it.
    let found = findings(callers(30, DERIVES, "derive_flags"));

    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(
        found[0].severity,
        klew_model::Severity::Medium,
        "one severity, and it is the one the rule advertises"
    );
}

#[test]
fn a_titles_macro_is_not_a_risk_however_widely_it_is_called() {
    // The near-miss D040 was written for. abc001 calls %ASSERT_EXISTS from
    // forty places, and reporting that tells a team their shared code is
    // shared.
    let found = findings(callers(12, TITLES_ONLY, "std_titles"));
    assert!(found.is_empty(), "{found:?}");
}

#[test]
fn a_data_null_macro_creates_nothing_and_is_not_a_risk() {
    let found = findings(callers(12, ASSERTS, "assert_exists"));
    assert!(found.is_empty(), "{found:?}");
}

#[test]
fn a_derivation_macro_only_a_few_programs_call_is_not_reported() {
    let found = findings(callers(3, DERIVES, "derive_flags"));
    assert!(found.is_empty(), "{found:?}");
}
