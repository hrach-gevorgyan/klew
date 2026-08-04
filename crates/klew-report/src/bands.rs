//! Cutting the run order into bands a person would recognise.
//!
//! `program_run_order` answers "what has no dependency on what". That is a
//! question about the graph, and the answer is correct. It is not the question
//! a study lead asks, which is "what happens, in what order" — and to that, a
//! first wave holding the setup file, eleven macro libraries, the driver and
//! six analysis programs is not an answer. Those things happen at completely
//! different points in a run and share a wave only because none of them reads
//! a dataset another writes.
//!
//! Bands are cut by role first and ordered by dependency second.

use std::collections::{BTreeMap, BTreeSet};

use klew_model::{EntityId, ProgramRole, RunBand};

/// Builds the bands from the dependency waves and the roles.
///
/// `waves` comes from the graph; `roles` from the classifier. A program with no
/// role lands among the production steps, which is where an unclassified
/// analysis program belongs and is the least misleading default: it keeps its
/// dependency position rather than being filed under a heading Klew guessed.
pub fn bands(
    waves: &[Vec<EntityId>],
    roles: &BTreeMap<EntityId, ProgramRole>,
    undetermined: &[EntityId],
) -> Vec<RunBand> {
    let mut out = Vec::new();

    let role_of = |id: &EntityId| roles.get(id).copied();
    let in_role = |wanted: &[ProgramRole]| -> Vec<EntityId> {
        let mut found: Vec<EntityId> = waves
            .iter()
            .flatten()
            .copied()
            .filter(|id| role_of(id).is_some_and(|r| wanted.contains(&r)))
            .collect();
        found.sort();
        found
    };

    // --- before anything runs -------------------------------------------
    let setup = in_role(&[ProgramRole::Setup, ProgramRole::MacroLibrary]);
    if !setup.is_empty() {
        out.push(RunBand {
            title: "First, the setup and shared code".to_string(),
            role: None,
            step: None,
            programs: setup.clone(),
        });
    }

    // --- the production steps, in dependency order ----------------------
    //
    // Only these are numbered. A step number means "this had to wait for the
    // one before it", and putting a QC program or the driver in the sequence
    // makes the number mean something else in the same list.
    let banded: BTreeSet<EntityId> = setup.iter().copied().collect();
    let mut step = 0;

    for wave in waves {
        let mut programs: Vec<EntityId> = wave
            .iter()
            .copied()
            .filter(|id| !banded.contains(id))
            .filter(|id| {
                matches!(
                    role_of(id),
                    None | Some(ProgramRole::Production) | Some(ProgramRole::Unclassified)
                )
            })
            .collect();
        if programs.is_empty() {
            continue;
        }
        programs.sort();
        step += 1;
        out.push(RunBand {
            title: format!("Step {step}"),
            role: Some(ProgramRole::Production),
            step: Some(step),
            programs,
        });
    }

    // --- everything that follows the data being built --------------------
    for (title, wanted) in [
        (
            "Then, produce the tables, listings and figures",
            vec![ProgramRole::Output],
        ),
        ("And run the independent checks", vec![ProgramRole::QC]),
        ("Run by", vec![ProgramRole::Driver]),
    ] {
        let programs = in_role(&wanted);
        if programs.is_empty() {
            continue;
        }
        out.push(RunBand {
            title: title.to_string(),
            role: wanted.first().copied(),
            step: None,
            programs,
        });
    }

    // --- what is in the folder and not in the run ------------------------
    let adhoc = in_role(&[ProgramRole::Adhoc]);
    if !adhoc.is_empty() {
        out.push(RunBand {
            title: "Not part of the run".to_string(),
            role: Some(ProgramRole::Adhoc),
            step: None,
            programs: adhoc,
        });
    }

    // --- and what is in the run at a place Klew cannot work out ----------
    //
    // Kept separate from the band above, and the separation is the point. A
    // program caught in a dependency cycle *is* part of the run — the driver
    // calls it — and Klew simply cannot say when. Filing it under "not part of
    // the run" would be a confident wrong answer where an honest blank is
    // available, which is the failure mode this project cares most about.
    let mut cycled: Vec<EntityId> = undetermined.to_vec();
    cycled.sort();
    cycled.dedup();
    if !cycled.is_empty() {
        out.push(RunBand {
            title: "Order could not be worked out".to_string(),
            role: None,
            step: None,
            programs: cycled,
        });
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(n: u32) -> EntityId {
        EntityId(n)
    }

    fn roles(pairs: &[(u32, ProgramRole)]) -> BTreeMap<EntityId, ProgramRole> {
        pairs.iter().map(|(n, r)| (id(*n), *r)).collect()
    }

    #[test]
    fn setup_and_shared_code_leave_the_numbered_steps() {
        // The defect this exists for: setup, a macro library, the driver and a
        // production program all landed in wave 1 because none of them reads a
        // dataset another writes.
        let waves = vec![vec![id(1), id(2), id(3), id(4)], vec![id(5)]];
        let roles = roles(&[
            (1, ProgramRole::Setup),
            (2, ProgramRole::MacroLibrary),
            (3, ProgramRole::Driver),
            (4, ProgramRole::Production),
            (5, ProgramRole::Production),
        ]);

        let bands = bands(&waves, &roles, &[]);
        let titles: Vec<&str> = bands.iter().map(|b| b.title.as_str()).collect();

        assert_eq!(
            titles,
            vec![
                "First, the setup and shared code",
                "Step 1",
                "Step 2",
                "Run by"
            ]
        );
        assert_eq!(bands[0].programs, vec![id(1), id(2)]);
        assert_eq!(bands[1].programs, vec![id(4)], "step 1 is production only");
        assert_eq!(bands[3].programs, vec![id(3)], "the driver runs the rest");
    }

    #[test]
    fn steps_are_numbered_from_one_after_the_setup_is_removed() {
        // Wave 1 held nothing but setup, so the first *step* is what was wave
        // 2. Numbering the bands from the wave index would start at 2 and
        // read as though a step were missing.
        let waves = vec![vec![id(1)], vec![id(2)], vec![id(3)]];
        let roles = roles(&[
            (1, ProgramRole::Setup),
            (2, ProgramRole::Production),
            (3, ProgramRole::Production),
        ]);

        let bands = bands(&waves, &roles, &[]);
        let steps: Vec<Option<u32>> = bands.iter().map(|b| b.step).collect();
        assert_eq!(steps, vec![None, Some(1), Some(2)]);
    }

    #[test]
    fn only_production_steps_carry_a_number() {
        // A step number means "this had to wait for the one before it". A QC
        // program numbered in the same sequence makes the number mean two
        // different things in one list.
        let waves = vec![vec![id(1)], vec![id(2)], vec![id(3)]];
        let roles = roles(&[
            (1, ProgramRole::Production),
            (2, ProgramRole::Output),
            (3, ProgramRole::QC),
        ]);

        let bands = bands(&waves, &roles, &[]);
        for band in &bands {
            if band.step.is_some() {
                assert_eq!(band.role, Some(ProgramRole::Production));
            }
        }
        assert_eq!(bands.iter().filter(|b| b.step.is_some()).count(), 1);
    }

    #[test]
    fn an_unclassified_program_keeps_its_dependency_position() {
        // The honest default. Klew could not say what it is, so it stays where
        // the data says it goes rather than being filed under a guess.
        let waves = vec![vec![id(1)], vec![id(2)]];
        let roles = roles(&[(1, ProgramRole::Production)]);

        let bands = bands(&waves, &roles, &[]);
        assert_eq!(bands[1].programs, vec![id(2)]);
        assert_eq!(bands[1].step, Some(2));
    }

    #[test]
    fn a_program_in_a_cycle_is_not_called_leftover() {
        // These are two different states and putting them under one heading
        // was a confident wrong answer. An ad-hoc program is not in the run;
        // a program caught in a dependency cycle *is* — the driver calls it —
        // and Klew simply cannot say when.
        let waves = vec![vec![id(1), id(2)]];
        let roles = roles(&[(1, ProgramRole::Production), (2, ProgramRole::Adhoc)]);

        let bands = bands(&waves, &roles, &[id(9)]);
        let titles: Vec<&str> = bands.iter().map(|b| b.title.as_str()).collect();

        assert_eq!(
            titles,
            vec![
                "Step 1",
                "Not part of the run",
                "Order could not be worked out"
            ]
        );
        assert_eq!(bands[1].programs, vec![id(2)]);
        assert_eq!(bands[2].programs, vec![id(9)]);
        assert!(bands.iter().all(|b| b.step.is_none() || b.step == Some(1)));
    }

    #[test]
    fn a_study_with_no_cycle_gets_no_unplaceable_band() {
        let waves = vec![vec![id(1)]];
        let roles = roles(&[(1, ProgramRole::Production)]);

        let bands = bands(&waves, &roles, &[]);
        assert!(!bands.iter().any(|b| b.title.contains("could not")));
    }

    #[test]
    fn a_band_with_nothing_in_it_is_not_shown() {
        // A study with no QC programs gets no QC heading. An empty band reads
        // as a section somebody forgot to fill in.
        let waves = vec![vec![id(1)]];
        let roles = roles(&[(1, ProgramRole::Production)]);

        let bands = bands(&waves, &roles, &[]);
        assert_eq!(bands.len(), 1);
        assert_eq!(bands[0].title, "Step 1");
    }

    #[test]
    fn every_program_appears_exactly_once() {
        let waves = vec![vec![id(1), id(2), id(3)], vec![id(4), id(5)]];
        let roles = roles(&[
            (1, ProgramRole::Setup),
            (2, ProgramRole::Production),
            (3, ProgramRole::QC),
            (4, ProgramRole::Production),
            (5, ProgramRole::Output),
        ]);

        let bands = bands(&waves, &roles, &[]);
        let mut seen: Vec<EntityId> = bands.iter().flat_map(|b| b.programs.clone()).collect();
        seen.sort();
        assert_eq!(seen, vec![id(1), id(2), id(3), id(4), id(5)]);
    }
}
