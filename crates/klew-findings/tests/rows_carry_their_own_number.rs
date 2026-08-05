//! An aggregated card states nothing that is only true of one row.
//!
//! D035. One card stands for every occurrence in the study, so a number taken
//! from the first one is wrong about the rest — and it is wrong invisibly,
//! because it reads as a fact about the card.
//!
//! DOC003 does this right: `programs/01_sdtm_dm.sas — 3% comments` on each
//! row, and a detail that says nothing about any particular file. DOC002 and
//! MAINT001, written earlier, put the discriminating number in the shared
//! detail instead:
//!
//! ```text
//! DOC002 | 2 undocumented macros
//!    detail: "17 lines with nothing saying what it does..."
//!      row: %SHORT_ONE          (17 lines)
//!      row: %MUCH_LONGER_ONE    (28 lines)
//! ```
//!
//! Both rows got "17 lines". And MAINT001's rows were bare `file:line` — they
//! did not name the macro at all, so a reader could not tell which of two
//! twelve-parameter macros the detail was describing.
//!
//! The size is the whole basis for deciding which one to fix first, which is
//! the one thing the reader could not see.

mod common;

use common::{context_for, load_files, only};

/// Two undocumented macros of very different sizes, both over DOC002's
/// fifteen-line floor, and both with twelve parameters so MAINT001 fires too.
fn macros() -> String {
    let mut body = String::from(
        "%macro short_one(a, b, c, d, e, f, g, h, i, j, k, l);\n\
            data work.one;\n\
               set &a;\n\
               keep &b &c &d &e &f &g;\n\
               label &b = \"B\";\n\
               format &c 1.;\n\
               length &d 3;\n\
               retain &e;\n\
               drop &f;\n\
               rename &g = renamed;\n\
               attrib &h label=\"H\";\n\
               output;\n\
               stop;\n\
               return;\n\
            run;\n\
         %mend short_one;\n\
         \n\
         %macro much_longer_one(a, b, c, d, e, f, g, h, i, j, k, l);\n\
            proc sort data=&a out=work.sorted;\n\
               by &b;\n\
            run;\n\
            \n\
            data work.two;\n\
               set work.sorted;\n\
               by &b;\n",
    );
    // Padding that makes the second macro unmistakably longer than the first.
    for n in 1..=20 {
        body.push_str(&format!("      keep_{n} = &c;\n"));
    }
    body.push_str("   run;\n%mend much_longer_one;\n");
    body
}

fn findings(rule: &str) -> Vec<klew_model::Finding> {
    let project = load_files(
        vec![("macros/m_lib.sas".to_string(), macros().into_bytes())],
        None,
        0,
    );
    let context = context_for(&project, Default::default(), Vec::new());
    only(&klew_findings::evaluate(&context), rule)
}

/// Every digit that appears in a string, so a test can ask whether a number
/// leaked into shared text without depending on the sentence around it.
fn has_digits(text: &str) -> bool {
    text.chars().any(|c| c.is_ascii_digit())
}

#[test]
fn doc002_puts_each_macros_size_on_its_own_row() {
    let found = findings("DOC002");
    assert_eq!(found.len(), 1, "one card: {found:?}");
    let card = &found[0];
    assert_eq!(card.instances.len(), 2, "two rows: {:?}", card.instances);

    for instance in &card.instances {
        assert!(
            has_digits(&instance.label),
            "each row carries its own size: {:?}",
            instance.label
        );
    }

    let sizes: Vec<&String> = card.instances.iter().map(|i| &i.label).collect();
    assert_ne!(
        sizes[0], sizes[1],
        "and the two macros are different sizes, so the rows differ: {sizes:?}"
    );
}

#[test]
fn doc002_says_nothing_size_specific_in_the_shared_detail() {
    let found = findings("DOC002");
    assert!(
        !has_digits(&found[0].detail),
        "the detail stands for every row, so it quotes no one row's number: {}",
        found[0].detail
    );
}

#[test]
fn maint001_names_the_macro_and_its_count_on_each_row() {
    let found = findings("MAINT001");
    assert_eq!(found.len(), 1, "one card: {found:?}");
    let card = &found[0];
    assert_eq!(card.instances.len(), 2, "two rows: {:?}", card.instances);

    for name in ["SHORT_ONE", "MUCH_LONGER_ONE"] {
        assert!(
            card.instances
                .iter()
                .any(|i| i.label.to_uppercase().contains(name)),
            "the row names the macro: {:?}",
            card.instances
        );
    }
    for instance in &card.instances {
        assert!(
            has_digits(&instance.label),
            "and carries its parameter count: {:?}",
            instance.label
        );
    }
}

#[test]
fn maint001_says_nothing_macro_specific_in_the_shared_detail() {
    let found = findings("MAINT001");
    assert!(
        !has_digits(&found[0].detail),
        "the detail stands for every row: {}",
        found[0].detail
    );
}
