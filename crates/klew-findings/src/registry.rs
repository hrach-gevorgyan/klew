//! The rule registry: the one place ids, severities and configuration are
//! applied, so no individual rule can get numbering or suppression wrong.

use klew_model::{Finding, FindingId, Severity};

use crate::{
    context::AnalysisContext,
    rule::{finalize, Rule},
    rules,
};

/// Every rule Klew ships, in catalog order.
pub fn all_rules() -> Vec<Box<dyn Rule>> {
    rules::all()
}

/// Runs the enabled rules and returns findings, ordered most severe first and
/// then by rule id so the output is stable between runs.
pub fn evaluate(context: &AnalysisContext) -> Vec<Finding> {
    let mut findings: Vec<Finding> = Vec::new();
    let mut next_id = 0u32;

    for rule in all_rules() {
        let id = rule.id();
        let name = id.as_str().to_ascii_uppercase();

        // A rule the catalog ships disabled stays off unless the user's
        // `disabled` list omits it — an explicit list is their full intent.
        let disabled = context
            .disabled
            .iter()
            .any(|d| d.eq_ignore_ascii_case(&name));
        if disabled || (!rule.enabled_by_default() && !user_enabled(context, &name)) {
            continue;
        }

        let severity = context
            .severity_overrides
            .get(&name)
            .copied()
            .unwrap_or_else(|| rule.default_severity());

        for draft in rule.evaluate(context) {
            findings.push(finalize(
                draft,
                FindingId(next_id),
                id.clone(),
                rule.category(),
                severity,
                rule.kind(),
            ));
            next_id += 1;
        }
    }

    // Problems before limitations regardless of severity: a High-severity
    // "could not follow this name" must never outrank a Medium "this path
    // will break on another machine" in the list a programmer reads first.
    findings.sort_by(|a, b| {
        a.kind
            .cmp(&b.kind)
            .then_with(|| b.severity.cmp(&a.severity))
            .then_with(|| a.rule.as_str().cmp(b.rule.as_str()))
            .then_with(|| a.id.0.cmp(&b.id.0))
    });

    // Renumber after sorting so ids read in the order the report shows them.
    for (index, finding) in findings.iter_mut().enumerate() {
        finding.id = FindingId(index as u32);
    }

    findings
}

/// A rule that ships disabled is on only if the user's config mentions it —
/// by giving it a threshold, a severity override, or an explicit list that
/// leaves it out of `disabled`.
fn user_enabled(context: &AnalysisContext, name: &str) -> bool {
    context.severity_overrides.contains_key(name)
        || context.ignores.contains_key(name)
        || context
            .thresholds
            .0
            .keys()
            .any(|key| key.to_ascii_uppercase().starts_with(&format!("{name}.")))
}

/// Total estimated remediation cost, where rules produced one.
pub fn total_cost_hours(findings: &[Finding]) -> Option<f32> {
    let total: f32 = findings.iter().filter_map(|f| f.estimated_cost_hours).sum();
    (total > 0.0).then_some(total)
}

/// Counts by severity, for the project summary.
pub fn count_by_severity(findings: &[Finding]) -> std::collections::BTreeMap<Severity, u32> {
    let mut counts = std::collections::BTreeMap::new();
    for finding in findings {
        *counts.entry(finding.severity).or_insert(0) += 1;
    }
    counts
}

pub fn count_by_category(
    findings: &[Finding],
) -> std::collections::BTreeMap<klew_model::FindingCategory, u32> {
    let mut counts = std::collections::BTreeMap::new();
    for finding in findings {
        *counts.entry(finding.category).or_insert(0) += 1;
    }
    counts
}
