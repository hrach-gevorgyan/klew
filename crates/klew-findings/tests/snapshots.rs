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
            "\n[{:?}/{:?}] {} {} @ {where_}\n  {}\n  do: {}\n",
            finding.kind,
            finding.severity,
            finding.rule.as_str(),
            finding.title,
            finding.detail,
            finding.remedy.as_deref().unwrap_or("—"),
        ));

        // The rows and the conclusion, not just the headline. Once rules
        // aggregate project-wide the title is a count and the instances carry
        // the content — snapshotting only the title would leave the part a
        // reader acts on with no regression cover at all.
        if let Some(summary) = &finding.summary {
            out.push_str(&format!("  = {summary}\n"));
        }
        // The file, not just the line. Two occurrences of the same hardcoded
        // path in two different programs are two separate fixes, and a row
        // reading `@ 15:17` cannot tell them apart once a rule aggregates
        // across files.
        for instance in &finding.instances {
            let file = project
                .paths
                .get(instance.at.file.0 as usize)
                .map(String::as_str)
                .unwrap_or("?");
            out.push_str(&format!(
                "  - {} @ {file}:{}\n",
                instance.label, instance.at.line_start
            ));
        }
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
