//! The Phase 7 gate, as far as it can be checked without a browser.
//!
//! The one thing these cannot do is execute the viewer's JavaScript, so the
//! schema-version refusal and the rendering itself are verified by inspection
//! plus a manual check. Everything that can be asserted mechanically, is.

use std::collections::HashMap;

use klew_graph::build as build_graph;
use klew_lexer::lex;
use klew_metrics::{analyse, MetricsConfig};
use klew_model::{AuditResult, ConfigSnapshot, FileEntry, FileId, SCHEMA_VERSION};
use klew_report::{build, render_html, render_json, ReportInput};
use klew_sas::{parse_project, SourceFile};

const PROGRAM: &str = "\
/*--------------------------------------------------------------------------
  Purpose : A small program with something to find.
  --------------------------------------------------------------------------*/
libname raw \"C:\\studies\\abc001\\raw\";

data sdtm.dm;
   set raw.demog;
   studyid = \"ABC-001\";
run;

data work.out;
   set &unknown_source;
run;
";

fn audit_of(files: &[(&str, &str)], include_snippets: bool) -> AuditResult {
    let lexed: Vec<_> = files
        .iter()
        .enumerate()
        .map(|(i, (_, text))| lex(FileId(i as u32), text.as_bytes()))
        .collect();

    let sources: Vec<SourceFile> = files
        .iter()
        .zip(&lexed)
        .enumerate()
        .map(|(i, ((path, _), lexed))| SourceFile {
            file: FileId(i as u32),
            path,
            lexed,
        })
        .collect();
    let parsed = parse_project(&sources);

    let graph_inputs: Vec<klew_graph::ProgramInput> = sources
        .iter()
        .zip(&parsed)
        .map(|(s, p)| klew_graph::ProgramInput {
            file: s.file,
            path: s.path,
            parsed: p,
        })
        .collect();
    let graph = build_graph(&graph_inputs);

    let metric_inputs: Vec<klew_metrics::ProgramInput> = files
        .iter()
        .zip(&lexed)
        .zip(&parsed)
        .enumerate()
        .map(
            |(i, (((path, _), lexed), parsed))| klew_metrics::ProgramInput {
                file: FileId(i as u32),
                path,
                lexed,
                parsed,
                last_modified: Some(0),
            },
        )
        .collect();
    let analysis = analyse(&metric_inputs, &graph, &MetricsConfig::default());

    let file_entries: Vec<FileEntry> = files
        .iter()
        .enumerate()
        .map(|(i, (path, _))| FileEntry {
            id: FileId(i as u32),
            path: (*path).to_string(),
            content_hash: format!("{i:016x}"),
            source: None,
        })
        .collect();

    let source_text: HashMap<FileId, String> = lexed
        .iter()
        .enumerate()
        .map(|(i, lexed)| (FileId(i as u32), lexed.source.clone()))
        .collect();

    build(ReportInput {
        reviews_unmatched: Vec::new(),
        project_root: "study".to_string(),
        project_name: "study".to_string(),
        generated_at: 1_700_000_000,
        code_identity: "0123456789abcdef".to_string(),
        hash_algorithm: "fnv1a-64".to_string(),
        roles: Default::default(),
        qc_scope: Default::default(),
        checks: Vec::new(),
        logs: Vec::new(),
        artifacts: Vec::new(),
        comparisons: Vec::new(),
        independence: Vec::new(),
        extra_diagnostics: Vec::new(),
        files: file_entries,
        graph: &graph,
        analysis: &analysis,
        // Findings are supplied by the caller in a real run; a couple of
        // hand-made ones keep this test independent of the rule set.
        findings: sample_findings(),
        config: ConfigSnapshot {
            risk_weights: Default::default(),
            thresholds: Default::default(),
            disabled_rules: Vec::new(),
            severity_overrides: Default::default(),
            rule_ignores: Default::default(),
            no_snippets: !include_snippets,
            scan: "everything".to_string(),
        },
        sources: source_text,
        include_snippets,
    })
}

fn sample_findings() -> Vec<klew_model::Finding> {
    use klew_model::*;
    vec![Finding {
        id: FindingId(0),
        rule: RuleId::new("HARD001"),
        kind: FindingKind::Problem,
        review: None,
        key: "HARD001|a.sas|Hardcoded path".to_string(),
        severity: Severity::Medium,
        category: FindingCategory::Maintainability,
        title: "Hardcoded path".to_string(),
        detail: "A path that will not exist elsewhere.".to_string(),
        remedy: Some("Build it from a %let at the top of the study.".to_string()),
        locations: vec![SourceSpan {
            file: FileId(0),
            line_start: 4,
            line_end: 4,
            col_start: 14,
            col_end: 40,
        }],
        instances: Vec::new(),
        summary: None,
        entities: Vec::new(),
        evidence: Evidence::HardcodedPath {
            path: "C:\\studies\\abc001\\raw".to_string(),
        },
        snippet: None,
    }]
}

#[test]
fn the_html_makes_no_external_requests() {
    // CONSTRAINTS.md C7: the report must render from a file:// path with the
    // network off. One careless edit — a font, a CDN script — undoes that
    // silently, so it is asserted rather than trusted.
    let html = render_html(&audit_of(&[("a.sas", PROGRAM)], true)).expect("render");

    // XML namespaces look like URLs and are never fetched — `createElementNS`
    // needs the SVG one to make an element at all. Removing them first keeps
    // the check strict about everything else rather than being relaxed to
    // accommodate them.
    let scanned = html
        .replace("http://www.w3.org/2000/svg", "")
        .replace("http://www.w3.org/1999/xhtml", "");

    for forbidden in [
        "http://",
        "https://",
        "//cdn",
        "<link",
        "src=",
        "@import",
        "url(",
        "fonts.googleapis",
    ] {
        assert!(
            !scanned.contains(forbidden),
            "audit.html contains `{forbidden}`, which would make it need the network"
        );
    }
}

#[test]
fn the_html_names_its_author() {
    // A condition of the licence (LICENSE, Part 2), so not a matter of layout.
    let html = render_html(&audit_of(&[("a.sas", PROGRAM)], true)).expect("render");
    let footer = html.split("<footer>").nth(1).expect("a footer");
    let footer = footer.split("</footer>").next().unwrap_or_default();
    assert!(footer.contains("Hrach Gevorgyan"), "{footer}");
    assert!(footer.contains("github.com/hrach-gevorgyan/klew"));
}

#[test]
fn the_html_carries_its_own_data_style_and_script() {
    let html = render_html(&audit_of(&[("a.sas", PROGRAM)], true)).expect("render");

    assert!(html.starts_with("<!DOCTYPE html>"));
    assert!(html.contains("<style>"), "stylesheet inlined");
    assert!(html.contains("window.KLEW_DATA"), "data inlined");
    assert!(html.contains("klew-data"), "data block present");
    assert!(html.len() > 10_000, "a report this small is probably empty");
}

#[test]
fn a_closing_script_tag_in_the_data_cannot_break_out() {
    // A dataset named `</script>` would end the data block and inject markup.
    let program = "data work.x;\n   note = \"</script><img>\";\n   set sdtm.dm;\nrun;\n";
    let html = render_html(&audit_of(&[("a.sas", program)], true)).expect("render");

    let data_start = html.find("id=\"klew-data\"").expect("data block");
    let data_end = html[data_start..].find("</script>").expect("block ends") + data_start;
    let block = &html[data_start..data_end];

    assert!(
        !block.contains("</script"),
        "the data block must not contain a closing script tag"
    );
    assert!(block.contains(r"<\/script"), "it should be escaped instead");
}

#[test]
fn the_viewer_source_cannot_end_its_own_script_block() {
    // The data block was escaped and the script block was not, so a comment in
    // app.js that mentioned a closing script tag ended it: the browser drew the
    // remaining 170 KB of JavaScript as text on the page, threw nothing, and
    // logged nothing. Nothing in the suite runs a browser, and the stub DOM
    // harness never sees the HTML, so only this can catch it.
    //
    // Every script block, not just the viewer's: whichever one lets a closing
    // tag through is the one that breaks the report.
    let html = render_html(&audit_of(&[("a.sas", PROGRAM)], true)).expect("render");

    // Counted, not walked. Walking each block and asking whether it contains a
    // closing tag can never fail: the block is *defined* as ending at the first
    // one, which is exactly what the browser does and exactly what the bug
    // does. An extra closing tag is the thing that gives it away.
    let opens = html.matches("<script").count();
    let closes = html.matches("</script>").count();
    assert_eq!(
        opens, closes,
        "{closes} closing script tags against {opens} opening ones — something \
         inside a block ends it early, and everything after it renders as text"
    );

    // The data, the review record, the two-line bootstrap and the viewer. A
    // count nobody checks would let this pass over an empty document.
    assert_eq!(opens, 4, "the report should carry four script blocks");
}

#[test]
fn a_reviewed_report_carries_the_decisions_it_was_saved_with() {
    // What makes the review record invisible to the reader: the report holds
    // it, so there is no JSON file to keep beside the study, and the next run
    // reads the decisions back out of the report itself.
    let mut audit = audit_of(&[("a.sas", PROGRAM)], true);
    let key = audit.findings.first().expect("a finding").key.clone();
    audit.findings[0].review = Some(klew_model::Review {
        status: klew_model::ReviewStatus::Closed,
        reason: "Reviewed against the spec.".to_string(),
        who: "A. Lead".to_string(),
        date: "2026-08-06".to_string(),
    });
    // A decision about something this run did not find must survive too, or the
    // first save after a rule is switched off deletes it.
    audit.reviews_unmatched = vec![klew_model::ReviewEntry {
        key: "GONE001|b.sas|Something that no longer fires".to_string(),
        review: klew_model::Review {
            status: klew_model::ReviewStatus::InReview,
            reason: String::new(),
            who: "A. Lead".to_string(),
            date: "2026-08-06".to_string(),
        },
    }];

    let html = render_html(&audit).expect("render");
    let start = html
        .find(r#"id="klew-review">"#)
        .expect("the review block is present")
        + r#"id="klew-review">"#.len();
    let block = &html[start..start + html[start..].find("</script>").expect("it ends")];

    let record: serde_json::Value = serde_json::from_str(block).expect("valid JSON");
    let reviews = record["reviews"].as_array().expect("a list");
    assert_eq!(reviews.len(), 2, "both decisions travel in the report");
    assert!(reviews
        .iter()
        .any(|r| r["key"] == key && r["status"] == "closed"));
    assert!(reviews.iter().any(
        |r| r["key"] == "GONE001|b.sas|Something that no longer fires"
            && r["status"] == "in_review"
    ));
}

#[test]
fn snippets_are_included_by_default() {
    let audit = audit_of(&[("a.sas", PROGRAM)], true);
    let finding = audit.findings.first().expect("one finding");

    let snippet = finding.snippet.as_ref().expect("snippet present");
    assert!(
        snippet.contains("libname raw"),
        "the snippet shows the line the finding is about: {snippet}"
    );
    assert!(snippet.contains("|"), "with line numbers");
}

#[test]
fn no_snippets_omits_the_source_but_keeps_the_spans() {
    // The point of the flag: the report can travel under looser controls than
    // the code it describes, and still be actionable by someone who has both.
    let audit = audit_of(&[("a.sas", PROGRAM)], false);
    let finding = audit.findings.first().expect("one finding");

    assert!(finding.snippet.is_none(), "no source text");
    assert!(!finding.locations.is_empty(), "spans retained");
    assert_eq!(finding.locations[0].line_start, 4);
    assert!(audit.config.no_snippets, "and the report says so");

    let html = render_html(&audit).expect("render");
    assert!(
        !html.contains("libname raw \\\"C:"),
        "no source line should reach the HTML"
    );
}

#[test]
fn the_json_round_trips_through_the_documented_shape() {
    // audit.json is a public contract (C9). If it cannot be read back into the
    // model it is not one.
    let audit = audit_of(&[("a.sas", PROGRAM)], true);
    let json = render_json(&audit).expect("serialize");

    let parsed: AuditResult = serde_json::from_str(&json).expect("deserialize");
    assert_eq!(parsed.schema_version, SCHEMA_VERSION);
    assert_eq!(parsed.entities.len(), audit.entities.len());
    assert_eq!(parsed.edges.len(), audit.edges.len());
    assert_eq!(parsed.findings.len(), audit.findings.len());
    assert_eq!(parsed.files.len(), audit.files.len());
}

#[test]
fn the_report_carries_the_config_that_produced_it() {
    // So a score can be explained six months later without guessing which
    // weights were in force.
    let audit = audit_of(&[("a.sas", PROGRAM)], true);
    let json = render_json(&audit).expect("serialize");
    assert!(json.contains("\"config\""));
    assert!(json.contains("\"schema_version\""));
    assert!(json.contains("\"klew_version\""));
}

#[test]
fn entities_carry_their_metrics_into_the_report() {
    let audit = audit_of(&[("a.sas", PROGRAM)], true);
    let program = audit
        .entities
        .iter()
        .find(|e| e.kind == klew_model::EntityKind::Program)
        .expect("a program entity");

    let metrics = program.metrics.as_ref().expect("metrics attached");
    assert!(metrics.loc > 0);
    assert!(
        !metrics.risk.components.is_empty(),
        "D009: the breakdown travels with the score"
    );
}

#[test]
fn the_viewer_refuses_a_schema_version_it_does_not_understand() {
    // The refusal itself runs in the browser, so what is checked here is that
    // the guard exists and that its constant cannot drift from the schema the
    // reports are written with. Rendering is verified by hand.
    let script = include_str!("../../../viewer/app.js");

    assert!(
        script.contains("SUPPORTED_MAJOR"),
        "the viewer must check the schema version"
    );
    assert!(
        script.contains("cannot be displayed"),
        "and refuse rather than misrender"
    );

    let major: u32 = SCHEMA_VERSION
        .split('.')
        .next()
        .and_then(|m| m.parse().ok())
        .expect("schema version has a major");
    assert!(
        script.contains(&format!("SUPPORTED_MAJOR = {major}")),
        "viewer supports a different major version than {SCHEMA_VERSION}"
    );
}

#[test]
fn an_empty_project_still_produces_a_valid_report() {
    let audit = audit_of(&[("empty.sas", "")], true);
    let json = render_json(&audit).expect("serialize");
    let _: AuditResult = serde_json::from_str(&json).expect("deserialize");
    let html = render_html(&audit).expect("render");
    assert!(html.contains("<!DOCTYPE html>"));
}

#[test]
fn the_report_has_six_menus_and_none_offers_more_than_five_sections() {
    // The structure agreed in docs/REPORT-PLAN.md. Everything Klew computes
    // appears exactly once; the menus link into each other rather than
    // repeating. Five sections or fewer in each is what keeps a menu read
    // rather than scanned.
    //
    // Normalised first: a checkout can restore the viewer with CRLF, and a
    // pattern written with a bare newline then matches nothing, so the test
    // would pass by finding nothing at all.
    let script = include_str!("../../../viewer/app.js").replace("\r\n", "\n");

    // Anchored on `sections: [`, which appears once per menu and nowhere else.
    // The first draft split on `id: "` and counted nine, because `id` is a
    // common key — a test that matches too much fails for the wrong reason.
    let menus: Vec<&str> = script
        .split("sections: [")
        .skip(1)
        .map(|rest| rest.split(']').next().unwrap_or(""))
        .collect();

    assert_eq!(menus.len(), 6, "six menus, per docs/REPORT-PLAN.md");

    for (index, list) in menus.iter().enumerate() {
        let sections = list.matches("view").count();
        assert!(
            (1..=5).contains(&sections),
            "menu {} has {sections} sections; one to five is the rule",
            index + 1
        );
    }
}
