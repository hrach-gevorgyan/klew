//! Resolution levels, one fixture per case (`fixtures/resolution/`).
//!
//! Two failures matter here and they are not symmetric. Reporting an
//! unresolvable reference as `Literal` is a confident lie and the worst thing
//! Klew can produce. Reporting a literal as unresolvable is noise, and merely
//! bad. These tests are written to catch the first.

use std::{collections::BTreeMap, fs, path::PathBuf};

use klew_lexer::lex;
use klew_model::{FileId, Resolution, UnresolvableReason};
use klew_sas::{parse_file, DatasetRef, ParsedFile};

fn parse(name: &str) -> ParsedFile {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/resolution")
        .join(name);
    let bytes = fs::read(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    let lexed = lex(FileId(0), &bytes);
    parse_file(FileId(0), &lexed)
}

/// Every dataset reference by normalized name, so assertions read as
/// `name -> resolution`.
fn refs(parsed: &ParsedFile) -> BTreeMap<String, Resolution> {
    parsed
        .facts
        .iter()
        .filter_map(|f| f.dataset())
        .map(|d| (d.name.clone(), d.resolution.clone()))
        .collect()
}

fn all_refs(parsed: &ParsedFile) -> Vec<&DatasetRef> {
    parsed.facts.iter().filter_map(|f| f.dataset()).collect()
}

fn reason_of(resolution: &Resolution) -> Option<UnresolvableReason> {
    match resolution {
        Resolution::Unresolvable { reason, .. } => Some(*reason),
        _ => None,
    }
}

#[test]
fn a_plain_let_resolves() {
    let parsed = parse("let_resolved.sas");
    let refs = refs(&parsed);

    let resolution = refs
        .get("ADAM.ADSL")
        .unwrap_or_else(|| panic!("ADAM.ADSL missing from {:?}", refs.keys()));
    assert!(
        matches!(resolution, Resolution::ResolvedMacroVar { .. }),
        "&outlib..&dsname should resolve, got {resolution:?}"
    );
    assert_eq!(parsed.resolution_coverage(), Some(1.0));
}

#[test]
fn a_conditional_let_is_unresolvable_and_says_why() {
    let parsed = parse("let_conditional.sas");
    let unresolved: Vec<_> = all_refs(&parsed)
        .iter()
        .filter_map(|r| reason_of(&r.resolution))
        .collect();

    assert!(
        unresolved.contains(&UnresolvableReason::ConditionalAssignment),
        "three visible branches, none of them the answer; got {unresolved:?}"
    );
}

#[test]
fn call_symput_is_unresolvable_with_the_right_reason() {
    let parsed = parse("call_symput.sas");
    let reasons: Vec<_> = all_refs(&parsed)
        .iter()
        .filter_map(|r| reason_of(&r.resolution))
        .collect();

    assert!(
        reasons.contains(&UnresolvableReason::CallSymput),
        "the name comes from data; got {reasons:?}"
    );
    // The control table it reads is an ordinary literal reference.
    assert!(refs(&parsed).contains_key("CONTROL.DATASET_REGISTRY"));
}

#[test]
fn sysfunc_leaves_the_stem_known() {
    let parsed = parse("sysfunc.sas");
    let refs = refs(&parsed);

    let snapshot = refs
        .get("WORK.SNAPSHOT_")
        .unwrap_or_else(|| panic!("expected a partially resolved stem in {:?}", refs.keys()));
    assert!(
        matches!(snapshot, Resolution::PartiallyResolved { .. }),
        "library and stem are known, only the timestamp is not: {snapshot:?}"
    );
}

#[test]
fn an_undefined_variable_is_named_as_such() {
    let parsed = parse("undefined_var.sas");
    let has_unknown = all_refs(&parsed).iter().any(|r| {
        reason_of(&r.resolution) == Some(UnresolvableReason::UnknownMacroVariable)
            || matches!(r.resolution, Resolution::PartiallyResolved { .. })
    });
    assert!(has_unknown, "{:?}", all_refs(&parsed));
}

#[test]
fn partial_resolution_keeps_the_known_half() {
    let parsed = parse("partial.sas");
    let names: Vec<&str> = all_refs(&parsed).iter().map(|r| r.name.as_str()).collect();

    // "something ending in _ADSL, in ADAM" is far more useful than "unknown".
    assert!(
        names.iter().any(|n| n.contains("_ADSL")),
        "the known half must survive: {names:?}"
    );
    // The literal reads in this fixture are fine; it is the ones written with
    // an `&` that must never come out Literal.
    for reference in all_refs(&parsed) {
        if reference.raw.contains('&') {
            assert!(
                !matches!(reference.resolution, Resolution::Literal),
                "{} contains a macro reference and cannot be Literal",
                reference.raw
            );
        }
    }
}

#[test]
fn a_macro_parameter_resolves_differently_at_each_call_site() {
    let parsed = parse("macro_param.sas");
    let names: Vec<&str> = all_refs(&parsed).iter().map(|r| r.name.as_str()).collect();

    assert!(
        names.contains(&"WORK.DM_FLAGGED"),
        "lib= omitted, so the default work applies: {names:?}"
    );
    assert!(
        names.contains(&"ADAM.AE_FLAGGED"),
        "second call passes lib=adam: {names:?}"
    );
    assert!(
        names.contains(&"SDTM.DM") && names.contains(&"SDTM.AE"),
        "inds= differs per call: {names:?}"
    );

    // The third call passes an unresolvable value; the other two still resolve.
    assert!(
        all_refs(&parsed)
            .iter()
            .any(|r| matches!(r.resolution, Resolution::Unresolvable { .. })),
        "&runtime_source is not knowable: {names:?}"
    );
}

#[test]
fn a_local_shadows_the_global_and_does_not_leak() {
    let parsed = parse("scope_shadowing.sas");
    let names: Vec<&str> = all_refs(&parsed).iter().map(|r| r.name.as_str()).collect();

    assert!(
        names.contains(&"WORK.SHADOWED"),
        "%local lib = work inside %inner: {names:?}"
    );
    assert!(
        names.contains(&"ADAM.AFTER_INNER"),
        "the %local must not leak past %mend: {names:?}"
    );
    assert!(
        names.contains(&"QC.REASSIGNED"),
        "%outer_no_local has no %local, so it writes the global: {names:?}"
    );
    assert!(
        names.contains(&"QC.AFTER_OUTER"),
        "and that change persists afterwards: {names:?}"
    );
}

#[test]
fn indirect_references_are_not_guessed() {
    let parsed = parse("double_ampersand.sas");

    // Every value is visible in the file, which is exactly what makes this
    // tempting. Resolving it would mean simulating the %do loop.
    for reference in all_refs(&parsed) {
        if reference.raw.contains("&&") {
            assert!(
                matches!(reference.resolution, Resolution::Unresolvable { .. }),
                "{} must not be resolved: {:?}",
                reference.raw,
                reference.resolution
            );
        }
    }
    assert!(
        all_refs(&parsed)
            .iter()
            .any(|r| reason_of(&r.resolution) == Some(UnresolvableReason::RuntimeMacroVariable)),
        "{:?}",
        all_refs(&parsed)
    );
}

#[test]
fn the_same_text_can_mean_two_datasets() {
    // `&lib..first` appears twice with a %let between them. A symbol table
    // holding only the final value gets both wrong and reports no uncertainty.
    let parsed = parse("let_reassigned.sas");
    let names: Vec<&str> = all_refs(&parsed).iter().map(|r| r.name.as_str()).collect();

    assert!(names.contains(&"SDTM.FIRST"), "{names:?}");
    assert!(names.contains(&"ADAM.SECOND"), "{names:?}");
    assert!(
        names.contains(&"ADAM.FIRST"),
        "the second &lib..first is ADAM.FIRST, not SDTM.FIRST: {names:?}"
    );
}

#[test]
fn quoting_prevents_a_reference_from_being_one() {
    // Inside %nrstr, `&lib..adsl` is text. Inventing an ADAM.ADSL edge here is
    // a wrong edge, which is worse than a missing one.
    let parsed = parse("quoting_blocks_resolution.sas");
    let literal_reads = all_refs(&parsed)
        .iter()
        .filter(|r| r.name == "ADAM.ADSL" && matches!(r.resolution, Resolution::Literal))
        .count();
    assert_eq!(
        literal_reads,
        0,
        "a name behind %nrstr must never come out Literal: {:?}",
        all_refs(&parsed)
    );
}

#[test]
fn a_macro_outside_the_project_is_a_call_and_nothing_more() {
    let parsed = parse("autocall_macro.sas");
    let calls: Vec<&str> = parsed
        .facts
        .iter()
        .filter_map(|f| match f {
            klew_sas::Fact::CallsMacro { name, .. } => Some(name.as_str()),
            _ => None,
        })
        .collect();

    for expected in ["CORP_STANDARD_HEADER", "GEN_TLF_FOOTER", "STORED_DERIVE"] {
        assert!(
            calls.contains(&expected),
            "{expected} must be recorded as a call even though its body is elsewhere: {calls:?}"
        );
    }
}

#[test]
fn every_unresolvable_reference_leaves_a_diagnostic() {
    // The silent-omission rule applied to resolution: an edge Klew cannot
    // verify must be visible in the output, not merely flagged in a field
    // nobody reads.
    for name in [
        "call_symput.sas",
        "sysfunc.sas",
        "undefined_var.sas",
        "double_ampersand.sas",
        "symget_resolve.sas",
    ] {
        let parsed = parse(name);
        let unresolvable = all_refs(&parsed)
            .iter()
            .filter(|r| matches!(r.resolution, Resolution::Unresolvable { .. }))
            .count();

        if unresolvable > 0 {
            let reported = parsed
                .diagnostics
                .iter()
                .filter(|d| d.message.contains("cannot be resolved"))
                .count();
            assert!(
                reported >= unresolvable,
                "{name}: {unresolvable} unresolvable references but only {reported} diagnostics"
            );
        }
    }
}
