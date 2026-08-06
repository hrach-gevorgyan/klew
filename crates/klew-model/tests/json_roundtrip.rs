//! Every model type round-trips through JSON (Phase 0 gate).
//!
//! Each case asserts equality after `to_string` → `from_str`, so a field that
//! fails to serialize or deserialize fails the test rather than silently
//! dropping from `audit.json`.

use std::collections::BTreeMap;

use klew_model::*;

fn roundtrip<T>(value: T)
where
    T: serde::Serialize + serde::de::DeserializeOwned + PartialEq + std::fmt::Debug,
{
    let json = serde_json::to_string(&value).expect("serialize");
    let back: T = serde_json::from_str(&json).expect("deserialize");
    assert_eq!(value, back, "round-trip mismatch via {json}");
}

fn span() -> SourceSpan {
    SourceSpan {
        file: FileId(3),
        line_start: 40,
        line_end: 42,
        col_start: 1,
        col_end: 17,
    }
}

fn risk() -> RiskScore {
    RiskScore {
        total: 62.5,
        components: vec![RiskComponent {
            name: "complexity".to_string(),
            raw_value: 18.0,
            normalized: 0.75,
            weight: 0.25,
            contribution: 18.75,
        }],
    }
}

fn entity_metrics() -> EntityMetrics {
    EntityMetrics {
        loc: 240,
        effective_loc: 180,
        comment_lines: 40,
        comment_ratio: 0.25,
        cyclomatic_complexity: 18,
        max_nesting_depth: 4,
        macro_param_count: Some(3),
        hardcoded_literals: 7,
        fan_in: 12,
        fan_out: 5,
        unresolvable_ref_count: 2,
        last_modified: Some(1_700_000_000),
        risk: risk(),
    }
}

#[test]
fn ids_roundtrip() {
    roundtrip(FileId(0));
    roundtrip(EntityId(4_294_967_295));
    roundtrip(FindingId(7));
    roundtrip(RuleId::new("DUP001"));
}

#[test]
fn rule_id_serializes_as_its_string() {
    let json = serde_json::to_string(&RuleId::new("TRACE001")).expect("serialize");
    assert_eq!(json, r#""TRACE001""#);
}

#[test]
fn source_span_roundtrips() {
    roundtrip(span());
}

#[test]
fn every_resolution_variant_roundtrips() {
    roundtrip(Resolution::Literal);
    roundtrip(Resolution::ResolvedMacroVar {
        source: span(),
        resolved_from: "%let studyid = ABC101".to_string(),
    });
    roundtrip(Resolution::PartiallyResolved {
        known_part: "_ADSL".to_string(),
        raw_text: "&prefix._adsl".to_string(),
    });
    roundtrip(Resolution::Unresolvable {
        raw_text: "&dsn".to_string(),
        reason: UnresolvableReason::CallSymput,
    });
}

#[test]
fn every_unresolvable_reason_roundtrips() {
    for reason in [
        UnresolvableReason::RuntimeMacroVariable,
        UnresolvableReason::CallSymput,
        UnresolvableReason::SysfuncComputed,
        UnresolvableReason::ConditionalAssignment,
        UnresolvableReason::UnknownMacroVariable,
        UnresolvableReason::Other,
    ] {
        roundtrip(reason);
    }
}

#[test]
fn every_entity_kind_roundtrips() {
    for kind in [
        EntityKind::Program,
        EntityKind::Macro,
        EntityKind::RFunction,
        EntityKind::Dataset,
        EntityKind::Library,
        EntityKind::MacroVariable,
        EntityKind::Format,
        EntityKind::ExternalFile,
    ] {
        roundtrip(kind);
    }
}

#[test]
fn entity_roundtrips_with_and_without_optionals() {
    let with = Entity {
        id: EntityId(1),
        kind: EntityKind::Macro,
        name: "MAKE_ADSL".to_string(),
        raw_name: "make_adsl".to_string(),
        resolution: Resolution::Literal,
        defined_at: Some(span()),
        is_external: false,
        is_synthetic: false,
        role: Some(ProgramRole::MacroLibrary),
        params: vec!["data=".to_string(), "out=".to_string()],
        value_count: None,
        stage: None,
        metrics: Some(entity_metrics()),
    };
    roundtrip(with);

    // Datasets are referenced, not declared — `defined_at` and `metrics` are None.
    roundtrip(Entity {
        id: EntityId(2),
        kind: EntityKind::Dataset,
        name: "WORK.ADSL".to_string(),
        raw_name: "adsl".to_string(),
        resolution: Resolution::Literal,
        defined_at: None,
        is_external: false,
        is_synthetic: false,
        role: None,
        params: Vec::new(),
        value_count: None,
        stage: None,
        metrics: None,
    });
}

#[test]
fn every_edge_kind_roundtrips() {
    for kind in [
        EdgeKind::Calls,
        EdgeKind::Includes,
        EdgeKind::Reads,
        EdgeKind::Writes,
        EdgeKind::Defines,
        EdgeKind::UsesMacroVar,
        EdgeKind::AssignsLibref,
    ] {
        roundtrip(kind);
    }
}

#[test]
fn every_step_kind_roundtrips() {
    roundtrip(StepKind::DataStep);
    roundtrip(StepKind::Proc("SORT".to_string()));
    roundtrip(StepKind::MacroBody);
}

#[test]
fn edge_roundtrips_with_and_without_context() {
    let edge = Edge {
        from: EntityId(1),
        to: EntityId(2),
        kind: EdgeKind::Reads,
        at: span(),
        resolution: Resolution::PartiallyResolved {
            known_part: "_ADSL".to_string(),
            raw_text: "&prefix._adsl".to_string(),
        },
        context: Some(StepContext {
            step_kind: StepKind::Proc("SORT".to_string()),
            step_span: span(),
            via_macro: Some("DERIVE_FLAGS".to_string()),
        }),
    };
    roundtrip(edge.clone());
    roundtrip(Edge {
        context: None,
        ..edge
    });
}

#[test]
fn metrics_roundtrip() {
    roundtrip(entity_metrics());
    roundtrip(risk());
    roundtrip(project_metrics());
}

#[test]
fn entity_metrics_roundtrip_without_optionals() {
    roundtrip(EntityMetrics {
        macro_param_count: None,
        last_modified: None,
        ..entity_metrics()
    });
}

#[test]
fn every_severity_and_category_roundtrips() {
    for severity in [
        Severity::Info,
        Severity::Low,
        Severity::Medium,
        Severity::High,
        Severity::Critical,
    ] {
        roundtrip(severity);
    }
    for category in [
        FindingCategory::Maintainability,
        FindingCategory::Risk,
        FindingCategory::Efficiency,
        FindingCategory::Traceability,
        FindingCategory::Documentation,
    ] {
        roundtrip(category);
    }
}

#[test]
fn severity_orders_least_to_most_severe() {
    assert!(Severity::Info < Severity::Low);
    assert!(Severity::Low < Severity::Medium);
    assert!(Severity::Medium < Severity::High);
    assert!(Severity::High < Severity::Critical);
}

#[test]
fn every_evidence_variant_roundtrips() {
    roundtrip(Evidence::DeadMacro {
        name: "MAKE_ADSL".to_string(),
        defined_at: span(),
    });
    roundtrip(Evidence::Duplication {
        clone_group: 4,
        token_count: 180,
        occurrences: 3,
    });
    roundtrip(Evidence::SinglePointOfFailure {
        dependents: vec![EntityId(2), EntityId(3)],
        fan_in: 2,
    });
    roundtrip(Evidence::UnresolvableReference {
        raw_text: "&dsn".to_string(),
        reason: UnresolvableReason::RuntimeMacroVariable,
    });
    roundtrip(Evidence::CircularDependency {
        cycle: vec![EntityId(1), EntityId(2), EntityId(1)],
    });
    roundtrip(Evidence::ComplexityHotspot {
        complexity: 31,
        comment_ratio: 0.02,
    });
    roundtrip(Evidence::RedundantSort {
        dataset: EntityId(9),
        first: span(),
        second: span(),
    });
}

#[test]
fn finding_roundtrips_with_and_without_optionals() {
    let finding = finding();
    roundtrip(finding.clone());
    roundtrip(Finding {
        snippet: None,
        ..finding
    });
}

#[test]
fn every_diagnostic_kind_roundtrips() {
    for kind in [
        DiagnosticKind::UnexpectedToken,
        DiagnosticKind::UnterminatedString,
        DiagnosticKind::UnterminatedComment,
        DiagnosticKind::MissingStepTerminator,
        DiagnosticKind::EncodingFallback,
        DiagnosticKind::UnreadableFile,
        DiagnosticKind::RecursionLimitReached,
        DiagnosticKind::UnknownConstruct,
    ] {
        roundtrip(kind);
    }
}

#[test]
fn diagnostic_roundtrips_with_and_without_span() {
    roundtrip(ParseDiagnostic {
        file: FileId(3),
        span: Some(span()),
        kind: DiagnosticKind::MissingStepTerminator,
        message: "data step closed implicitly by the next data statement".to_string(),
    });
    roundtrip(ParseDiagnostic {
        file: FileId(3),
        span: None,
        kind: DiagnosticKind::EncodingFallback,
        message: "not valid UTF-8; decoded as Latin-1".to_string(),
    });
}

#[test]
fn audit_result_roundtrips() {
    roundtrip(audit_result());
}

#[test]
fn schema_version_is_pinned() {
    // Pinned deliberately: a bump has to be a decision someone made and wrote
    // down (D013), never something that drifted in with an unrelated change.
    //
    // The version lives in the name of this test and stops matching the moment
    // it moves — it read `schema_version_is_0_3_0` while asserting 0.4.0. Kept
    // out of the name now, so the one place it is written is the assertion.
    assert_eq!(SCHEMA_VERSION, "0.6.0");
    assert_eq!(audit_result().schema_version, "0.6.0");
}

#[test]
fn a_finding_written_before_kind_and_remedy_existed_still_reads() {
    // The 0.1.0 → 0.2.0 bump adds two fields and must not orphan reports
    // already written. An old finding is a Problem with no remedy.
    let json = r#"{
        "id": 3,
        "rule": "HARD001",
        "severity": "Medium",
        "category": "Maintainability",
        "title": "Hardcoded path",
        "detail": "A path that will not exist elsewhere.",
        "locations": [],
        "entities": [],
        "evidence": { "kind": "HardcodedPath", "path": "C:\\studies" },
        "snippet": null
    }"#;

    let finding: Finding = serde_json::from_str(json).expect("0.1.0 finding still parses");
    assert_eq!(finding.kind, klew_model::FindingKind::Problem);
    assert_eq!(finding.remedy, None);
    assert_eq!(finding.rule.as_str(), "HARD001");
}

fn finding() -> Finding {
    Finding {
        id: FindingId(1),
        rule: RuleId::new("TRACE001"),
        kind: klew_model::FindingKind::Limitation,
        review: Some(klew_model::Review {
            status: klew_model::ReviewStatus::Closed,
            reason: "The name comes from the transfer spec, not this code.".to_string(),
            who: "A. Lead".to_string(),
            date: "2026-07-01".to_string(),
        }),
        key: "TRACE001|adam/adsl.sas|Dataset reference cannot be resolved".to_string(),
        severity: Severity::Info,
        category: FindingCategory::Traceability,
        title: "Dataset reference cannot be resolved".to_string(),
        detail: "The input dataset at line 40 is named by &dsn, set at runtime.".to_string(),
        remedy: Some("Nothing to fix; a run log is the only proof available.".to_string()),
        locations: vec![span()],
        instances: vec![klew_model::FindingInstance {
            at: span(),
            label: "&dsn".to_string(),
            // Every occurrence carries its own identity and its own
            // disposition: nine duplicated blocks are nine pieces of work.
            key: "TRACE001|adam/adsl.sas|&dsn".to_string(),
            review: Some(klew_model::Review {
                status: klew_model::ReviewStatus::InReview,
                reason: String::new(),
                who: "A. Lead".to_string(),
                date: "2026-08-06".to_string(),
            }),
        }],
        summary: Some("one conclusion across the occurrences".to_string()),
        entities: vec![EntityId(1)],
        evidence: Evidence::UnresolvableReference {
            raw_text: "&dsn".to_string(),
            reason: UnresolvableReason::CallSymput,
        },
        snippet: Some("set &dsn;".to_string()),
    }
}

fn project_metrics() -> ProjectMetrics {
    ProjectMetrics {
        total_loc: 12_400,
        program_count: 42,
        macro_count: 11,
        resolution_coverage: 0.875,
        permanent_dataset_count: 29,
        work_dataset_count: 124,
        step_census: BTreeMap::from([("DATA".to_string(), 89), ("PROC SQL".to_string(), 31)]),
    }
}

fn audit_result() -> AuditResult {
    AuditResult {
        schema_version: SCHEMA_VERSION.to_string(),
        klew_version: "0.1.0".to_string(),
        generated_at: 1_700_000_000,
        duration_ms: 1_842,
        platform: "linux x86_64".to_string(),
        project: ProjectMeta {
            root: "study".to_string(),
            name: "study".to_string(),
            file_count: 42,
            scanned_at: 1_700_000_000,
            code_identity: "3f2a9c1d5e7b0846".to_string(),
            hash_algorithm: "fnv1a-64".to_string(),
        },
        deliverables: vec![klew_model::Deliverable {
            steps: vec![klew_model::ChainStep {
                inputs: vec![klew_model::EntityId(2)],
                program: klew_model::EntityId(1),
                output: klew_model::EntityId(3),
                broken: None,
            }],
            output: EntityId(2),
            programs: vec![EntityId(1)],
            chain: vec![
                klew_model::ChainLink {
                    stage: Some(klew_model::DataStage::Analysis),
                    entity: EntityId(3),
                    via_program: EntityId(1),
                    depth: 1,
                },
                klew_model::ChainLink {
                    stage: Some(klew_model::DataStage::Analysis),
                    entity: EntityId(4),
                    via_program: EntityId(1),
                    depth: 2,
                },
            ],
            worst_resolution: Resolution::Unresolvable {
                raw_text: "&evtsrc".to_string(),
                reason: UnresolvableReason::CallSymput,
            },
            traceable: false,
            break_point: Some(span()),
        }],
        qc_coverage: vec![klew_model::QcCoverage {
            dataset: EntityId(2),
            qc_programs: vec![EntityId(5)],
        }],
        impact: vec![klew_model::Impact {
            entity: EntityId(2),
            downstream_programs: vec![EntityId(1)],
            downstream_outputs: vec![EntityId(6)],
            downstream_datasets: vec![EntityId(7)],
        }],
        run_order: klew_model::RunOrder {
            bands: vec![klew_model::RunBand {
                title: "Step 1".to_string(),
                role: Some(klew_model::ProgramRole::Production),
                step: Some(1),
                programs: vec![klew_model::EntityId(1)],
            }],
            waves: vec![vec![EntityId(1)], vec![EntityId(2)]],
            undetermined: vec![EntityId(3)],
        },
        files: vec![FileEntry {
            id: FileId(3),
            path: "adam/adsl.sas".to_string(),
            content_hash: "a1b2c3d4e5f60718".to_string(),
            source: Some("data adam.adsl;\n   set sdtm.dm;\nrun;\n".to_string()),
        }],
        entities: vec![Entity {
            id: EntityId(1),
            kind: EntityKind::Program,
            name: "ADSL".to_string(),
            raw_name: "adsl.sas".to_string(),
            resolution: Resolution::Literal,
            defined_at: Some(span()),
            is_external: false,
            is_synthetic: false,
            role: Some(ProgramRole::Production),
            params: Vec::new(),
            value_count: None,
            stage: None,
            metrics: Some(entity_metrics()),
        }],
        edges: vec![Edge {
            from: EntityId(1),
            to: EntityId(2),
            kind: EdgeKind::Writes,
            at: span(),
            resolution: Resolution::Literal,
            context: Some(StepContext {
                step_kind: StepKind::DataStep,
                step_span: span(),
                via_macro: None,
            }),
        }],
        findings: vec![finding()],
        metrics: project_metrics(),
        checks: vec![klew_model::CheckSummary {
            name: "Shared code that nothing calls".to_string(),
            looks_for: "Macros defined here and never used".to_string(),
            rule: RuleId::new("DUP001"),
            family: "DUP".to_string(),
            category: FindingCategory::Maintainability,
            severity: Severity::Medium,
            instances: 4,
            ran: true,
            skipped_because: None,
            unmatched_ignores: Vec::new(),
        }],
        // Populated, not empty. These five fields carried eight types that
        // no roundtrip test named — RunArtifact, ArtifactKind, LogSummary,
        // LogEntry, LogLevel, CloneGroup, Comparison, Independence — and
        // every one is written into audit.json on each run and read back by
        // the viewer. This crate's stated contract is a round-trip on every
        // type, and an empty vec exercises the field without exercising
        // anything that goes in it.
        logs: vec![klew_model::LogSummary {
            path: "logs/13_adam_adlb.log".to_string(),
            program: Some("programs/13_adam_adlb.sas".to_string()),
            errors: 2,
            warnings: 1,
            notes: 4,
            entries: vec![klew_model::LogEntry {
                level: klew_model::LogLevel::Error,
                line: 118,
                what: "a variable was read before it was set".to_string(),
                text: "NOTE: Variable BTOXGRL is uninitialized.".to_string(),
            }],
            unreadable: false,
            modified: Some(1_718_000_000),
        }],
        artifacts: vec![klew_model::RunArtifact {
            path: "output/t_14_1_01_disp.rtf".to_string(),
            kind: klew_model::ArtifactKind::Output,
            program: Some("programs/tlf/t_14_1_01_disp.sas".to_string()),
            bytes: 4096,
            modified: Some(1_718_000_000),
        }],
        clones: vec![klew_model::CloneGroup {
            id: 1,
            occurrences: vec![span(), span()],
            lines: 23,
        }],
        comparisons: vec![klew_model::Comparison {
            program: EntityId(2),
            base: "ADAM.ADLB".to_string(),
            compare: "QC.ADLB".to_string(),
            options: vec![
                "criterion=0.00001".to_string(),
                "method=relative".to_string(),
            ],
            exact: false,
            id_variables: vec!["USUBJID".to_string(), "PARAMCD".to_string()],
            narrowed: vec!["base keep=AVAL".to_string()],
            unfair_because: vec![
                "criterion".to_string(),
                "method".to_string(),
                "id".to_string(),
                "var".to_string(),
                "no listall".to_string(),
            ],
            at: span(),
        }],
        independence: vec![klew_model::Independence {
            qc_program: EntityId(2),
            production_program: EntityId(1),
            similarity: 0.83,
        }],
        reviews_unmatched: vec![klew_model::ReviewEntry {
            key: "RISK001|adhoc/dsur.sas|11 other places depend on the dataset ADAM.ADAE"
                .to_string(),
            review: klew_model::Review {
                status: klew_model::ReviewStatus::Closed,
                reason: "The fan-in is the design.".to_string(),
                who: "A. Lead".to_string(),
                date: "2026-07-01".to_string(),
            },
        }],
        diagnostics: vec![ParseDiagnostic {
            file: FileId(3),
            span: Some(span()),
            kind: DiagnosticKind::UnknownConstruct,
            message: "PROC UNKNOWN: name recorded, nothing extracted".to_string(),
        }],
        config: ConfigSnapshot {
            risk_weights: BTreeMap::from([("complexity".to_string(), 0.25)]),
            thresholds: BTreeMap::from([("duplication_min_tokens".to_string(), 80.0)]),
            disabled_rules: vec!["DOC003".to_string()],
            severity_overrides: BTreeMap::from([("DUP001".to_string(), Severity::High)]),
            rule_ignores: BTreeMap::from([("RISK001".to_string(), vec!["ADAM.ADSL".to_string()])]),
            no_snippets: false,
            scan: "everything".to_string(),
        },
    }
}
