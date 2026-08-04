//! `klew.toml` loading. Absent config must yield documented defaults; a
//! malformed or misspelled config must fail loudly rather than be ignored.

use std::{fs, path::PathBuf};

use klew_cli::config::{Config, ConfigError};
use klew_model::Severity;

/// Writes `klew.toml` into a unique directory under the target dir and loads
/// the project rooted there.
fn load_with(name: &str, toml: &str) -> Result<Config, ConfigError> {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create fixture dir");
    fs::write(dir.join("klew.toml"), toml).expect("write klew.toml");
    Config::load_from_project(&dir)
}

fn empty_dir(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create fixture dir");
    dir
}

#[test]
fn absent_config_yields_defaults() {
    let dir = empty_dir("cfg_absent");
    let config = Config::load_from_project(&dir).expect("absent klew.toml is not an error");
    assert_eq!(config, Config::default());
}

#[test]
fn default_risk_weights_are_documented_and_sum_to_one() {
    let config = Config::default();
    let names: Vec<&str> = config.risk_weights.keys().map(String::as_str).collect();
    assert_eq!(
        names,
        vec![
            "complexity",
            "documentation",
            "duplication",
            "fan_in",
            "staleness",
            "unresolvable_refs",
        ]
    );
    let sum: f32 = config.risk_weights.values().sum();
    assert!(
        (sum - 1.0).abs() < 1e-6,
        "weights sum to {sum}, expected 1.0"
    );
}

#[test]
fn default_thresholds_match_the_rules_catalog() {
    let config = Config::default();
    for (key, expected) in [
        ("RISK001.fan_in_threshold", 10.0),
        ("RISK002.complexity_threshold", 20.0),
        ("RISK002.comment_ratio_threshold", 0.05),
        ("DUP001.min_tokens", 50.0),
        ("MAINT001.max_params", 10.0),
        ("MAINT002.max_nesting_depth", 5.0),
        ("DOC001.header_lines", 20.0),
    ] {
        assert_eq!(
            config.thresholds.get(key).copied(),
            Some(expected),
            "default for {key}"
        );
    }
}

#[test]
fn nothing_ships_disabled() {
    // A rule that has to be switched off by default was not worth writing.
    assert_eq!(Config::default().disabled_rules, Vec::<String>::new());
}

#[test]
fn user_values_override_defaults_and_leave_the_rest_alone() {
    let config = load_with(
        "cfg_override",
        r#"
[risk.weights]
complexity = 0.50

[rules.DUP001]
min_tokens = 80
"#,
    )
    .expect("valid config");

    assert_eq!(config.risk_weights.get("complexity").copied(), Some(0.50));
    assert_eq!(config.risk_weights.get("fan_in").copied(), Some(0.20));
    assert_eq!(
        config.thresholds.get("DUP001.min_tokens").copied(),
        Some(80.0)
    );
    assert_eq!(
        config.thresholds.get("RISK001.fan_in_threshold").copied(),
        Some(10.0)
    );
}

#[test]
fn disabled_list_replaces_the_default_rather_than_appending() {
    let config = load_with(
        "cfg_disabled",
        r#"
[rules]
disabled = ["DOC003"]
"#,
    )
    .expect("valid config");

    // An explicit list replaces the default outright.
    assert_eq!(config.disabled_rules, vec!["DOC003".to_string()]);
}

#[test]
fn severity_override_parses_case_insensitively() {
    let config = load_with(
        "cfg_severity",
        r#"
[rules.DUP001]
severity_override = "high"

[rules.EFF001]
severity_override = "CRITICAL"
"#,
    )
    .expect("valid config");

    assert_eq!(
        config.severity_overrides.get("DUP001"),
        Some(&Severity::High)
    );
    assert_eq!(
        config.severity_overrides.get("EFF001"),
        Some(&Severity::Critical)
    );
}

#[test]
fn ignore_entities_is_captured_per_rule() {
    let config = load_with(
        "cfg_ignore",
        r#"
[rules.RISK001]
fan_in_threshold = 25
ignore_entities = ["ADAM.ADSL", "WORK.LOOKUP"]
"#,
    )
    .expect("valid config");

    assert_eq!(
        config.rule_ignores.get("RISK001").map(Vec::as_slice),
        Some(["ADAM.ADSL".to_string(), "WORK.LOOKUP".to_string()].as_slice())
    );
    assert_eq!(
        config.thresholds.get("RISK001.fan_in_threshold").copied(),
        Some(25.0)
    );
}

#[test]
fn unknown_risk_weight_is_rejected_not_ignored() {
    // A typo'd weight silently dropped would change every score with no signal.
    let err = load_with(
        "cfg_bad_weight",
        r#"
[risk.weights]
complexty = 0.5
"#,
    )
    .expect_err("unknown weight must be rejected");

    let message = err.to_string();
    assert!(message.contains("complexty"), "message was: {message}");
    assert!(message.contains("complexity"), "message was: {message}");
}

#[test]
fn negative_risk_weight_is_rejected() {
    let err = load_with(
        "cfg_negative_weight",
        r#"
[risk.weights]
complexity = -0.1
"#,
    )
    .expect_err("negative weight must be rejected");
    assert!(err.to_string().contains("complexity"));
}

#[test]
fn unknown_severity_name_is_rejected() {
    let err = load_with(
        "cfg_bad_severity",
        r#"
[rules.DUP001]
severity_override = "urgent"
"#,
    )
    .expect_err("unknown severity must be rejected");

    let message = err.to_string();
    assert!(message.contains("urgent"), "message was: {message}");
}

#[test]
fn malformed_toml_is_rejected_with_the_path_in_the_message() {
    let err = load_with("cfg_malformed", "[rules\ndisabled = ")
        .expect_err("malformed TOML must be rejected");
    assert!(err.to_string().contains("klew.toml"), "{err}");
}

#[test]
fn unknown_top_level_section_is_rejected() {
    let err = load_with(
        "cfg_unknown_section",
        r#"
[risks]
weights = { complexity = 0.5 }
"#,
    )
    .expect_err("unknown section must be rejected");
    assert!(err.to_string().contains("risks"), "{err}");
}

#[test]
fn snapshot_records_effective_values_including_untouched_defaults() {
    let config = load_with(
        "cfg_snapshot",
        r#"
[rules]
disabled = ["DOC003"]

[rules.DUP001]
min_tokens = 80
severity_override = "high"
"#,
    )
    .expect("valid config");

    let snapshot = config.to_snapshot(true);

    assert_eq!(
        snapshot.thresholds.get("DUP001.min_tokens").copied(),
        Some(80.0)
    );
    assert_eq!(
        snapshot
            .thresholds
            .get("MAINT002.max_nesting_depth")
            .copied(),
        Some(5.0),
        "a default the user never mentioned must still be recorded"
    );
    assert_eq!(snapshot.disabled_rules, vec!["DOC003".to_string()]);
    assert_eq!(
        snapshot.severity_overrides.get("DUP001"),
        Some(&Severity::High)
    );
    assert!(snapshot.no_snippets);
}

#[test]
fn shipped_example_config_parses_and_equals_the_defaults() {
    // klew.toml.example is the documentation of the defaults; if it drifts from
    // the code, the documented defaults are a lie.
    let example = fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join("klew.toml.example"),
    )
    .expect("read klew.toml.example");

    let config = load_with("cfg_example", &example).expect("example config parses");
    assert_eq!(config, Config::default());
}

#[test]
fn metrics_config_comes_from_the_file_not_from_constants() {
    // D009: the weights that produced a score must be the ones the user set,
    // and must be visible in the report afterwards.
    let config = load_with(
        "cfg_metrics",
        r#"
[risk.weights]
complexity = 0.50

[rules.DUP001]
min_tokens = 80

[rules.RISK002]
complexity_threshold = 30
"#,
    )
    .expect("valid config");

    let metrics = config.metrics_config(1_700_000_000);

    assert_eq!(metrics.weights.get("complexity").copied(), Some(0.50));
    assert_eq!(metrics.duplication_min_tokens, 80);
    assert_eq!(metrics.thresholds.complexity, 30.0);
    assert_eq!(
        metrics.thresholds.fan_in, 10.0,
        "untouched thresholds keep their documented default"
    );
    assert_eq!(metrics.now, 1_700_000_000);
}

#[test]
fn the_risk_scaling_thresholds_have_documented_defaults() {
    let metrics = Config::default().metrics_config(0);
    assert_eq!(metrics.thresholds.staleness_days, 365.0);
    assert_eq!(metrics.thresholds.unresolvable_refs, 5.0);
}

#[test]
fn a_log_pattern_can_be_switched_off_by_either_name() {
    let config = load_with(
        "cfg_log_ignore",
        "[logs]
ignore = [\"has 0 observations\", \"a variable was read before it was set\"]
",
    )
    .expect("loads");
    assert_eq!(config.log_ignores.len(), 2);
}

#[test]
fn a_misspelled_log_pattern_stops_the_run() {
    // The worst kind of silent failure: the team believes they switched a
    // pattern off, and it keeps appearing in every report with nothing saying
    // the line did nothing.
    let error = load_with(
        "cfg_log_typo",
        "[logs]
ignore = [\"has 0 observation\"]
",
    )
    .expect_err("a typo is not a no-op");

    let text = error.to_string();
    assert!(text.contains("has 0 observation"), "{text}");
    assert!(text.contains("[logs] ignore"), "{text}");
}
