//! Graph behaviour on hand-written sources: deduplication, normalization,
//! cycles, externals, lineage.

use klew_graph::{build, include_matches, normalize_path, ProgramInput, ProjectGraph};
use klew_lexer::lex;
use klew_model::{EntityKind, FileId, Resolution};
use klew_sas::{parse_project, ParsedFile, SourceFile};

fn graph_of(files: &[(&str, &str)]) -> ProjectGraph {
    let lexed: Vec<_> = files
        .iter()
        .enumerate()
        .map(|(i, (_, source))| lex(FileId(i as u32), source.as_bytes()))
        .collect();
    let sources: Vec<SourceFile> = files
        .iter()
        .zip(&lexed)
        .enumerate()
        .map(|(i, ((path, _), lexed))| SourceFile {
            file: FileId(i as u32),
            path,
            lexed,
        })
        .collect();
    let parsed: Vec<ParsedFile> = parse_project(&sources);

    let inputs: Vec<ProgramInput> = files
        .iter()
        .zip(&parsed)
        .enumerate()
        .map(|(i, ((path, _), parsed))| ProgramInput {
            file: FileId(i as u32),
            path,
            parsed,
        })
        .collect();

    build(&inputs)
}

fn names(graph: &ProjectGraph, kind: EntityKind) -> Vec<String> {
    let mut out: Vec<String> = graph
        .entities()
        .iter()
        .filter(|e| e.kind == kind)
        .map(|e| e.name.clone())
        .collect();
    out.sort();
    out
}

// ------------------------------------------------------------- dedup

#[test]
fn the_same_dataset_across_programs_is_one_entity() {
    let graph = graph_of(&[
        ("a.sas", "data sdtm.dm;\n set raw.demog;\nrun;\n"),
        ("b.sas", "data adam.adsl;\n set sdtm.dm;\nrun;\n"),
        ("c.sas", "proc print data=sdtm.dm;\nrun;\n"),
    ]);

    let datasets = names(&graph, EntityKind::Dataset);
    assert_eq!(
        datasets,
        vec!["ADAM.ADSL", "RAW.DEMOG", "SDTM.DM"],
        "SDTM.DM appears in three programs and must be one node"
    );

    let dm = graph
        .find(EntityKind::Dataset, "SDTM.DM")
        .expect("SDTM.DM missing");
    // Fan-in is dependents, which is what RISK001 thresholds on: the two
    // programs that read it. The program that produces it is a dependency, not
    // a dependent — counting the writer would inflate every dataset by one and
    // make the "single point of failure" threshold meaningless.
    assert_eq!(graph.fan_in(dm.id), 2, "b.sas and c.sas read it");
    assert_eq!(graph.fan_out(dm.id), 1, "a.sas produces it");
}

#[test]
fn case_and_bare_names_do_not_fragment_the_graph() {
    // `adsl`, `Work.ADSL` and `WORK.adsl` are one dataset. Getting this wrong
    // splits it into three nodes that share no edges, and nothing looks broken.
    let graph = graph_of(&[
        ("a.sas", "data adsl;\n set raw.demog;\nrun;\n"),
        ("b.sas", "data x;\n set Work.ADSL;\nrun;\n"),
        ("c.sas", "proc sort data=WORK.adsl out=y;\n by k;\nrun;\n"),
    ]);

    let datasets = names(&graph, EntityKind::Dataset);
    assert_eq!(
        datasets,
        vec!["RAW.DEMOG", "WORK.ADSL", "WORK.X", "WORK.Y"],
        "one WORK.ADSL, not three"
    );
}

#[test]
fn an_entity_keeps_the_best_resolution_any_reference_gave() {
    // Named literally in one program and through a macro variable in another.
    // The dataset is as knowable as its clearest mention.
    let graph = graph_of(&[
        ("a.sas", "data sdtm.dm;\n set raw.demog;\nrun;\n"),
        ("b.sas", "data x;\n set &lib..dm;\nrun;\n"),
    ]);

    let dm = graph
        .find(EntityKind::Dataset, "SDTM.DM")
        .expect("SDTM.DM missing");
    assert!(
        matches!(dm.resolution, Resolution::Literal),
        "got {:?}",
        dm.resolution
    );
}

// --------------------------------------------------------- externals

#[test]
fn a_macro_defined_nowhere_is_external_and_still_a_node() {
    let graph = graph_of(&[(
        "a.sas",
        "%macro local_one;\n%mend;\n%local_one;\n%corp_header;\n",
    )]);

    let local = graph
        .find(EntityKind::Macro, "LOCAL_ONE")
        .expect("LOCAL_ONE missing");
    let external = graph
        .find(EntityKind::Macro, "CORP_HEADER")
        .expect("CORP_HEADER missing");

    assert!(!local.is_external, "defined right here");
    assert!(
        external.is_external,
        "an autocall or compiled macro is outside the project, not a typo to be hidden"
    );
    assert!(external.defined_at.is_none());
}

#[test]
fn an_include_outside_the_project_is_marked_and_not_followed() {
    let graph = graph_of(&[
        (
            "programs/main.sas",
            "%include \"macros/setup.sas\";\n%include \"/data/shared/global.sas\";\n",
        ),
        ("macros/setup.sas", "%let x = 1;\n"),
    ]);

    let external = graph
        .find(EntityKind::ExternalFile, "/DATA/SHARED/GLOBAL.SAS")
        .expect("external include missing");
    assert!(external.is_external);

    // The one inside the project resolves to the program itself, not to a
    // second ExternalFile node.
    assert_eq!(
        names(&graph, EntityKind::ExternalFile),
        vec!["/DATA/SHARED/GLOBAL.SAS"]
    );
    let setup = graph
        .find(EntityKind::Program, "MACROS/SETUP.SAS")
        .expect("included program missing");
    assert_eq!(graph.fan_in(setup.id), 1, "main includes setup");
}

#[test]
fn include_matching_is_by_path_suffix_on_a_boundary() {
    assert!(include_matches("macros/setup.sas", "macros/setup.sas"));
    assert!(include_matches(
        "study/macros/setup.sas",
        "macros/setup.sas"
    ));
    assert!(include_matches("MACROS/Setup.SAS", "macros/setup.sas"));
    // Not a suffix on a path boundary: `not_setup.sas` must not match.
    assert!(!include_matches("macros/not_setup.sas", "setup.sas"));
    assert!(!include_matches("macros/setup.sas", "other/setup.sas"));
    assert_eq!(normalize_path(".\\a\\b.sas"), "A/B.SAS");
}

// ------------------------------------------------------------ cycles

#[test]
fn a_circular_include_is_detected_and_does_not_hang() {
    let graph = graph_of(&[
        ("a.sas", "%include \"b.sas\";\n"),
        ("b.sas", "%include \"a.sas\";\n"),
    ]);

    let cycles = graph.cycles();
    assert_eq!(cycles.len(), 1, "one cycle, got {cycles:?}");
    let mut members: Vec<String> = cycles[0]
        .iter()
        .filter_map(|id| graph.entity(*id))
        .map(|e| e.name.clone())
        .collect();
    members.sort();
    assert_eq!(members, vec!["A.SAS", "B.SAS"]);

    assert!(
        graph.topological_order().is_none(),
        "a cyclic graph has no dependency order, and callers must handle that"
    );
}

#[test]
fn a_dataset_cycle_terminates_lineage_rather_than_looping() {
    // b reads what a writes and a reads what b writes. Real, and a tool that
    // walks it naively never returns.
    let graph = graph_of(&[
        ("a.sas", "data one;\n set two;\nrun;\n"),
        ("b.sas", "data two;\n set one;\nrun;\n"),
    ]);

    let one = graph
        .find(EntityKind::Dataset, "WORK.ONE")
        .expect("WORK.ONE missing");
    let lineage = graph.lineage_backward(one.id);
    assert!(
        lineage.len() <= graph.entities().len(),
        "traversal revisited nodes"
    );
    assert!(!graph.cycles().is_empty());
}

#[test]
fn an_acyclic_project_has_a_topological_order() {
    let graph = graph_of(&[
        ("a.sas", "data sdtm.dm;\n set raw.demog;\nrun;\n"),
        ("b.sas", "data adam.adsl;\n set sdtm.dm;\nrun;\n"),
    ]);
    let order = graph.topological_order().expect("should be acyclic");
    assert_eq!(order.len(), graph.entities().len());
}

// ----------------------------------------------------------- lineage

#[test]
fn lineage_walks_the_whole_chain_not_one_hop() {
    let graph = graph_of(&[
        ("01.sas", "data sdtm.dm;\n set raw.demog;\nrun;\n"),
        ("02.sas", "data adam.adsl;\n set sdtm.dm;\nrun;\n"),
        ("03.sas", "data adam.adae;\n set adam.adsl;\nrun;\n"),
    ]);

    let adae = graph
        .find(EntityKind::Dataset, "ADAM.ADAE")
        .expect("ADAM.ADAE missing");
    let mut back: Vec<String> = graph
        .lineage_backward(adae.id)
        .iter()
        .filter_map(|id| graph.entity(*id))
        .map(|e| e.name.clone())
        .collect();
    back.sort();

    assert_eq!(
        back,
        vec![
            "01.SAS",
            "02.SAS",
            "03.SAS",
            "ADAM.ADSL",
            "RAW.DEMOG",
            "SDTM.DM"
        ],
        "the chain must reach RAW.DEMOG, three hops away"
    );
}

#[test]
fn forward_and_backward_are_not_the_same_direction() {
    let graph = graph_of(&[
        ("01.sas", "data sdtm.dm;\n set raw.demog;\nrun;\n"),
        ("02.sas", "data adam.adsl;\n set sdtm.dm;\nrun;\n"),
    ]);

    let raw = graph
        .find(EntityKind::Dataset, "RAW.DEMOG")
        .expect("RAW.DEMOG missing");
    assert!(
        graph.lineage_backward(raw.id).is_empty(),
        "nothing in the project produces the raw extract"
    );
    assert!(
        !graph.lineage_forward(raw.id).is_empty(),
        "but plenty depends on it"
    );
}

#[test]
fn resolution_coverage_is_none_when_there_is_nothing_to_measure() {
    let graph = graph_of(&[("a.sas", "%let x = 1;\n")]);
    assert_eq!(
        graph.resolution_coverage(),
        None,
        "no references is not the same as 0% verifiable"
    );
}

#[test]
fn resolution_coverage_counts_only_verifiable_references() {
    let graph = graph_of(&[("a.sas", "data sdtm.dm;\n set &unknown;\nrun;\n")]);
    let coverage = graph.resolution_coverage().expect("two references");
    assert!(
        (coverage - 0.5).abs() < 0.01,
        "one literal write, one unresolvable read: {coverage}"
    );
}

#[test]
fn building_the_same_project_twice_gives_the_same_graph() {
    // audit.json must be diffable between runs.
    let files = [
        ("a.sas", "data sdtm.dm;\n set raw.demog;\nrun;\n"),
        ("b.sas", "data adam.adsl;\n set sdtm.dm;\nrun;\n"),
    ];
    let first = graph_of(&files);
    let second = graph_of(&files);

    assert_eq!(
        first
            .entities()
            .iter()
            .map(|e| e.name.clone())
            .collect::<Vec<_>>(),
        second
            .entities()
            .iter()
            .map(|e| e.name.clone())
            .collect::<Vec<_>>()
    );
    assert_eq!(first.edges().len(), second.edges().len());
}

#[test]
fn two_macros_using_the_same_parameter_name_do_not_merge() {
    // Both write `&outds`, and they are not the same dataset. Merging them
    // would draw an edge between two unrelated programs.
    let graph = graph_of(&[
        (
            "m1.sas",
            "%macro one(outds=);\n data &outds;\n  set a;\n run;\n%mend;\n",
        ),
        (
            "m2.sas",
            "%macro two(outds=);\n data &outds;\n  set b;\n run;\n%mend;\n",
        ),
    ]);

    // Datasets only: the macro VARIABLE named outds is legitimately one node
    // shared by both macros. It is the two dataset references that must not
    // merge.
    let unresolvable: Vec<&str> = graph
        .entities()
        .iter()
        .filter(|e| e.kind == EntityKind::Dataset)
        .filter(|e| matches!(e.resolution, Resolution::Unresolvable { .. }))
        .map(|e| e.name.as_str())
        .collect();

    assert_eq!(
        unresolvable.len(),
        2,
        "one node per reference site, got {unresolvable:?}"
    );
    assert!(
        unresolvable.iter().all(|n| n.contains("&OUTDS@")),
        "keyed by location: {unresolvable:?}"
    );
    assert_ne!(unresolvable[0], unresolvable[1]);
}
