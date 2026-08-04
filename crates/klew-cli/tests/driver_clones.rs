//! A driver repeating itself is not duplicated code.
//!
//! `90_run_all.sas` is thirty `%include` lines with a header comment each. The
//! clone detector saw twenty-seven duplicated lines in it and was right about
//! the tokens and wrong about the meaning: repetition is the *form* of a
//! driver, the same way a table of contents repeats. There is nothing to
//! extract and nothing to fix, so the finding could only ever be dismissed —
//! and a report whose largest duplication finding is always dismissed teaches
//! the reader to dismiss the rest.

use std::path::PathBuf;

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(name)
}

fn audit() -> klew_model::AuditResult {
    let root = fixture("fixtures/projects/abc001_study");
    let (files, other, _) = klew_cli::discover::discover_all(&root);
    let mut config = klew_cli::config::Config::load_from_project(&root).expect("config");
    let sas_paths: Vec<String> = files.iter().map(|f| f.path.clone()).collect();
    config.layout = klew_cli::layout::resolve(&config.layout, &sas_paths, &other);

    klew_cli::audit::run(
        &root,
        &files,
        &config,
        &klew_cli::audit::AuditOptions {
            include_snippets: false,
            now: 0,
            baseline: Default::default(),
            logs: None,
            other_paths: other,
        },
    )
}

#[test]
fn the_driver_is_left_out_of_duplication() {
    let audit = audit();
    let paths: Vec<&str> = audit.files.iter().map(|f| f.path.as_str()).collect();

    let in_driver: Vec<u32> = audit
        .clones
        .iter()
        .filter(|group| {
            group.occurrences.iter().all(|span| {
                paths
                    .get(span.file.0 as usize)
                    .is_some_and(|p| p.ends_with("90_run_all.sas"))
            })
        })
        .map(|group| group.lines)
        .collect();

    assert!(
        in_driver.is_empty(),
        "the driver's own repetition is not a clone group: {in_driver:?} line(s) reported"
    );
}

#[test]
fn duplication_elsewhere_still_reports() {
    // The other half, and the one that matters. Excluding a role must not
    // become excluding the check: 12_adam_advs.sas and 13_adam_adlb.sas share
    // twenty-one lines of the same derivation, which is a real finding and the
    // reason this rule exists.
    let audit = audit();
    assert!(
        !audit.clones.is_empty(),
        "duplication outside the driver is still found"
    );

    let paths: Vec<&str> = audit.files.iter().map(|f| f.path.as_str()).collect();
    let touches_production = audit.clones.iter().any(|group| {
        group.occurrences.iter().any(|span| {
            paths
                .get(span.file.0 as usize)
                .is_some_and(|p| p.contains("adam"))
        })
    });
    assert!(touches_production, "the ADaM pair is still reported");
}
