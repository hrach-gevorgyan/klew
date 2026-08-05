//! TRACE005 knows the code generator this industry actually uses.
//!
//! It knew `call execute` and `dosubl`. The common shape in clinical SAS is
//! neither: a `data _null_` step reads a control dataset, `put`s SAS statements
//! into a `.sas` file, and a `%include` runs the file it just wrote.
//!
//! ```sas
//! data _null_;
//!    set control.tableshells;
//!    file "&root/gen/run_tables.sas";
//!    put "%maketable(" id ");";
//! run;
//! %include "&root/gen/run_tables.sas";
//! ```
//!
//! Everything that runs is in a file that did not exist when Klew read the
//! study, so the reads and writes of every table are outside the report. That
//! is the same claim the rule already makes about `call execute`, and it was
//! silent on the bigger case.
//!
//! The signature is narrow on purpose: a `file` statement whose target ends
//! `.sas`. A study writes a `.sas` file for no other reason. Writing a `.csv`,
//! a `.txt` or a transport file is ordinary output and must stay silent.

mod common;

use common::{context_for, load_files, only};

fn findings(source: &str) -> Vec<klew_model::Finding> {
    let project = load_files(
        vec![(
            "programs/10_generate.sas".to_string(),
            source.as_bytes().to_vec(),
        )],
        None,
        0,
    );
    let context = context_for(&project, Default::default(), Vec::new());
    only(&klew_findings::evaluate(&context), "TRACE005")
}

#[test]
fn a_program_written_to_disk_and_run_is_generated_code() {
    let found = findings(
        "data _null_;\n\
            set control.tableshells;\n\
            file \"&root/gen/run_tables.sas\";\n\
            put \"%maketable(\" id \");\";\n\
         run;\n\
         \n\
         %include \"&root/gen/run_tables.sas\";\n",
    );

    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0].title.to_lowercase().contains("write")
            || found[0].title.to_lowercase().contains("generat"),
        "and it says the program builds what it runs: {}",
        found[0].title
    );
}

#[test]
fn writing_a_csv_is_ordinary_output() {
    // The near-miss that matters: exporting data is not generating code, and
    // a study does this constantly.
    let found = findings(
        "data _null_;\n\
            set adam.adsl;\n\
            file \"&root/export/adsl.csv\" dlm=',';\n\
            put usubjid age sex;\n\
         run;\n",
    );

    assert!(found.is_empty(), "{found:?}");
}

#[test]
fn writing_a_text_report_is_ordinary_output() {
    let found = findings(
        "data _null_;\n\
            set qc.summary;\n\
            file \"&root/qc/counts.txt\";\n\
            put \"Subjects: \" n;\n\
         run;\n",
    );

    assert!(found.is_empty(), "{found:?}");
}

#[test]
fn file_log_is_not_a_generated_program() {
    // `file log;` writes to the log. It is a bare word, not a path, and must
    // not be read as a filename at all.
    let found = findings(
        "data _null_;\n\
            set adam.adsl;\n\
            file log;\n\
            put \"checked \" usubjid;\n\
         run;\n",
    );

    assert!(found.is_empty(), "{found:?}");
}

#[test]
fn the_call_execute_form_still_reports() {
    // The half that already worked has to keep working.
    let found = findings(
        "data _null_;\n\
            set control.tables;\n\
            call execute('%maketable(' || strip(id) || ');');\n\
         run;\n",
    );

    assert_eq!(found.len(), 1, "{found:?}");
}
