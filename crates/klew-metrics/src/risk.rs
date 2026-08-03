//! The composite risk score.
//!
//! `DECISIONS.md` D009: a single opaque number shown to a lead will be
//! challenged, and correctly so. Every score here carries its inputs, its
//! normalization and its weights, and the breakdown is never omitted.
//!
//! One consequence worth stating: when a component cannot be measured — no
//! file mtime, so no staleness — it is reported with **weight zero** and the
//! remaining weights are renormalized. Reporting it as zero risk at full
//! weight would say "this file is fresh", which is a claim, not a measurement.

use std::collections::BTreeMap;

use klew_model::{RiskComponent, RiskScore};

/// What the score is computed from, per entity.
#[derive(Debug, Clone, Copy, Default)]
pub struct RiskInputs {
    pub complexity: u32,
    pub fan_in: u32,
    pub comment_ratio: f32,
    /// Share of this entity's tokens inside a clone group, 0.0–1.0.
    pub duplicated_ratio: f32,
    pub unresolvable_refs: u32,
    /// `None` where the file's age could not be determined at all.
    pub age_days: Option<f32>,
}

/// Where each component reaches full risk. Loaded from `klew.toml`; the
/// defaults are Klew's published starting point, not a validated model.
#[derive(Debug, Clone, Copy)]
pub struct RiskThresholds {
    pub complexity: f32,
    pub fan_in: f32,
    /// Comment ratio at or above which documentation risk is zero.
    pub comment_ratio: f32,
    /// Unresolvable references at which that component reaches full risk.
    pub unresolvable_refs: f32,
    pub staleness_days: f32,
}

impl Default for RiskThresholds {
    fn default() -> Self {
        RiskThresholds {
            complexity: 20.0,
            fan_in: 10.0,
            comment_ratio: 0.05,
            unresolvable_refs: 5.0,
            staleness_days: 365.0,
        }
    }
}

/// Component name to weight, as configured.
pub type RiskWeights = BTreeMap<String, f32>;

/// Computes the score and its full breakdown.
///
/// `total` is 0–100. Components are always present, in a stable order, even
/// when their weight is zero.
pub fn score(inputs: &RiskInputs, weights: &RiskWeights, thresholds: &RiskThresholds) -> RiskScore {
    let weight_of = |name: &str| weights.get(name).copied().unwrap_or(0.0).max(0.0);

    // (name, raw value, normalized 0..1, measurable)
    let measured: Vec<(&str, f32, f32, bool)> = vec![
        (
            "complexity",
            inputs.complexity as f32,
            ratio(inputs.complexity as f32, thresholds.complexity),
            true,
        ),
        (
            "fan_in",
            inputs.fan_in as f32,
            ratio(inputs.fan_in as f32, thresholds.fan_in),
            true,
        ),
        (
            // Inverted: thin documentation is what carries risk.
            "documentation",
            inputs.comment_ratio,
            1.0 - ratio(inputs.comment_ratio, thresholds.comment_ratio),
            true,
        ),
        (
            "duplication",
            inputs.duplicated_ratio,
            inputs.duplicated_ratio.clamp(0.0, 1.0),
            true,
        ),
        (
            "unresolvable_refs",
            inputs.unresolvable_refs as f32,
            ratio(
                inputs.unresolvable_refs as f32,
                thresholds.unresolvable_refs,
            ),
            true,
        ),
        (
            "staleness",
            inputs.age_days.unwrap_or(0.0),
            inputs
                .age_days
                .map(|days| ratio(days, thresholds.staleness_days))
                .unwrap_or(0.0),
            inputs.age_days.is_some(),
        ),
    ];

    // Renormalize over what could actually be measured, so a study with no
    // file dates does not score uniformly lower than one with them.
    let measurable_weight: f32 = measured
        .iter()
        .filter(|(_, _, _, measurable)| *measurable)
        .map(|(name, _, _, _)| weight_of(name))
        .sum();

    let scale = if measurable_weight > 0.0 {
        1.0 / measurable_weight
    } else {
        0.0
    };

    let mut components = Vec::with_capacity(measured.len());
    let mut total = 0.0f32;

    for (name, raw_value, normalized, measurable) in measured {
        let weight = if measurable {
            weight_of(name) * scale
        } else {
            0.0
        };
        let contribution = weight * normalized * 100.0;
        total += contribution;

        components.push(RiskComponent {
            name: name.to_string(),
            raw_value,
            normalized,
            weight,
            contribution,
        });
    }

    RiskScore {
        total: total.clamp(0.0, 100.0),
        components,
    }
}

/// Linear up to the threshold, flat above it. A program twice as complex as
/// the threshold is not twice as risky as one at it — both are past the point
/// where the number stops discriminating.
fn ratio(value: f32, threshold: f32) -> f32 {
    if threshold <= 0.0 {
        return 0.0;
    }
    (value / threshold).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn weights() -> RiskWeights {
        // The shipped defaults, which sum to 1.0.
        BTreeMap::from([
            ("complexity".to_string(), 0.25),
            ("fan_in".to_string(), 0.20),
            ("unresolvable_refs".to_string(), 0.20),
            ("documentation".to_string(), 0.15),
            ("duplication".to_string(), 0.10),
            ("staleness".to_string(), 0.10),
        ])
    }

    #[test]
    fn a_clean_entity_scores_zero_and_still_shows_its_working() {
        let inputs = RiskInputs {
            complexity: 0,
            fan_in: 0,
            comment_ratio: 0.5,
            duplicated_ratio: 0.0,
            unresolvable_refs: 0,
            age_days: Some(0.0),
        };
        let score = score(&inputs, &weights(), &RiskThresholds::default());

        assert_eq!(score.total, 0.0);
        assert_eq!(score.components.len(), 6, "D009: never an empty breakdown");
    }

    #[test]
    fn everything_at_or_past_threshold_scores_one_hundred() {
        let inputs = RiskInputs {
            complexity: 40,
            fan_in: 20,
            comment_ratio: 0.0,
            duplicated_ratio: 1.0,
            unresolvable_refs: 10,
            age_days: Some(1000.0),
        };
        let score = score(&inputs, &weights(), &RiskThresholds::default());
        assert!((score.total - 100.0).abs() < 0.01, "got {}", score.total);
    }

    #[test]
    fn a_component_is_weight_times_normalized_times_one_hundred() {
        // complexity 10 of 20 = 0.5 normalized, weight 0.25 -> 12.5
        // everything else zero risk.
        let inputs = RiskInputs {
            complexity: 10,
            fan_in: 0,
            comment_ratio: 1.0,
            duplicated_ratio: 0.0,
            unresolvable_refs: 0,
            age_days: Some(0.0),
        };
        let score = score(&inputs, &weights(), &RiskThresholds::default());

        let complexity = score
            .components
            .iter()
            .find(|c| c.name == "complexity")
            .expect("component present");

        assert_eq!(complexity.raw_value, 10.0);
        assert_eq!(complexity.normalized, 0.5);
        assert_eq!(complexity.weight, 0.25);
        assert!((complexity.contribution - 12.5).abs() < 0.001);
        assert!((score.total - 12.5).abs() < 0.01);
    }

    #[test]
    fn thin_documentation_is_the_risk_not_thick() {
        let thick = RiskInputs {
            comment_ratio: 0.30,
            age_days: Some(0.0),
            ..RiskInputs::default()
        };
        let thin = RiskInputs {
            comment_ratio: 0.0,
            age_days: Some(0.0),
            ..RiskInputs::default()
        };

        let documentation = |inputs: &RiskInputs| {
            score(inputs, &weights(), &RiskThresholds::default())
                .components
                .iter()
                .find(|c| c.name == "documentation")
                .map(|c| c.contribution)
                .unwrap_or_default()
        };

        assert_eq!(documentation(&thick), 0.0);
        assert!((documentation(&thin) - 15.0).abs() < 0.001);
    }

    #[test]
    fn an_unmeasurable_component_has_zero_weight_not_zero_risk() {
        // No mtime. Staleness must not silently read as "fresh", and the
        // remaining components must be renormalized so the score is still
        // comparable with a file that had a date.
        let with_date = RiskInputs {
            complexity: 20,
            age_days: Some(0.0),
            comment_ratio: 1.0,
            ..RiskInputs::default()
        };
        let without = RiskInputs {
            age_days: None,
            ..with_date
        };

        let scored = score(&without, &weights(), &RiskThresholds::default());
        let staleness = scored
            .components
            .iter()
            .find(|c| c.name == "staleness")
            .expect("still reported");

        assert_eq!(staleness.weight, 0.0, "not counted");
        assert_eq!(staleness.contribution, 0.0);

        // Complexity is maxed in both. With staleness dropped, its weight
        // rises from 0.25 to 0.25/0.9, so the score goes up rather than down.
        let complexity = scored
            .components
            .iter()
            .find(|c| c.name == "complexity")
            .expect("present");
        assert!(
            (complexity.weight - 0.25 / 0.9).abs() < 0.001,
            "weight was {}",
            complexity.weight
        );

        let dated = score(&with_date, &weights(), &RiskThresholds::default());
        assert!(
            scored.total > dated.total,
            "dropping an unmeasurable component must not deflate the score: \
             {} vs {}",
            scored.total,
            dated.total
        );
    }

    #[test]
    fn all_components_appear_even_with_no_weights_configured() {
        let scored = score(
            &RiskInputs::default(),
            &RiskWeights::new(),
            &RiskThresholds::default(),
        );
        assert_eq!(scored.components.len(), 6);
        assert_eq!(scored.total, 0.0);
    }

    #[test]
    fn a_zero_threshold_does_not_divide_by_zero() {
        let thresholds = RiskThresholds {
            complexity: 0.0,
            ..RiskThresholds::default()
        };
        let inputs = RiskInputs {
            complexity: 50,
            age_days: Some(0.0),
            comment_ratio: 1.0,
            ..RiskInputs::default()
        };
        let scored = score(&inputs, &weights(), &thresholds);
        assert!(scored.total.is_finite());
    }
}
