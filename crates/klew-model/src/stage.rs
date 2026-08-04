//! Where a dataset sits on the road from collection to result.
//!
//! Every clinical study is built in the same four stages, and the industry
//! names them the same way everywhere: data is collected, standardised to
//! SDTM, derived into ADaM, and reported. That vocabulary is the one thing a
//! study lead, a statistician and a regulator all already share, so it is what
//! a lineage picture should be drawn in.
//!
//! It is also what turns a chain of thirteen datasets into something readable.
//! Thirteen nodes is a graph dump; `ADAE ← SDTM.AE ← RAW.AE` is a sentence.

use serde::{Deserialize, Serialize};

/// A stage in the study's build.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum DataStage {
    /// What came in: CRF extracts, lab transfers, randomisation, dictionaries.
    Collected,
    /// SDTM.
    Standardised,
    /// ADaM.
    Analysis,
    /// A table, listing, figure or transfer.
    Result,
}

impl DataStage {
    /// The words to put on screen. Not "SDTM" alone — a PM reads
    /// "standardised data", and a programmer still recognises it.
    pub fn label(self) -> &'static str {
        match self {
            DataStage::Collected => "collected data",
            DataStage::Standardised => "standardised data",
            DataStage::Analysis => "analysis data",
            DataStage::Result => "results",
        }
    }

    /// The stage a library name implies, or `None` where Klew has no basis for
    /// an opinion.
    ///
    /// `None` is a real answer and stays that way. A study with a library
    /// called `derived` or `final` gets no stage for it rather than the
    /// closest guess, because a lineage picture that files a dataset under the
    /// wrong stage is worse than one that leaves it unplaced — the first is
    /// read as fact, the second as a gap.
    ///
    /// `WORK` is deliberately absent. Scratch space is not a stage; it is
    /// already skipped when the chain is built.
    pub fn from_library(libref: &str) -> Option<DataStage> {
        let libref = libref.split('.').next().unwrap_or(libref);
        match libref.to_ascii_uppercase().as_str() {
            "RAW" | "SRC" | "SOURCE" | "CRF" | "EXT" | "EXTERNAL" | "DICT" | "REF" | "META" => {
                Some(DataStage::Collected)
            }
            "SDTM" | "SDTMV" | "TAB" | "TABULATION" => Some(DataStage::Standardised),
            "ADAM" | "ADAMV" | "ANAL" | "ANALYSIS" => Some(DataStage::Analysis),
            "TFL" | "TLF" | "OUT" | "OUTPUT" => Some(DataStage::Result),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_standard_libraries_map_to_the_standard_stages() {
        assert_eq!(
            DataStage::from_library("RAW.DEMOG"),
            Some(DataStage::Collected)
        );
        assert_eq!(
            DataStage::from_library("SDTM.AE"),
            Some(DataStage::Standardised)
        );
        assert_eq!(
            DataStage::from_library("ADAM.ADSL"),
            Some(DataStage::Analysis)
        );
        assert_eq!(DataStage::from_library("adam"), Some(DataStage::Analysis));
    }

    #[test]
    fn the_reference_libraries_count_as_collected() {
        // A MedDRA extract and a lab-range lookup are inputs to the study in
        // exactly the way raw data is: they came from outside, nothing here
        // builds them, and a result depends on their version.
        assert_eq!(
            DataStage::from_library("DICT.MEDDRA_PT"),
            Some(DataStage::Collected)
        );
        assert_eq!(
            DataStage::from_library("REF.LAB_RANGES"),
            Some(DataStage::Collected)
        );
    }

    #[test]
    fn an_unrecognised_library_gets_no_stage_rather_than_the_nearest_one() {
        // The honest blank. A picture that files a dataset under the wrong
        // stage is read as fact; one that leaves it unplaced is read as a gap,
        // and only the second is true.
        assert_eq!(DataStage::from_library("DERIVED.X"), None);
        assert_eq!(DataStage::from_library("FINAL.Y"), None);
        assert_eq!(DataStage::from_library(""), None);
    }

    #[test]
    fn work_is_not_a_stage() {
        // Scratch space is skipped when the chain is built; it is not a place
        // in the study's design.
        assert_eq!(DataStage::from_library("WORK.TEAE"), None);
    }

    #[test]
    fn the_stages_sort_in_the_order_data_flows() {
        let mut stages = vec![
            DataStage::Result,
            DataStage::Collected,
            DataStage::Analysis,
            DataStage::Standardised,
        ];
        stages.sort();
        assert_eq!(
            stages,
            vec![
                DataStage::Collected,
                DataStage::Standardised,
                DataStage::Analysis,
                DataStage::Result
            ]
        );
    }
}
