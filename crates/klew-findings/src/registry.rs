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
    evaluate_with_checks(context).0
}

/// The findings, and a row for every check in the catalogue — including the
/// ones that found nothing and the ones that did not run.
///
/// Reported so "31 of 47 checks passed" can be taken apart by a reader. A
/// disabled check is neither a pass nor a fail, so `ran` distinguishes it.
pub fn evaluate_with_checks(
    context: &AnalysisContext,
) -> (Vec<Finding>, Vec<klew_model::CheckSummary>) {
    let mut findings: Vec<Finding> = Vec::new();
    let mut checks: Vec<klew_model::CheckSummary> = Vec::new();
    let mut next_id = 0u32;

    for rule in all_rules() {
        let id = rule.id();
        let name = id.as_str().to_ascii_uppercase();

        // Read before anything reports a severity. This lookup used to sit
        // after the disabled and cannot-check returns, so those two paths
        // filed the check under the shipped default — and the checklist,
        // which groups by importance, put it in the wrong band.
        let severity = context
            .severity_overrides
            .get(&name)
            .copied()
            .unwrap_or_else(|| rule.default_severity());

        // A rule the catalog ships disabled stays off unless the user's
        // `disabled` list omits it — an explicit list is their full intent.
        let disabled = context
            .disabled
            .iter()
            .any(|d| d.eq_ignore_ascii_case(&name));
        if disabled || (!rule.enabled_by_default() && !user_enabled(context, &name)) {
            checks.push(klew_model::CheckSummary {
                rule: id.clone(),
                name: rule.name().to_string(),
                looks_for: rule.looks_for().to_string(),
                family: family_of(&name),
                category: rule.category(),
                severity,
                instances: 0,
                ran: false,
                skipped_because: Some("switched off in klew.toml".to_string()),
                unmatched_ignores: Vec::new(),
            });
            continue;
        }

        // The study may not have what the rule needs to look at.
        if let Some(why) = rule.cannot_check(context) {
            checks.push(klew_model::CheckSummary {
                rule: id.clone(),
                name: rule.name().to_string(),
                looks_for: rule.looks_for().to_string(),
                family: family_of(&name),
                category: rule.category(),
                severity,
                instances: 0,
                ran: false,
                skipped_because: Some(why),
                unmatched_ignores: Vec::new(),
            });
            continue;
        }

        let drafts = aggregate(rule.as_ref(), rule.evaluate(context), context);

        /* Suppression, applied once for every rule.
         *
         * Nineteen of the forty-five never called `is_ignored`, so a study's
         * `ignore_entities` list parsed, appeared in the report's own
         * configuration snapshot, and did nothing. Asking each rule to
         * remember is what produced nineteen that did not; asking once here
         * means a new rule cannot forget.
         *
         * The rules that already ask keep asking. Filtering something twice
         * removes it once, and a rule matching on a name the central pass
         * cannot see — an option name, a libref — still needs its own call.
         */
        let (drafts, unmatched) = suppress(drafts, context, &name);

        // Occurrences, not cards. A card standing for sixteen dead macros is
        // sixteen instances of the check, and counting it as one would make
        // the pass rate depend on how the report groups things.
        let occurrences: usize = drafts
            .iter()
            .map(|d| d.instances.len().max(1))
            .sum::<usize>();
        checks.push(klew_model::CheckSummary {
            rule: id.clone(),
            name: rule.name().to_string(),
            looks_for: rule.looks_for().to_string(),
            family: family_of(&name),
            category: rule.category(),
            severity,
            instances: occurrences as u32,
            ran: true,
            skipped_because: None,
            unmatched_ignores: unmatched,
        });

        for draft in drafts {
            findings.push(finalize(
                draft.draft,
                FindingId(next_id),
                id.clone(),
                rule.category(),
                severity,
                rule.kind(),
            ));
            if let Some(last) = findings.last_mut() {
                // Only for a card standing for more than one occurrence: a
                // single finding already says everything in its title.
                if draft.instances.len() > 1 {
                    last.summary = rule.summary(&draft.instances, context);
                }
                last.instances = draft.instances;
            }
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

    checks.sort_by(|a, b| a.rule.as_str().cmp(b.rule.as_str()));
    (findings, checks)
}

/// The family a check is grouped under in the report — the letters before its
/// number. `GPP001` gives `GPP`; `SAFE010` gives `SAFE`.
fn family_of(name: &str) -> String {
    name.trim_end_matches(|c: char| c.is_ascii_digit())
        .to_string()
}

/// A draft with the occurrences it stands for.
struct Aggregated {
    draft: crate::rule::Draft,
    instances: Vec<klew_model::FindingInstance>,
}

/// Collapses a rule's drafts into cards, per its [`Aggregation`].
///
/// Done here rather than in each rule so the shape is consistent and a rule
/// author cannot get it subtly different.
///
/// The merged card keeps the first draft's detail and remedy, which is only
/// sound because an aggregating rule writes those generically — anything that
/// varies between occurrences belongs on the instance label. That was not true
/// once, and every aggregated card carried a number from one occurrence
/// asserted of all of them (D035).
fn aggregate(
    rule: &dyn Rule,
    drafts: Vec<crate::rule::Draft>,
    context: &AnalysisContext,
) -> Vec<Aggregated> {
    use crate::rule::Aggregation;

    let scope = rule.aggregation();
    if scope == Aggregation::None || drafts.len() < 2 {
        return drafts
            .into_iter()
            .map(|draft| Aggregated {
                draft,
                instances: Vec::new(),
            })
            .collect();
    }

    // Group key, and the order groups come out in. `BTreeMap` rather than a
    // hash: this decides the order of the report (D021).
    let mut groups: std::collections::BTreeMap<String, Vec<crate::rule::Draft>> =
        std::collections::BTreeMap::new();

    for draft in drafts {
        let key = match scope {
            Aggregation::PerFile => draft
                .locations
                .first()
                .map(|span| context.file_path(span.file).to_string())
                .unwrap_or_default(),
            _ => String::new(),
        };
        groups.entry(key).or_default().push(draft);
    }

    groups
        .into_iter()
        .map(|(key, members)| merge(rule, key, members, context, scope))
        .collect()
}

fn merge(
    rule: &dyn Rule,
    key: String,
    mut members: Vec<crate::rule::Draft>,
    context: &AnalysisContext,
    scope: crate::rule::Aggregation,
) -> Aggregated {
    use crate::rule::Aggregation;

    // Source order within a card, so the rows read down the file.
    members.sort_by_key(|d| {
        d.locations
            .first()
            .map(|s| (s.file.0, s.line_start, s.col_start))
            .unwrap_or_default()
    });

    let count = members.len();
    let thing = rule.thing();

    let instances: Vec<klew_model::FindingInstance> = members
        .iter()
        .filter_map(|d| {
            d.locations.first().map(|at| klew_model::FindingInstance {
                at: *at,
                label: d.instance_label.clone().unwrap_or_else(|| {
                    // No label given: the file and line are the whole story.
                    format!("{}:{}", context.file_path(at.file), at.line_start)
                }),
                // Both belong to the review record, which needs the file table
                // to build a key. The CLI fills them in while assembling.
                key: String::new(),
                review: None,
            })
        })
        .collect();

    let mut first = members.swap_remove(0);

    // A card standing for one occurrence keeps that occurrence's own title,
    // which is more specific than any count could be.
    if count > 1 {
        first.title = match scope {
            Aggregation::PerFile => format!("{count} {thing} in {key}"),
            _ => format!("{count} {thing}"),
        };
    }

    first.locations = instances.iter().map(|i| i.at).collect();

    Aggregated {
        draft: first,
        instances,
    }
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

/// Drops the drafts a study has asked not to see, and reports the entries
/// that matched nothing.
///
/// Matching is on the instance label and on the title, case-insensitively,
/// by containment — a study writes `programs/legacy.sas` or `UNUSED_THING`
/// and means the finding that names it. Exact equality would fail on every
/// rule whose label carries a count or a suffix, which is most of them.
fn suppress(
    drafts: Vec<Aggregated>,
    context: &AnalysisContext,
    rule: &str,
) -> (Vec<Aggregated>, Vec<String>) {
    let Some(names) = context.ignores.get(rule) else {
        return (drafts, Vec::new());
    };
    if names.is_empty() {
        return (drafts, Vec::new());
    }

    let mut used: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    let matches = |text: &str, name: &str| {
        text.to_ascii_lowercase()
            .contains(&name.to_ascii_lowercase())
    };

    let mut kept = Vec::new();
    for mut draft in drafts {
        // An aggregated card: drop the instances named, keep the rest.
        if !draft.instances.is_empty() {
            draft.instances.retain(|instance| {
                match names.iter().find(|name| matches(&instance.label, name)) {
                    Some(name) => {
                        used.insert(name.clone());
                        false
                    }
                    None => true,
                }
            });
            if draft.instances.is_empty() {
                continue;
            }
            kept.push(draft);
            continue;
        }

        match names.iter().find(|name| matches(&draft.draft.title, name)) {
            Some(name) => {
                used.insert(name.clone());
            }
            None => kept.push(draft),
        }
    }

    // Either path counts: the twenty-six rules that filter internally
    // consume an entry before it ever reaches this pass.
    let unmatched = names
        .iter()
        .filter(|name| !used.contains(*name) && !context.ignore_was_used(rule, name))
        .cloned()
        .collect();
    (kept, unmatched)
}
