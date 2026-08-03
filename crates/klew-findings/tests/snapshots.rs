//! Snapshot of every finding on the fixture projects.
//!
//! Detail text is a template over structured evidence, so any change to what
//! Klew says shows up here as a diff. Review every one deliberately —
//! accepting a snapshot without reading it defeats the purpose.

mod common;

use common::{findings, load};

fn render(name: &str) -> String {
    let project = load(name);
    let found = findings(&project);

    let mut out = format!("{} findings\n", found.len());
    for finding in &found {
        let where_ = finding
            .locations
            .first()
            .map(|s| format!("{}:{}", s.line_start, s.col_start))
            .unwrap_or_default();
        // The remedy is snapshotted too. It is the part of a finding a reader
        // actually acts on, so it needs the same protection against a careless
        // edit as the detail text.
        out.push_str(&format!(
            "\n[{:?}/{:?}] {} {} @ {where_}\n  {}\n  do: {}\n  {}\n",
            finding.kind,
            finding.severity,
            finding.rule.as_str(),
            finding.title,
            finding.detail,
            finding.remedy.as_deref().unwrap_or("—"),
            finding
                .estimated_cost_hours
                .map(|h| format!("cost: {h:.2}h"))
                .unwrap_or_else(|| "cost: —".to_string()),
        ));
    }
    out
}

#[test]
fn clean_study() {
    insta::assert_snapshot!("clean_study", render("clean_study"));
}

#[test]
fn simple_study() {
    insta::assert_snapshot!("simple_study", render("simple_study"));
}

#[test]
fn messy_study() {
    insta::assert_snapshot!("messy_study", render("messy_study"));
}

#[test]
fn broken_study() {
    insta::assert_snapshot!("broken_study", render("broken_study"));
}
