//! A zero-byte define.xml must not ship unnoticed.
//!
//! `ArtifactKind::from_extension` knew `rtf pdf xpt png jpg jpeg csv xlsx html
//! docx sas7bdat` and not `xml`, so a define.xml in the output folder was not
//! an artifact at all. Klew did not see the file, which meant:
//!
//! * RUN004 — **Critical** — could not report it as empty
//! * RUN006 could not report it as missing
//! * RUN007 could not ask where it came from, though its own doc comment names
//!   "a define.xml" as one of the things an output folder legitimately holds
//!
//! An empty define.xml looks exactly like a success to anyone checking the file
//! is there, which is the reasoning `RunArtifact::is_empty` was written on, and
//! in a CDISC submission it is a required deliverable rather than a nice-to-
//! have.
//!
//! `.txt` was considered and left out. Some shops do ship tables as text, but
//! an output folder also collects readme and transfer notes, and a zero-byte
//! one of those would be a false **Critical** — the severity that has to stay
//! trustworthy above all the others.

mod common;

use klew_model::ArtifactKind;

#[test]
fn xml_is_an_output() {
    assert_eq!(
        ArtifactKind::from_extension("xml"),
        Some(ArtifactKind::Output),
        "define.xml is a deliverable"
    );
    assert_eq!(
        ArtifactKind::from_extension("XML"),
        Some(ArtifactKind::Output),
        "and the extension's case is nobody's convention"
    );
}

#[test]
fn txt_is_deliberately_not_an_output() {
    // Left out on purpose. A zero-byte readme.txt would be a Critical finding,
    // and Critical is the badge that has to stay trustworthy.
    assert_eq!(ArtifactKind::from_extension("txt"), None);
}

#[test]
fn the_kinds_that_were_already_right_still_are() {
    assert_eq!(ArtifactKind::from_extension("log"), Some(ArtifactKind::Log));
    assert_eq!(
        ArtifactKind::from_extension("lst"),
        Some(ArtifactKind::Listing)
    );
    for output in ["rtf", "pdf", "xpt", "png", "csv", "xlsx", "html", "docx"] {
        assert_eq!(
            ArtifactKind::from_extension(output),
            Some(ArtifactKind::Output),
            "{output}"
        );
    }
    assert_eq!(ArtifactKind::from_extension("sas"), None);
}
