//! A figure is a deliverable, and this is how every study makes one.
//!
//! ```sas
//! ods graphics / reset width = 9in height = 6in
//!                imagename = "f_15_02_lsmean" imagefmt = png;
//! ods listing gpath = "&root/output" image_dpi = 300;
//!
//! proc sgplot data = adam.adqs;
//!    series x = AVISITN y = AVAL / group = TRT01P markers;
//! run;
//!
//! ods listing close;
//! ```
//!
//! Klew recognised `ods rtf file=`, `ods pdf file=` and `proc export
//! outfile=`, and nothing else — so tables and listings were deliverables and
//! **no figure in any study was**. Every `f_15_*.png` came out as a file in
//! the output folder that nothing here builds, and RUN006 could never report a
//! figure that failed to render.
//!
//! Figures are a third of a TLF package. `ods listing` is deliberately not in
//! the destination list — it is the log-side destination and counting it would
//! double every output — so the graphics statement has to be read on its own.

use klew_lexer::lex;
use klew_model::FileId;
use klew_sas::{parse_file, Fact};

fn outputs(source: &str) -> Vec<String> {
    let lexed = lex(FileId(0), source.as_bytes());
    parse_file(FileId(0), &lexed)
        .facts
        .into_iter()
        .filter_map(|f| match f {
            Fact::ProducesOutput { name, .. } => Some(name),
            _ => None,
        })
        .collect()
}

#[test]
fn a_figure_is_a_deliverable() {
    let found = outputs(
        "ods graphics / reset width = 9in height = 6in \
         imagename = \"f_15_02_lsmean\" imagefmt = png;\n\
         ods listing gpath = \"&root/output\" image_dpi = 300;\n\
         \n\
         proc sgplot data = adam.adqs;\n\
            series x = AVISITN y = AVAL / group = TRT01P;\n\
         run;\n\
         \n\
         ods listing close;\n",
    );

    assert!(
        found
            .iter()
            .any(|o| o.to_uppercase().contains("F_15_02_LSMEAN")),
        "the figure this program produces: {found:?}"
    );
}

#[test]
fn the_image_format_travels_with_the_name() {
    // `deliverable_key` matches on the stem, so the extension is not what
    // pairs a declaration with a file — but a report that says
    // `f_15_02_lsmean` and one that says `f_15_02_lsmean.png` read very
    // differently to somebody checking a folder.
    let found = outputs(
        "ods graphics / imagename = \"f_15_03_km\" imagefmt = png;\n\
         proc sgplot data = adam.adtte;\n\
            step x = AVAL y = SURVPROB;\n\
         run;\n",
    );

    assert!(
        found.iter().any(|o| o.to_uppercase().ends_with(".PNG")),
        "{found:?}"
    );
}

#[test]
fn a_graphics_statement_that_names_nothing_produces_nothing() {
    // `ods graphics on;` and `ods graphics / reset;` set up the destination
    // and name no file. Counting those would invent a deliverable per program.
    let found = outputs(
        "ods graphics on;\n\
         ods graphics / reset width = 9in;\n\
         proc sgplot data = adam.adsl;\n\
            vbar TRT01P;\n\
         run;\n",
    );

    assert!(found.is_empty(), "{found:?}");
}

#[test]
fn a_table_written_to_rtf_is_still_a_deliverable() {
    // The line the change must not cross.
    let found = outputs(
        "ods rtf file = \"output/t_14_1_01_disp.rtf\" style = journal;\n\
         proc report data = work.res nowd;\n\
            column ROWLABEL;\n\
         run;\n\
         ods rtf close;\n",
    );

    assert_eq!(found.len(), 1, "{found:?}");
}
