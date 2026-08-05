//! FMT002 knows the formats SAS ships with.
//!
//! It reported eight built-ins out of ten on a single SDTM-shaped program:
//!
//! ```text
//! FMT002 | 10 formats used but not defined here
//!    - IS8601DA   - E8601DA   - B8601DA   - IS8601DT   - E8601DT
//!    - YYMMDDN    - MMDDYYD   - DDMMYYP
//!    - $TRTFMT    - $RACECD
//! ```
//!
//! Only the last two are real. The ISO 8601 family is what every SDTM `--DTC`
//! variable is written with, so the rule fired on essentially every SDTM
//! program in every study — and a Limitation card that is 80% noise is one a
//! reader learns to close.
//!
//! Matched by shape rather than enumerated. `B8601`, `E8601` and `IS8601` each
//! carry a dozen suffixes (`DA`, `DT`, `DN`, `TM`, `DZ`, `LZ`…), and the
//! `ddmmyy`/`mmddyy`/`yymmdd` families take a trailing letter that picks the
//! separator. Listing them one by one is how the gap happened.

mod common;

use common::{context_for, load_files, only};

fn formats_reported(source: &str) -> Vec<String> {
    let project = load_files(
        vec![(
            "programs/10_sdtm_dm.sas".to_string(),
            source.as_bytes().to_vec(),
        )],
        None,
        0,
    );
    let context = context_for(&project, Default::default(), Vec::new());
    only(&klew_findings::evaluate(&context), "FMT002")
        .iter()
        .flat_map(|f| {
            if f.instances.is_empty() {
                vec![f.title.clone()]
            } else {
                f.instances.iter().map(|i| i.label.clone()).collect()
            }
        })
        .collect()
}

#[test]
fn the_iso_8601_family_is_built_in() {
    let reported = formats_reported(
        "data sdtm.dm;\n\
            set raw.demog;\n\
            format rfstdtc is8601da. rfendtc e8601da. rfxstdtc b8601da.\n\
                   brthdtc is8601dt. dmdtc e8601dt. dmtm b8601tm.\n\
                   tzdt e8601dz. lzdt b8601lz.;\n\
         run;\n",
    );

    assert!(
        reported.is_empty(),
        "every --DTC variable in every SDTM study is written with these: {reported:?}"
    );
}

#[test]
fn the_date_families_take_a_separator_letter() {
    // `x` was handled and the rest were not, which is arbitrary: the letter
    // picks the separator and none of them makes the format user-defined.
    let reported = formats_reported(
        "data work.dates;\n\
            set sdtm.dm;\n\
            format a yymmddn8. b mmddyyd10. c ddmmyyp10. d yymmddc8.\n\
                   e mmddyys10. f ddmmyyb10. g yymmddx8.;\n\
         run;\n",
    );

    assert!(reported.is_empty(), "{reported:?}");
}

#[test]
fn the_ordinary_built_ins_are_still_built_in() {
    let reported = formats_reported(
        "data work.x;\n\
            set sdtm.dm;\n\
            format age best12. id $char20. site z4. pct percent8.1\n\
                   amt dollar12.2 dur time8. stamp datetime20. wk weekdate.;\n\
         run;\n",
    );

    assert!(reported.is_empty(), "{reported:?}");
}

#[test]
fn a_study_format_that_is_defined_nowhere_is_still_reported() {
    // The line the exclusion must not cross, and the finding FMT002 exists
    // for: a format this study applies and does not create.
    let reported = formats_reported(
        "data adam.adsl;\n\
            set sdtm.dm;\n\
            format trt01p $trtfmt. race $racecd. rfstdtc is8601da.;\n\
         run;\n",
    );

    assert_eq!(reported.len(), 2, "{reported:?}");
    for name in ["$TRTFMT", "$RACECD"] {
        assert!(
            reported.iter().any(|r| r.contains(name)),
            "{name} is not a SAS format: {reported:?}"
        );
    }
}

#[test]
fn a_name_that_merely_starts_like_a_builtin_is_not_excused() {
    // `$DATECAT` begins with `date` and is a study format. Prefix matching on
    // the short names would swallow it, which is why only the 8601 family —
    // whose prefix is four digits long and cannot collide — is matched by
    // shape.
    let reported = formats_reported(
        "data work.x;\n\
            set sdtm.dm;\n\
            format grp $datecat. yr yearcat.;\n\
         run;\n",
    );

    assert_eq!(reported.len(), 2, "{reported:?}");
}
