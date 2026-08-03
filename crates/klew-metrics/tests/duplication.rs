//! Duplication detection, and the calibration the ROADMAP calls for: on real
//! fixtures the deliberate copy must be found and the boilerplate must not
//! dominate.

use std::{fs, path::PathBuf};

use klew_lexer::{lex, LexResult};
use klew_metrics::{find_clones, CloneUnit};
use klew_model::FileId;

fn lex_all(sources: &[&str]) -> Vec<LexResult> {
    sources
        .iter()
        .enumerate()
        .map(|(i, s)| lex(FileId(i as u32), s.as_bytes()))
        .collect()
}

fn units<'a>(lexed: &'a [LexResult]) -> Vec<CloneUnit<'a>> {
    lexed
        .iter()
        .enumerate()
        .map(|(i, lexed)| CloneUnit {
            file: FileId(i as u32),
            lexed,
        })
        .collect()
}

/// Every `.sas` file in a fixture project.
fn project(name: &str) -> Vec<(String, Vec<u8>)> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/projects")
        .join(name);

    fn walk(dir: &PathBuf, out: &mut Vec<(String, Vec<u8>)>) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
        paths.sort();
        for path in paths {
            if path.is_dir() {
                walk(&path, out);
            } else if path.extension().is_some_and(|e| e == "sas") {
                if let Ok(bytes) = fs::read(&path) {
                    let name = path
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .to_string();
                    out.push((name, bytes));
                }
            }
        }
    }

    let mut out = Vec::new();
    walk(&root, &mut out);
    out
}

const BLOCK: &str = "\
   length aesevn 8 sevcat $ 20;
   if aesev = \"MILD\" then do;
      aesevn = 1;
      sevcat = \"Grade 1\";
   end;
   else if aesev = \"MODERATE\" then do;
      aesevn = 2;
      sevcat = \"Grade 2\";
   end;
   else if aesev = \"SEVERE\" then do;
      aesevn = 3;
      sevcat = \"Grade 3\";
   end;
";

#[test]
fn an_identical_block_in_two_files_is_one_clone_group() {
    let a = format!("data one;\n set x;\n{BLOCK}run;\n");
    let b = format!("data two;\n set y;\n{BLOCK}run;\n");
    let lexed = lex_all(&[&a, &b]);
    let groups = find_clones(&units(&lexed), 30);

    assert_eq!(groups.len(), 1, "one copy, one group: {groups:#?}");
    assert_eq!(groups[0].occurrences.len(), 2);
}

#[test]
fn a_clone_is_reported_once_at_its_full_length() {
    // Overlapping windows describe the same copy. Reporting each window
    // separately would turn one duplicated block into forty findings.
    let a = format!("data one;\n set x;\n{BLOCK}run;\n");
    let b = format!("data two;\n set y;\n{BLOCK}run;\n");
    let lexed = lex_all(&[&a, &b]);
    let groups = find_clones(&units(&lexed), 30);

    assert_eq!(groups.len(), 1);
    assert!(
        groups[0].token_count > 40,
        "merged to the real length, not the window size: {}",
        groups[0].token_count
    );
}

#[test]
fn shared_comment_headers_never_form_a_clone() {
    // The calibration that matters. Every program in a study shares a header;
    // if comments were hashed, DUP001 would fire on all of them and on nothing
    // useful.
    let header = "\
/*----------------------------------------------------------------------
  Study    : ABC-001
  Program  : x.sas
  Purpose  : Something.
  Input    : A
  Output   : B
  ----------------------------------------------------------------------*/
";
    let a = format!("{header}data one;\n set x;\nrun;\n");
    let b = format!("{header}data two;\n set y;\nrun;\n");
    let c = format!("{header}data three;\n set z;\nrun;\n");

    let lexed = lex_all(&[&a, &b, &c]);
    let groups = find_clones(&units(&lexed), 20);

    assert!(
        groups.is_empty(),
        "comments are stripped before hashing: {groups:#?}"
    );
}

#[test]
fn a_retuned_copy_is_still_a_clone() {
    // Same derivation, different cut-offs. This is what copy-paste-and-tweak
    // actually looks like, and it is worth reporting.
    let a = "data one;\n set x;\n if alt > 120 then flag = \"Y\";\n else if ast > 100 then flag = \"Y\";\n else flag = \"N\";\nrun;\n";
    let b = "data two;\n set x;\n if alt > 140 then flag = \"Y\";\n else if ast > 200 then flag = \"Y\";\n else flag = \"N\";\nrun;\n";

    let lexed = lex_all(&[a, b]);
    let groups = find_clones(&units(&lexed), 20);
    assert_eq!(groups.len(), 1, "literals are normalized: {groups:#?}");
}

#[test]
fn the_same_shape_over_different_variables_is_not_a_clone() {
    // The near-miss. Identical structure, different derivation — collapsing
    // these would make the rule fire on ordinary clinical code.
    let a = "data one;\n set x;\n if sysbp > 1 then flag = \"Y\";\n else if diabp > 1 then flag = \"Y\";\n else flag = \"N\";\nrun;\n";
    let b = "data two;\n set y;\n if alt > 1 then note = \"Y\";\n else if ast > 1 then note = \"Y\";\n else note = \"N\";\nrun;\n";

    let lexed = lex_all(&[a, b]);
    let groups = find_clones(&units(&lexed), 20);
    assert!(
        groups.is_empty(),
        "identifiers are not normalized away: {groups:#?}"
    );
}

#[test]
fn a_file_shorter_than_the_window_is_not_an_error() {
    let lexed = lex_all(&["data a;\nrun;\n", "data b;\nrun;\n"]);
    assert!(find_clones(&units(&lexed), 50).is_empty());
}

#[test]
fn a_zero_window_finds_nothing_rather_than_everything() {
    let lexed = lex_all(&["data a;\nrun;\n"]);
    assert!(find_clones(&units(&lexed), 0).is_empty());
}

// ------------------------------------------------------- calibration

#[test]
fn messy_study_finds_the_deliberate_duplicate_at_the_default_threshold() {
    // 06_adam_adae.sas and 07_adam_advs.sas share a verbatim severity recode.
    // That is the one clone this project was built to contain.
    let files = project("messy_study");
    let lexed: Vec<LexResult> = files
        .iter()
        .enumerate()
        .map(|(i, (_, bytes))| lex(FileId(i as u32), bytes))
        .collect();
    let groups = find_clones(&units(&lexed), 50);

    let named = |file: FileId| files[file.0 as usize].0.as_str();

    let found = groups.iter().any(|group| {
        let names: Vec<&str> = group.occurrences.iter().map(|o| named(o.file)).collect();
        names.contains(&"06_adam_adae.sas") && names.contains(&"07_adam_advs.sas")
    });

    assert!(
        found,
        "the deliberate duplicate must be found; groups were {:#?}",
        groups
            .iter()
            .map(|g| (
                g.token_count,
                g.occurrences
                    .iter()
                    .map(|o| named(o.file))
                    .collect::<Vec<_>>()
            ))
            .collect::<Vec<_>>()
    );
}

#[test]
fn the_default_threshold_does_not_drown_messy_study_in_noise() {
    // The tuning note in RULES-CATALOG: if this rule reports dozens of groups
    // on a 24-program study, it is unusable regardless of being correct.
    let files = project("messy_study");
    let lexed: Vec<LexResult> = files
        .iter()
        .enumerate()
        .map(|(i, (_, bytes))| lex(FileId(i as u32), bytes))
        .collect();
    let groups = find_clones(&units(&lexed), 50);

    assert!(
        groups.len() <= 5,
        "{} clone groups is too many to review: {:#?}",
        groups.len(),
        groups
            .iter()
            .map(|g| (
                g.token_count,
                g.occurrences
                    .iter()
                    .map(|o| files[o.file.0 as usize].0.as_str())
                    .collect::<Vec<_>>()
            ))
            .collect::<Vec<_>>()
    );
}

#[test]
fn clean_study_has_no_duplication_at_the_default_threshold() {
    // The false-positive control. Its programs share headers and idioms on
    // purpose; none of that is duplication worth reporting.
    let files = project("clean_study");
    let lexed: Vec<LexResult> = files
        .iter()
        .enumerate()
        .map(|(i, (_, bytes))| lex(FileId(i as u32), bytes))
        .collect();
    let groups = find_clones(&units(&lexed), 50);

    assert!(
        groups.is_empty(),
        "good code must come out clean: {:#?}",
        groups
            .iter()
            .map(|g| (
                g.token_count,
                g.occurrences
                    .iter()
                    .map(|o| files[o.file.0 as usize].0.as_str())
                    .collect::<Vec<_>>()
            ))
            .collect::<Vec<_>>()
    );
}

#[test]
fn the_default_threshold_is_calibrated_not_assumed() {
    // Measured across the three projects, which is what "calibrated against
    // real fixtures" in the ROADMAP has to mean:
    //
    //   min_tokens   messy_study        clean_study   simple_study
    //   20           6 groups           1 (false)     1 (false)
    //   30           4 groups           0             0
    //   50           1 group, 98 tok    0             0
    //   80           1 group, 98 tok    0             0
    //
    // 50 is the RULES-CATALOG default and it lands exactly on the one
    // deliberate duplicate. Below 40 the rule starts firing on ordinary
    // clinical idiom, which is the failure the tuning note warns about.
    let load = |name: &str| {
        let files = project(name);
        let lexed: Vec<LexResult> = files
            .iter()
            .enumerate()
            .map(|(i, (_, bytes))| lex(FileId(i as u32), bytes))
            .collect();
        (files, lexed)
    };

    let (_, messy) = load("messy_study");
    let groups = find_clones(&units(&messy), 50);
    assert_eq!(groups.len(), 1);
    assert!(
        groups[0].token_count >= 90,
        "the copied block is ~98 tokens; reporting it as ~50 would be the \
         window size leaking into the finding: {}",
        groups[0].token_count
    );

    let (_, clean) = load("clean_study");
    assert!(find_clones(&units(&clean), 50).is_empty());

    let (_, simple) = load("simple_study");
    assert!(find_clones(&units(&simple), 50).is_empty());

    // And the evidence for why the threshold is not lower.
    assert!(
        !find_clones(&units(&clean), 20).is_empty(),
        "a 20-token window fires on good code, which is why 50 is the default"
    );
}

#[test]
fn the_same_input_always_gives_the_same_clone_groups() {
    // The groups arrive in HashMap order. Without a total ordering the
    // overlap pruning keeps a different member of a tied set each run, and a
    // report over unchanged code stops being diffable.
    let files = project("messy_study");
    let lexed: Vec<LexResult> = files
        .iter()
        .enumerate()
        .map(|(i, (_, bytes))| lex(FileId(i as u32), bytes))
        .collect();

    let first = find_clones(&units(&lexed), 30);
    for _ in 0..20 {
        let again = find_clones(&units(&lexed), 30);
        assert_eq!(again.len(), first.len(), "group count varied between runs");
        for (a, b) in first.iter().zip(&again) {
            assert_eq!(a.token_count, b.token_count);
            assert_eq!(a.occurrences, b.occurrences, "group membership varied");
        }
    }
}
