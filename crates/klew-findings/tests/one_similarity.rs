//! The QC card and the QC finding measure the same pair the same way.
//!
//! They did not. The rule read `QC010.shingle_tokens`, defaulting to 5, which
//! is what the catalogue documents as the method. `evidence::independence`,
//! which feeds the "Are the checks independent?" card, read `QC010.shingle`,
//! defaulting to 8. One copied QC program came out as 61% in the finding and
//! 58% on the card, and a study setting either key in klew.toml moved one
//! number and not the other.
//!
//! The same shape as QC020 counting five unfair comparisons while the card
//! counted one: a single question with two implementations, both defensible,
//! neither reconcilable by a reader.

mod common;

use common::{context_for, load_files};

const PRODUCTION: &str = "data adam.adsl;\n\
   set sdtm.dm;\n\
   if age >= 65 then agegr1 = \"65+\";\n\
   else agegr1 = \"<65\";\n\
   trt01p = arm;\n\
   keep usubjid age agegr1 trt01p;\n\
run;\n";

const COPIED_QC: &str = "data qc.adsl;\n\
   set sdtm.dm;\n\
   if age >= 65 then agegr1 = \"65+\";\n\
   else agegr1 = \"<65\";\n\
   trt01p = arm;\n\
   keep usubjid age agegr1 trt01p;\n\
run;\n\
\n\
proc compare base=adam.adsl compare=qc.adsl listall;\n\
run;\n";

fn project() -> common::Project {
    load_files(
        vec![
            (
                "programs/10_adam_adsl.sas".to_string(),
                PRODUCTION.as_bytes().to_vec(),
            ),
            (
                "programs/30_qc_adsl.sas".to_string(),
                COPIED_QC.as_bytes().to_vec(),
            ),
        ],
        None,
        0,
    )
}

/// The percentage the finding quotes, read back out of its own title.
fn percent_in_finding(findings: &[klew_model::Finding]) -> u32 {
    let title = findings
        .iter()
        .find(|f| f.rule.as_str() == "QC010")
        .map(|f| f.title.clone())
        .expect("QC010 fires on a copied QC program");

    title
        .split_whitespace()
        .find_map(|word| word.strip_suffix('%').and_then(|n| n.parse::<u32>().ok()))
        .unwrap_or_else(|| panic!("no percentage in: {title}"))
}

#[test]
fn the_card_and_the_finding_quote_the_same_number() {
    let project = project();
    let context = context_for(&project, Default::default(), Vec::new());

    let measured = klew_findings::independence(&context);
    assert_eq!(measured.len(), 1, "one QC pair: {measured:?}");
    let card = (measured[0].similarity * 100.0).round() as u32;

    let finding = percent_in_finding(&klew_findings::evaluate(&context));

    assert_eq!(
        card, finding,
        "the independence card says {card}% and the QC010 finding says {finding}% \
         about the same two programs"
    );
}

#[test]
fn changing_the_documented_threshold_moves_both() {
    // One key, so a study that tunes it tunes the whole answer rather than
    // half of it. Eight-token shingles are stricter, so the number drops.
    let project = project();
    let mut context = context_for(&project, Default::default(), Vec::new());
    context
        .thresholds
        .0
        .insert("QC010.shingle_tokens".to_string(), 8.0);

    let card = (klew_findings::independence(&context)[0].similarity * 100.0).round() as u32;
    let finding = percent_in_finding(&klew_findings::evaluate(&context));

    assert_eq!(card, finding, "still one number after retuning");
}
