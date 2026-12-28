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

// ------------------------------------------------------- program run order

// The lead's question: "I changed something — what do I re-run, in what
// order?" Waves rather than a flat list, because programs in the same wave
// have no dependency on each other and can be run in parallel or in any
// order, which is what makes the answer actionable on a real schedule.

fn wave_names(graph: &ProjectGraph, waves: &[Vec<klew_model::EntityId>]) -> Vec<Vec<String>> {
    waves
        .iter()
        .map(|wave| {
            let mut names: Vec<String> = wave
                .iter()
                .filter_map(|id| graph.entity(*id))
                .map(|e| e.name.clone())
                .collect();
            names.sort();
            names
        })
        .collect()
}

#[test]
fn run_order_follows_the_data_a_program_needs() {
    let graph = graph_of(&[
        ("a.sas", "data sdtm.dm; set raw.demog; run;\n"),
        ("b.sas", "data adam.adsl; set sdtm.dm; run;\n"),
        ("c.sas", "proc print data=adam.adsl; run;\n"),
    ]);

    let order = graph.program_run_order();
    assert!(
        order.undetermined.is_empty(),
        "nothing here is circular: {:?}",
        order.undetermined
    );
    assert_eq!(
        wave_names(&graph, &order.waves),
        vec![vec!["A.SAS"], vec!["B.SAS"], vec!["C.SAS"]],
        "each program waits only for the one that writes what it reads"
    );
}

#[test]
fn programs_that_do_not_depend_on_each_other_share_a_wave() {
    // The point of waves: these two both need sdtm.dm and neither needs the
    // other, so a lead can run them together rather than guessing an order.
    let graph = graph_of(&[
        ("dm.sas", "data sdtm.dm; set raw.demog; run;\n"),
        ("ae.sas", "data adam.adae; set sdtm.dm; run;\n"),
        ("vs.sas", "data adam.advs; set sdtm.dm; run;\n"),
    ]);

    assert_eq!(
        wave_names(&graph, &graph.program_run_order().waves),
        vec![vec!["DM.SAS"], vec!["AE.SAS", "VS.SAS"]]
    );
}

#[test]
fn a_program_reading_what_it_just_wrote_does_not_depend_on_itself() {
    // Ordinary SAS: build a work dataset, then read it back in the same
    // program. Treating that as a dependency would make every well-written
    // program undetermined.
    let graph = graph_of(&[(
        "one.sas",
        "data work.mid; set raw.demog; run;\ndata adam.adsl; set work.mid; run;\n",
    )]);

    let order = graph.program_run_order();
    assert!(order.undetermined.is_empty());
    assert_eq!(wave_names(&graph, &order.waves), vec![vec!["ONE.SAS"]]);
}

#[test]
fn a_circular_pair_is_reported_as_undetermined_not_dropped_or_ordered() {
    // Two programs each reading what the other writes. There is no correct
    // order, and inventing one would be worse than saying so: the whole point
    // of the view is that a lead can trust it.
    let graph = graph_of(&[
        ("x.sas", "data work.a; set work.b; run;\n"),
        ("y.sas", "data work.b; set work.a; run;\n"),
    ]);

    let order = graph.program_run_order();
    let mut undetermined: Vec<String> = order
        .undetermined
        .iter()
        .filter_map(|id| graph.entity(*id))
        .map(|e| e.name.clone())
        .collect();
    undetermined.sort();

    assert_eq!(undetermined, vec!["X.SAS", "Y.SAS"]);
    assert!(
        order.waves.iter().flatten().count() == 0,
        "neither program may appear in an ordered wave"
    );
}

#[test]
fn a_cycle_does_not_swallow_the_programs_around_it() {
    // The failure that would make this view useless on a real study: one
    // circular pair somewhere must not cost the ordering of everything else.
    let graph = graph_of(&[
        ("setup.sas", "data sdtm.dm; set raw.demog; run;\n"),
        ("x.sas", "data work.a; set work.b; run;\n"),
        ("y.sas", "data work.b; set work.a; run;\n"),
        ("report.sas", "proc print data=sdtm.dm; run;\n"),
    ]);

    let order = graph.program_run_order();
    assert_eq!(order.undetermined.len(), 2, "only the circular pair");
    assert_eq!(
        wave_names(&graph, &order.waves),
        vec![vec!["SETUP.SAS"], vec!["REPORT.SAS"]],
        "the acyclic programs keep a usable order"
    );
}

#[test]
fn a_work_name_shared_with_an_unreached_program_does_not_manufacture_a_cycle() {
    // The defect this exists for: an archived predecessor and the program
    // that replaced it each build their own `work.exsum` for an unrelated
    // computation. Entities dedupe WORK by name alone, so without the
    // reachability check `live.sas` and `dead.sas` looked like two programs
    // each waiting on the other's WORK.EXSUM - a phantom cycle between a
    // program that runs and one no driver ever reaches.
    let graph = graph_of(&[
        (
            "driver.sas",
            "%include \"live.sas\";\n%include \"other.sas\";\n",
        ),
        (
            "live.sas",
            "data work.exsum; set raw.demog; run;\ndata adam.adsl; set work.exsum; run;\n",
        ),
        ("other.sas", "proc print data=adam.adsl; run;\n"),
        (
            "dead.sas",
            "data work.exsum; set raw.demog; run;\ndata adam.adex; set work.exsum; run;\n",
        ),
    ]);

    let order = graph.program_run_order();
    assert!(
        order.undetermined.is_empty(),
        "dead.sas is never reached, so it cannot be sharing a live session \
         with live.sas: {:?}",
        order.undetermined
    );

    let live = graph.find(EntityKind::Program, "LIVE.SAS").unwrap();
    let dead = graph.find(EntityKind::Program, "DEAD.SAS").unwrap();
    let listed: Vec<u32> = order.waves.iter().flatten().map(|id| id.0).collect();
    assert!(listed.contains(&live.id.0), "live.sas gets a wave");
    assert!(
        listed.contains(&dead.id.0),
        "dead.sas still gets a wave - unreached is not unlisted"
    );
}

#[test]
fn a_work_name_shared_between_two_reached_programs_is_still_a_real_cycle() {
    // The other half of the same fix: excluding WORK for the *unreached*
    // case must not go on to exclude it everywhere. Two programs a driver
    // actually runs, sharing a WORK hand-off neither can resolve without
    // the other, is exactly what `program_run_order` exists to catch.
    let graph = graph_of(&[
        ("driver.sas", "%include \"x.sas\";\n%include \"y.sas\";\n"),
        ("x.sas", "data work.a; set work.b; run;\n"),
        ("y.sas", "data work.b; set work.a; run;\n"),
    ]);

    let order = graph.program_run_order();
    let mut undetermined: Vec<String> = order
        .undetermined
        .iter()
        .filter_map(|id| graph.entity(*id))
        .map(|e| e.name.clone())
        .collect();
    undetermined.sort();

    assert_eq!(undetermined, vec!["X.SAS", "Y.SAS"]);
}

#[test]
fn every_program_appears_exactly_once_across_waves_and_undetermined() {
    // The invariant a lead depends on: this is a re-run list, so a program
    // silently missing from it is the worst possible failure.
    let graph = graph_of(&[
        ("a.sas", "data sdtm.dm; set raw.demog; run;\n"),
        ("b.sas", "data adam.adsl; set sdtm.dm; run;\n"),
        ("c.sas", "data work.p; set work.q; run;\n"),
        ("d.sas", "data work.q; set work.p; run;\n"),
        ("e.sas", "proc print data=adam.adsl; run;\n"),
    ]);

    let order = graph.program_run_order();
    let mut listed: Vec<u32> = order
        .waves
        .iter()
        .flatten()
        .chain(order.undetermined.iter())
        .map(|id| id.0)
        .collect();
    listed.sort_unstable();
    let before = listed.len();
    listed.dedup();

    assert_eq!(before, listed.len(), "no program listed twice");
    assert_eq!(listed.len(), 5, "every program accounted for");
}

// ------------------------------------------------------------------- roles

use klew_model::ProgramRole;

fn roles_of(files: &[(&str, &str)]) -> std::collections::BTreeMap<String, ProgramRole> {
    let graph = graph_of(files);
    let config = klew_graph::RoleConfig {
        qc_libraries: vec!["QC".to_string()],
        ..Default::default()
    };
    // PROC COMPARE detection is the caller's job — it is a parse fact, not a
    // graph one — so the test supplies it the way klew-cli does.
    // Same for "every step is inside a macro": that is block structure.
    let compares: std::collections::BTreeSet<klew_model::EntityId> = graph
        .entities()
        .iter()
        .filter(|e| e.kind == klew_model::EntityKind::Program)
        .filter(|e| {
            files.iter().any(|(path, text)| {
                klew_graph::normalize_path(path) == e.name
                    && text.to_ascii_lowercase().contains("proc compare")
            })
        })
        .map(|e| e.id)
        .collect();

    let macro_only: std::collections::BTreeSet<klew_model::EntityId> = graph
        .entities()
        .iter()
        .filter(|e| e.kind == klew_model::EntityKind::Program)
        .filter(|e| {
            files.iter().any(|(path, text)| {
                let lower = text.to_ascii_lowercase();
                klew_graph::normalize_path(path) == e.name
                    && lower.contains("%macro")
                    && !lower.replace("%macro", "").contains("data ")
            })
        })
        .map(|e| e.id)
        .collect();

    klew_graph::classify(
        &graph,
        &config,
        &klew_graph::ProgramFacts {
            runs_proc_compare: compares,
            macro_only,
            defines_formats: Default::default(),
        },
    )
    .into_iter()
    .filter_map(|(id, role)| graph.entity(id).map(|e| (e.name.clone(), role)))
    .collect()
}

#[test]
fn a_program_writing_data_something_reads_is_production() {
    let roles = roles_of(&[
        ("a.sas", "data sdtm.dm; set raw.demog; run;\n"),
        ("b.sas", "data adam.adsl; set sdtm.dm; run;\n"),
    ]);
    assert_eq!(roles["A.SAS"], ProgramRole::Production);
}

#[test]
fn a_program_that_only_assigns_libraries_is_setup() {
    let roles = roles_of(&[
        (
            "setup.sas",
            "libname raw \"/x/raw\";\nlibname sdtm \"/x/sdtm\";\n",
        ),
        ("a.sas", "data sdtm.dm; set raw.demog; run;\n"),
    ]);
    assert_eq!(roles["SETUP.SAS"], ProgramRole::Setup);
}

#[test]
fn a_file_of_macros_that_writes_nothing_is_a_macro_library() {
    let roles = roles_of(&[
        ("m.sas", "%macro helper(a=);\n   %put &a;\n%mend helper;\n"),
        ("a.sas", "data sdtm.dm; set raw.demog; run;\n"),
    ]);
    assert_eq!(roles["M.SAS"], ProgramRole::MacroLibrary);
}

#[test]
fn a_program_that_runs_others_and_writes_nothing_is_a_driver() {
    let roles = roles_of(&[
        ("run.sas", "%include \"a.sas\";\n%include \"b.sas\";\n"),
        ("a.sas", "data sdtm.dm; set raw.demog; run;\n"),
        ("b.sas", "data adam.adsl; set sdtm.dm; run;\n"),
    ]);
    assert_eq!(roles["RUN.SAS"], ProgramRole::Driver);
}

#[test]
fn a_program_that_includes_two_files_and_writes_data_is_not_a_driver() {
    // The near-miss that matters. In a well-structured study every program
    // includes a setup file and a macro library; counting includes alone made
    // all of them drivers and every other program unreachable.
    let roles = roles_of(&[
        (
            "setup.sas",
            "libname raw \"/x/raw\";\nlibname sdtm \"/x/s\";\n",
        ),
        ("m.sas", "%macro helper(a=);\n   %put &a;\n%mend helper;\n"),
        (
            "a.sas",
            "%include \"setup.sas\";\n%include \"m.sas\";\ndata sdtm.dm; set raw.demog; run;\n",
        ),
        ("b.sas", "data adam.adsl; set sdtm.dm; run;\n"),
    ]);
    assert_eq!(roles["A.SAS"], ProgramRole::Production);
}

#[test]
fn a_program_running_proc_compare_is_qc() {
    let roles = roles_of(&[
        ("a.sas", "data adam.adsl; set sdtm.dm; run;\n"),
        (
            "qc_a.sas",
            "data work.mine; set sdtm.dm; run;\nproc compare base=adam.adsl compare=work.mine;\nrun;\n",
        ),
    ]);
    assert_eq!(roles["QC_A.SAS"], ProgramRole::QC);
}

#[test]
fn a_program_writing_to_the_qc_library_is_qc() {
    let roles = roles_of(&[
        ("a.sas", "data adam.adsl; set sdtm.dm; run;\n"),
        ("check.sas", "data qc.adsl; set sdtm.dm; run;\n"),
    ]);
    assert_eq!(roles["CHECK.SAS"], ProgramRole::QC);
}

#[test]
fn a_program_producing_a_deliverable_is_an_output() {
    let roles = roles_of(&[
        ("a.sas", "data adam.adsl; set sdtm.dm; run;\n"),
        (
            "t1.sas",
            "ods rtf file=\"out/t_14_1_1.rtf\";\nproc print data=adam.adsl; run;\nods rtf close;\n",
        ),
    ]);
    assert_eq!(roles["T1.SAS"], ProgramRole::Output);
}

#[test]
fn a_program_no_driver_reaches_and_nothing_consumes_is_adhoc() {
    let roles = roles_of(&[
        ("run.sas", "%include \"a.sas\";\n%include \"b.sas\";\n"),
        ("a.sas", "data sdtm.dm; set raw.demog; run;\n"),
        ("b.sas", "data adam.adsl; set sdtm.dm; run;\n"),
        ("odd.sas", "data scratch.notes; set adam.adsl; run;\n"),
    ]);
    assert_eq!(roles["ODD.SAS"], ProgramRole::Adhoc);
}

#[test]
fn a_terminal_analysis_dataset_is_production_not_adhoc() {
    // ADTTE with no table built on it writes a dataset nothing reads, but it
    // is in the run and it is not a one-off. Calling it Adhoc — or Output,
    // which the rebuild spec's wording would have done — misfiles the last
    // dataset of a chain as a scratch program.
    let roles = roles_of(&[
        ("run.sas", "%include \"a.sas\";\n%include \"tte.sas\";\n"),
        ("a.sas", "data adam.adsl; set sdtm.dm; run;\n"),
        ("tte.sas", "data adam.adtte; set adam.adsl; run;\n"),
    ]);
    assert_eq!(roles["TTE.SAS"], ProgramRole::Production);
}

#[test]
fn a_configured_override_beats_every_inference() {
    let files = [
        ("run.sas", "%include \"a.sas\";\n%include \"b.sas\";\n"),
        ("a.sas", "data sdtm.dm; set raw.demog; run;\n"),
        ("b.sas", "data adam.adsl; set sdtm.dm; run;\n"),
    ];
    let graph = graph_of(&files);
    let config = klew_graph::RoleConfig {
        overrides: [("B.SAS".to_string(), ProgramRole::QC)]
            .into_iter()
            .collect(),
        ..Default::default()
    };

    let roles = klew_graph::classify(&graph, &config, &Default::default());
    let b = graph
        .find(klew_model::EntityKind::Program, "B.SAS")
        .expect("b.sas");
    assert_eq!(roles[&b.id], ProgramRole::QC, "the team's answer wins");
}

#[test]
fn every_program_gets_a_role() {
    // A program with no role would vanish from the execution order, which is
    // the silent-omission failure in a new place.
    let files = [
        ("run.sas", "%include \"a.sas\";\n%include \"b.sas\";\n"),
        ("setup.sas", "libname raw \"/x\";\nlibname s \"/y\";\n"),
        ("a.sas", "data sdtm.dm; set raw.demog; run;\n"),
        ("b.sas", "data adam.adsl; set sdtm.dm; run;\n"),
        ("empty.sas", "\n"),
    ];
    let graph = graph_of(&files);
    let roles = klew_graph::classify(&graph, &Default::default(), &Default::default());

    let programs: Vec<_> = graph
        .entities()
        .iter()
        .filter(|e| e.kind == klew_model::EntityKind::Program && !e.is_external)
        .collect();
    for program in programs {
        assert!(
            roles.contains_key(&program.id),
            "{} has no role",
            program.name
        );
    }
}

// --------------------------------------------- deliverables, QC and impact

fn deliverable_named<'a>(
    graph: &ProjectGraph,
    all: &'a [klew_model::Deliverable],
    name: &str,
) -> &'a klew_model::Deliverable {
    all.iter()
        .find(|d| graph.entity(d.output).is_some_and(|e| e.name == name))
        .unwrap_or_else(|| panic!("no deliverable named {name}"))
}

#[test]
fn an_output_file_is_a_deliverable_and_traces_to_raw() {
    let graph = graph_of(&[
        ("a.sas", "data sdtm.dm; set raw.demog; run;\n"),
        ("b.sas", "data adam.adsl; set sdtm.dm; run;\n"),
        (
            "t.sas",
            "ods rtf file=\"out/t_14_1_1.rtf\";\nproc print data=adam.adsl; run;\nods rtf close;\n",
        ),
    ]);

    let all = klew_graph::deliverables(&graph, &Default::default());
    let rtf = deliverable_named(&graph, &all, "T_14_1_1.RTF");

    assert!(
        rtf.traceable,
        "every link is literal: {:?}",
        rtf.worst_resolution
    );

    let chain: Vec<String> = rtf
        .chain
        .iter()
        .filter_map(|link| graph.entity(link.entity))
        .map(|e| e.name.clone())
        .collect();
    assert!(chain.contains(&"RAW.DEMOG".to_string()), "chain: {chain:?}");
    assert!(chain.contains(&"ADAM.ADSL".to_string()), "chain: {chain:?}");
}

#[test]
fn a_runtime_built_name_anywhere_in_the_chain_makes_it_untraceable() {
    // The audit answer this exists to give. The output name and the program
    // are both perfectly literal — the break is one step up, and a check that
    // only looked at the deliverable itself would call this traced.
    let graph = graph_of(&[
        ("a.sas", "data adam.adtte; set &evtsrc; run;\n"),
        (
            "t.sas",
            "ods rtf file=\"out/t_km.rtf\";\nproc print data=adam.adtte; run;\nods rtf close;\n",
        ),
    ]);

    let all = klew_graph::deliverables(&graph, &Default::default());
    let rtf = deliverable_named(&graph, &all, "T_KM.RTF");

    assert!(
        !rtf.traceable,
        "the chain runs through a name built at run time"
    );
}

#[test]
fn a_terminal_dataset_is_not_a_deliverable() {
    // This test asserted the opposite, and the premise was wrong.
    //
    // ADTTE with no table built on it does ship, and it is still not a
    // deliverable: listing it under "what this study produces" beside
    // t_14_3_1_ae.rtf invites a reader to count it as a table, and on abc001
    // it put adam.advs in the results list. Terminal datasets are reported as
    // datasets, where they read as what they are (D042).
    let graph = graph_of(&[
        (
            "a.sas",
            "data adam.adsl; set sdtm.dm; run;
",
        ),
        (
            "b.sas",
            "data adam.adtte; set adam.adsl; run;
",
        ),
    ]);

    let all = klew_graph::deliverables(&graph, &Default::default());
    assert!(
        all.is_empty(),
        "this study writes no file: {:?}",
        all.iter()
            .filter_map(|d| graph.entity(d.output))
            .map(|e| e.name.clone())
            .collect::<Vec<_>>()
    );
}

#[test]
fn a_work_dataset_nothing_reads_is_not_a_deliverable() {
    // The near-miss. Scratch disappears at the end of the session and is
    // nobody's product; counting it would bury the real deliverables.
    let graph = graph_of(&[("a.sas", "data work.scratch; set raw.demog; run;\n")]);

    let all = klew_graph::deliverables(&graph, &Default::default());
    assert!(
        !all.iter().any(|d| graph
            .entity(d.output)
            .is_some_and(|e| e.name == "WORK.SCRATCH")),
        "WORK datasets are not deliverables"
    );
}

#[test]
fn a_dataset_with_an_independent_rebuild_is_covered_and_others_are_not() {
    // Coverage is "a QC program wrote its own version", not "a QC program read
    // it". Reading is what the QC program does with the SDTM domains it
    // re-derives from, and counting that marked SDTM.DM and SDTM.EX as checked
    // by a program that had only used them as inputs — a false pass on the one
    // view where a false pass is worst.
    let graph = graph_of(&[
        ("a.sas", "data adam.adsl; set sdtm.dm; run;\n"),
        ("b.sas", "data adam.advs; set sdtm.vs; run;\n"),
        (
            "qc_a.sas",
            "data qc.adsl;\n   set sdtm.dm;\nrun;\nproc compare base=adam.adsl compare=qc.adsl;\nrun;\n",
        ),
    ]);

    let roles = klew_graph::classify(
        &graph,
        &klew_graph::RoleConfig {
            qc_patterns: vec!["QC_".to_string()],
            ..Default::default()
        },
        &Default::default(),
    );
    let coverage = klew_graph::qc_coverage(&graph, &roles, &Default::default());

    let named = |n: &str| {
        coverage
            .iter()
            .find(|c| graph.entity(c.dataset).is_some_and(|e| e.name == n))
            .unwrap_or_else(|| panic!("no coverage row for {n}"))
    };

    assert!(
        !named("ADAM.ADSL").qc_programs.is_empty(),
        "qc_a.sas builds its own ADSL and compares"
    );
    assert!(
        !coverage.iter().any(
            |c| graph.entity(c.dataset).is_some_and(|e| e.name == "SDTM.DM")
                && !c.qc_programs.is_empty()
        ),
        "SDTM.DM was only an input to the QC rebuild, not the thing checked"
    );
    assert!(
        named("ADAM.ADVS").qc_programs.is_empty(),
        "nothing checks ADVS — this is the finding"
    );
}

#[test]
fn impact_names_the_programs_and_outputs_downstream() {
    let graph = graph_of(&[
        ("a.sas", "data adam.adsl; set sdtm.dm; run;\n"),
        ("b.sas", "data adam.adae; set adam.adsl; run;\n"),
        (
            "t.sas",
            "ods rtf file=\"out/t1.rtf\";\nproc print data=adam.adae; run;\nods rtf close;\n",
        ),
    ]);

    let adsl = graph
        .find(EntityKind::Dataset, "ADAM.ADSL")
        .expect("ADAM.ADSL");
    let all = klew_graph::impact(&graph);
    let row = all
        .iter()
        .find(|i| i.entity == adsl.id)
        .expect("impact for ADSL");

    let names = |ids: &[klew_model::EntityId]| -> Vec<String> {
        ids.iter()
            .filter_map(|id| graph.entity(*id))
            .map(|e| e.name.clone())
            .collect()
    };

    assert!(names(&row.downstream_programs).contains(&"B.SAS".to_string()));
    assert!(names(&row.downstream_programs).contains(&"T.SAS".to_string()));
    assert!(
        names(&row.downstream_outputs).contains(&"T1.RTF".to_string()),
        "the table whose numbers would move: {:?}",
        names(&row.downstream_outputs)
    );
}

#[test]
fn a_raw_input_has_no_impact_row_pointing_at_itself() {
    // Reachability must not include the starting entity, or every count is
    // one too high and "10 programs depend on this" is wrong.
    let graph = graph_of(&[("a.sas", "data sdtm.dm; set raw.demog; run;\n")]);

    let raw = graph
        .find(EntityKind::Dataset, "RAW.DEMOG")
        .expect("RAW.DEMOG");
    let all = klew_graph::impact(&graph);
    let row = all.iter().find(|i| i.entity == raw.id).expect("impact row");

    assert!(!row.downstream_datasets.contains(&raw.id));
}

// ------------------------------------------------- R24: the chain is a chain

#[test]
fn a_chain_lists_milestones_in_order_and_omits_work_datasets() {
    // The screen this feeds is read aloud in a meeting: "the AE table comes
    // from ADAE, which comes from SDTM.AE, which comes from RAW.AE." Scratch
    // datasets are real but are not milestones, and listing them makes the
    // sentence unreadable.
    let graph = graph_of(&[
        ("a.sas", "data sdtm.ae; set raw.ae; run;\n"),
        (
            "b.sas",
            "data work.tmp; set sdtm.ae; run;\ndata work.tmp2; set work.tmp; run;\ndata adam.adae; set work.tmp2; run;\n",
        ),
        (
            "t.sas",
            "ods rtf file=\"out/t_ae.rtf\";\nproc print data=adam.adae; run;\nods rtf close;\n",
        ),
    ]);

    let all = klew_graph::deliverables(&graph, &Default::default());
    let rtf = deliverable_named(&graph, &all, "T_AE.RTF");

    let chain: Vec<String> = rtf
        .chain
        .iter()
        .filter_map(|link| graph.entity(link.entity))
        .map(|e| e.name.clone())
        .collect();

    assert_eq!(
        chain,
        vec!["ADAM.ADAE", "SDTM.AE", "RAW.AE"],
        "milestones only, nearest first"
    );
    assert!(
        rtf.chain.iter().all(|l| l.depth >= 1),
        "depth starts at one step back from the deliverable"
    );
}

#[test]
fn two_sources_at_one_step_share_a_depth() {
    let graph = graph_of(&[
        (
            "a.sas",
            "data sdtm.lb; merge raw.labs ref.lab_units; by usubjid; run;\n",
        ),
        (
            "t.sas",
            "ods rtf file=\"out/t_lb.rtf\";\nproc print data=sdtm.lb; run;\nods rtf close;\n",
        ),
    ]);

    let all = klew_graph::deliverables(&graph, &Default::default());
    let rtf = deliverable_named(&graph, &all, "T_LB.RTF");

    let at_depth = |d: u32| -> Vec<String> {
        let mut names: Vec<String> = rtf
            .chain
            .iter()
            .filter(|l| l.depth == d)
            .filter_map(|l| graph.entity(l.entity))
            .map(|e| e.name.clone())
            .collect();
        names.sort();
        names
    };

    assert_eq!(at_depth(1), vec!["SDTM.LB"]);
    assert_eq!(
        at_depth(2),
        vec!["RAW.LABS", "REF.LAB_UNITS"],
        "both feed SDTM.LB in one step"
    );
}

#[test]
fn a_broken_chain_reports_where_it_broke() {
    // "Not traceable" is not actionable. The reader needs the line to open.
    let graph = graph_of(&[
        ("a.sas", "data adam.adtte;\n   set &evtsrc;\nrun;\n"),
        (
            "t.sas",
            "ods rtf file=\"out/t_km.rtf\";\nproc print data=adam.adtte; run;\nods rtf close;\n",
        ),
    ]);

    let all = klew_graph::deliverables(&graph, &Default::default());
    let rtf = deliverable_named(&graph, &all, "T_KM.RTF");

    assert!(!rtf.traceable);
    let at = rtf
        .break_point
        .expect("a broken chain names its break point");
    assert_eq!(at.line_start, 2, "the `set &evtsrc;` line");
}

#[test]
fn a_whole_chain_carries_no_break_point() {
    // The near miss: a traceable deliverable must not claim a break.
    let graph = graph_of(&[
        ("a.sas", "data adam.adsl; set raw.demog; run;\n"),
        (
            "t.sas",
            "ods rtf file=\"out/t_dm.rtf\";\nproc print data=adam.adsl; run;\nods rtf close;\n",
        ),
    ]);

    let all = klew_graph::deliverables(&graph, &Default::default());
    let rtf = deliverable_named(&graph, &all, "T_DM.RTF");

    assert!(rtf.traceable);
    assert_eq!(rtf.break_point, None);
}

// ------------------------------------------- R26: synthetic entities are marked

#[test]
fn a_fabricated_placeholder_is_marked_synthetic() {
    // `&outds` in two macros is two nodes, because merging them would draw an
    // edge between unrelated programs. Necessary, and not a dataset anyone
    // has — so it must be findable and excludable.
    let graph = graph_of(&[
        (
            "a.sas",
            "%macro one(outds=);\n   data &outds; set sdtm.dm; run;\n%mend one;\n",
        ),
        (
            "b.sas",
            "%macro two(outds=);\n   data &outds; set sdtm.ae; run;\n%mend two;\n",
        ),
    ]);

    let synthetic: Vec<&str> = graph
        .entities()
        .iter()
        .filter(|e| e.is_synthetic)
        .map(|e| e.name.as_str())
        .collect();

    assert_eq!(synthetic.len(), 2, "one per site: {synthetic:?}");
    assert!(
        synthetic.iter().all(|n| n.contains('@')),
        "keyed by where they appear: {synthetic:?}"
    );
}

#[test]
fn a_real_dataset_is_never_synthetic() {
    // The near miss. A resolvable name is a dataset that exists, and marking
    // it synthetic would delete it from every count in the report.
    let graph = graph_of(&[("a.sas", "data adam.adsl; set sdtm.dm; run;\n")]);

    for entity in graph.entities() {
        assert!(!entity.is_synthetic, "{} resolved and is real", entity.name);
    }
}

#[test]
fn a_partly_resolved_name_is_not_synthetic() {
    // `&out.__ls` keeps its known part as its identity — that is a real name
    // Klew read from the source, only incompletely.
    let graph = graph_of(&[("a.sas", "data &out.__ls; set sdtm.dm; run;\n")]);

    let partly: Vec<&klew_model::Entity> = graph
        .entities()
        .iter()
        .filter(|e| {
            matches!(
                e.resolution,
                klew_model::Resolution::PartiallyResolved { .. }
            )
        })
        .collect();

    assert!(!partly.is_empty(), "the fixture produces one");
    assert!(
        partly.iter().all(|e| !e.is_synthetic),
        "a partly known name is still a name from the source"
    );
}

// ------------------------------------------------------- R30: QC scope

#[test]
fn qc_coverage_covers_analysis_datasets_by_default() {
    // R30. SDTM domains are generally not independently double-programmed the
    // way ADaM datasets are, so listing five of them as unchecked buries the
    // result that matters.
    let graph = graph_of(&[
        ("01_sdtm_dm.sas", "data sdtm.dm; set raw.demog; run;\n"),
        ("02_adam_adsl.sas", "data adam.adsl; set sdtm.dm; run;\n"),
        (
            "30_qc_adsl.sas",
            "data qc.adsl; set sdtm.dm; run;\nproc compare base=adam.adsl compare=qc.adsl; run;\n",
        ),
    ]);
    let roles = klew_graph::classify(
        &graph,
        &klew_graph::RoleConfig {
            qc_patterns: vec!["QC_".to_string(), "_QC".to_string()],
            ..Default::default()
        },
        &Default::default(),
    );
    let coverage = klew_graph::qc_coverage(&graph, &roles, &Default::default());

    let named: Vec<String> = coverage
        .iter()
        .filter_map(|c| graph.entity(c.dataset))
        .map(|e| e.name.clone())
        .collect();

    assert!(
        named.iter().any(|n| n == "ADAM.ADSL"),
        "analysis datasets are in scope: {named:?}"
    );
    assert!(
        !named.iter().any(|n| n.starts_with("SDTM.")),
        "SDTM is out of scope by default: {named:?}"
    );
}

#[test]
fn a_shop_that_qcs_sdtm_can_say_so() {
    // The other half: the default is a default, not a rule about the world.
    let graph = graph_of(&[
        ("01_sdtm_dm.sas", "data sdtm.dm; set raw.demog; run;\n"),
        ("02_adam_adsl.sas", "data adam.adsl; set sdtm.dm; run;\n"),
    ]);
    let roles = klew_graph::classify(
        &graph,
        &klew_graph::RoleConfig {
            qc_patterns: vec!["QC_".to_string(), "_QC".to_string()],
            ..Default::default()
        },
        &Default::default(),
    );
    let scope = klew_graph::QcScope {
        libraries: vec!["SDTM".to_string(), "ADAM".to_string()],
    };
    let coverage = klew_graph::qc_coverage(&graph, &roles, &scope);

    let named: Vec<String> = coverage
        .iter()
        .filter_map(|c| graph.entity(c.dataset))
        .map(|e| e.name.clone())
        .collect();

    assert!(named.iter().any(|n| n == "SDTM.DM"), "{named:?}");
}

#[test]
fn a_macro_built_filename_does_not_make_the_data_untraceable() {
    // clean_study puts its output root in one macro variable, which is the
    // pattern Klew recommends. Counting that against traceability marked the
    // exemplary fixture's only deliverable untraceable while its data chain
    // was literal end to end — the tool punishing its own advice.
    //
    // `traceable` answers "does this trace back to raw data". The file's name
    // is a separate question, and the entity carries its own resolution for
    // anyone who wants it.
    let graph = graph_of(&[
        ("a.sas", "data adam.adsl; set raw.demog; run;\n"),
        (
            "t.sas",
            "%let root = %sysget(STUDY_ROOT);\nods rtf file=\"&root/tfl/t_ae.rtf\";\nproc print data=adam.adsl; run;\nods rtf close;\n",
        ),
    ]);

    let all = klew_graph::deliverables(&graph, &Default::default());
    let rtf = all
        .iter()
        .find(|d| {
            graph
                .entity(d.output)
                .is_some_and(|e| e.kind == klew_model::EntityKind::Output)
        })
        .expect("the rtf is a deliverable");

    assert!(
        rtf.traceable,
        "the data chain is literal end to end: {:?}",
        rtf.worst_resolution
    );
    assert_eq!(rtf.break_point, None, "nothing on the chain is broken");
}

/// The chain is an ordered list of steps, not a set of names.
///
/// A set of every dataset reachable upstream cannot answer "from where, to
/// what, through which program" — that information is not in a set, and it is
/// the question the whole traceability view exists to answer (D042).
#[test]
fn a_chain_reads_as_inputs_program_output_in_order() {
    let graph = graph_of(&[
        (
            "01_sdtm_lb.sas",
            "data sdtm.lb; merge raw.labs ref.lab_units; by usubjid; run;\n\
             proc sort data=sdtm.lb; by usubjid; run;\n",
        ),
        (
            "02_adam_adlb.sas",
            "data work.mid; set sdtm.lb; run;\n\
             data adam.adlb; set work.mid; run;\n",
        ),
        (
            "03_tlf_shift.sas",
            "ods rtf file=\"out/t_shift.rtf\";\nproc print data=adam.adlb; run;\nods rtf close;\n",
        ),
    ]);

    let all = klew_graph::deliverables(&graph, &Default::default());
    let rtf = deliverable_named(&graph, &all, "T_SHIFT.RTF");
    let name = |id| graph.entity(id).map(|e| e.name.clone()).unwrap_or_default();

    let written: Vec<String> = rtf.steps.iter().map(|s| name(s.output)).collect();
    assert_eq!(
        written,
        vec!["SDTM.LB", "ADAM.ADLB", "T_SHIFT.RTF"],
        "source first, ending at the deliverable"
    );

    let first = &rtf.steps[0];
    let mut inputs: Vec<String> = first.inputs.iter().map(|id| name(*id)).collect();
    inputs.sort();
    assert_eq!(inputs, vec!["RAW.LABS", "REF.LAB_UNITS"]);
    assert_eq!(name(first.program), "01_SDTM_LB.SAS");

    // `proc sort data=sdtm.lb` reads back what the program just wrote. That is
    // not provenance, and leaving it in makes the step read as though it
    // produced itself.
    for step in &rtf.steps {
        assert!(
            !step.inputs.contains(&step.output),
            "a step must not take its own output as an input"
        );
    }

    // WORK.MID is the only link inside 02_adam_adlb.sas. The program stays;
    // the scratch dataset is never named.
    for step in &rtf.steps {
        for input in &step.inputs {
            assert!(
                !name(*input).starts_with("WORK."),
                "WORK is machinery, not provenance: {}",
                name(*input)
            );
        }
    }
    assert!(
        rtf.steps
            .iter()
            .any(|s| name(s.program) == "02_ADAM_ADLB.SAS"),
        "the program survives even though its only link was a WORK dataset"
    );
}

/// The break is carried on the step where it happens, with somewhere to go.
///
/// Reported anywhere else it is a fact about the study; here it is a place to
/// open.
#[test]
fn a_broken_chain_says_which_step_broke_and_where() {
    let graph = graph_of(&[
        ("01_adam_adtte.sas", "data adam.adtte; set &evtsrc; run;\n"),
        (
            "02_figure_km.sas",
            "ods rtf file=\"out/f_km.rtf\";\nproc print data=adam.adtte; run;\nods rtf close;\n",
        ),
    ]);

    let all = klew_graph::deliverables(&graph, &Default::default());
    let rtf = deliverable_named(&graph, &all, "F_KM.RTF");
    let name = |id| graph.entity(id).map(|e| e.name.clone()).unwrap_or_default();

    let broken: Vec<_> = rtf
        .steps
        .iter()
        .filter_map(|s| s.broken.as_ref().map(|b| (name(s.program), b)))
        .collect();

    assert_eq!(broken.len(), 1, "one step breaks, not the whole chain");
    let (program, reason) = &broken[0];

    assert_eq!(program, "01_ADAM_ADTTE.SAS");
    assert_eq!(reason.raw_text, "&evtsrc");
    assert!(reason.at.line_start > 0, "and carries a line to open");
    assert!(
        !reason.why.is_empty(),
        "and says what stopped Klew, in the terms of the code"
    );
}

// ------------------------------ WORK is private to the program that filled it

/// Every program downstream of a dataset, by name.
fn programs_after(graph: &ProjectGraph, dataset: &str) -> Vec<String> {
    let start = graph.find(EntityKind::Dataset, dataset).expect(dataset);
    graph
        .lineage_forward(start.id)
        .iter()
        .filter_map(|id| graph.entity(*id))
        .filter(|e| e.kind == EntityKind::Program)
        .map(|e| e.name.clone())
        .collect()
}

/// Two programs that share nothing but the scratch name `WORK.AE0`, which each
/// fills before reading. The shape found in `tuv001_study`, where a change to
/// ADAM.ADSL was said to need SDTM.AE rebuilt.
const SHARED_SCRATCH_NAME: &[(&str, &str)] = &[
    (
        "ae.sas",
        "data work.ae0; set raw.ae; run;\ndata sdtm.ae; set work.ae0; run;\n",
    ),
    (
        "qc.sas",
        "data work.ae0; set adam.adsl; run;\ndata qc.ae; set work.ae0; run;\n",
    ),
];

#[test]
fn a_shared_scratch_name_does_not_join_two_programs() {
    let graph = graph_of(SHARED_SCRATCH_NAME);
    assert_eq!(
        programs_after(&graph, "ADAM.ADSL"),
        vec!["QC.SAS"],
        "ae.sas never touches ADSL"
    );

    let sdtm_ae = graph.find(EntityKind::Dataset, "SDTM.AE").expect("SDTM.AE");
    let sources: Vec<String> = graph
        .lineage_backward(sdtm_ae.id)
        .iter()
        .filter_map(|id| graph.entity(*id))
        .map(|e| e.name.clone())
        .collect();
    assert!(
        !sources.contains(&"ADAM.ADSL".to_string()),
        "and it is not where SDTM.AE came from: {sources:?}"
    );
    assert!(
        sources.contains(&"RAW.AE".to_string()),
        "the real source is still found through the scratch step: {sources:?}"
    );
}

#[test]
fn a_shared_scratch_name_does_not_order_two_programs() {
    // Read as a hand-off each program would wait for the other, and both would
    // be reported as having no order.
    let order = graph_of(SHARED_SCRATCH_NAME).program_run_order();
    assert!(order.undetermined.is_empty(), "{:?}", order.undetermined);
}

#[test]
fn a_real_scratch_hand_off_is_still_followed() {
    // The near miss, and the one that matters: b.sas never creates WORK.KEEP,
    // so it can only have come from another program in the session. Dropping
    // this link would leave a program off a re-run list.
    let graph = graph_of(&[
        ("a.sas", "data work.keep; set adam.adsl; run;\n"),
        ("b.sas", "data adam.adae; set work.keep; run;\n"),
    ]);
    assert_eq!(programs_after(&graph, "ADAM.ADSL"), vec!["A.SAS", "B.SAS"]);
}

#[test]
fn a_program_that_reads_the_scratch_before_replacing_it_still_depends_on_it() {
    // The first step reads what another program left; only afterwards does this
    // one write its own. `data work.x; set work.x;` is the same case in one
    // step.
    let graph = graph_of(&[
        ("a.sas", "data work.keep; set adam.adsl; run;\n"),
        (
            "b.sas",
            "data adam.adae; set work.keep; run;\ndata work.keep; set raw.x; run;\ndata adam.x; set work.keep; run;\n",
        ),
        ("c.sas", "data work.keep; set work.keep; run;\n"),
    ]);
    assert_eq!(
        programs_after(&graph, "ADAM.ADSL"),
        vec!["A.SAS", "B.SAS", "C.SAS"]
    );
}

// ----------------------------------------- QC coverage follows the comparison

/// The QC programs credited with checking `dataset`.
fn checkers_of(files: &[(&str, &str)], dataset: &str) -> Vec<String> {
    let graph = graph_of(files);
    let roles = klew_graph::classify(
        &graph,
        &klew_graph::RoleConfig {
            qc_patterns: vec!["QC_".to_string()],
            ..Default::default()
        },
        &Default::default(),
    );
    klew_graph::qc_coverage(&graph, &roles, &Default::default())
        .iter()
        .find(|c| graph.entity(c.dataset).is_some_and(|e| e.name == dataset))
        .unwrap_or_else(|| panic!("no coverage row for {dataset}"))
        .qc_programs
        .iter()
        .filter_map(|id| graph.entity(*id))
        .map(|e| e.name.clone())
        .collect()
}

const ADSL: (&str, &str) = ("adsl.sas", "data adam.adsl; set sdtm.dm; run;\n");
const ADTTE: (&str, &str) = ("adtte.sas", "data adam.adtte; set adam.adsl; run;\n");

#[test]
fn a_check_is_found_by_what_it_compares_not_by_what_it_is_called() {
    // QC.ADTTE_PFS is not called ADTTE. The comparison says what it checks,
    // through the two sorts every PROC COMPARE needs.
    let qc = (
        "qc_adtte.sas",
        "data qc.adtte_pfs; merge adam.adsl sdtm.rs; by usubjid; run;\n\
         proc sort data=adam.adtte out=work.prod; by usubjid; run;\n\
         proc sort data=qc.adtte_pfs out=work.qc; by usubjid; run;\n\
         proc compare base=work.prod compare=work.qc; run;\n",
    );
    assert_eq!(
        checkers_of(&[ADSL, ADTTE, qc], "ADAM.ADTTE"),
        ["QC_ADTTE.SAS"]
    );
    assert!(
        checkers_of(&[ADSL, ADTTE, qc], "ADAM.ADSL").is_empty(),
        "ADSL was only an input to the rebuild"
    );
}

#[test]
fn a_rebuild_kept_in_work_counts() {
    let qc = (
        "qc_adsl.sas",
        "data work.mine; set sdtm.dm; age = 1; run;\n\
         proc compare base=adam.adsl compare=work.mine; run;\n",
    );
    assert_eq!(checkers_of(&[ADSL, qc], "ADAM.ADSL"), ["QC_ADSL.SAS"]);
}

#[test]
fn comparing_a_dataset_with_itself_is_not_a_check() {
    // A false pass here is the worst thing this view can print. Both sides are
    // production ADSL, however many steps apart.
    let qc = (
        "qc_adsl.sas",
        "data work.mine; set adam.adsl; run;\n\
         proc sort data=adam.adsl out=work.prod; by usubjid; run;\n\
         proc compare base=work.prod compare=work.mine; run;\n",
    );
    assert!(checkers_of(&[ADSL, qc], "ADAM.ADSL").is_empty());
}

#[test]
fn comparing_two_datasets_nobody_rebuilt_is_not_a_check() {
    // A sorted copy is not a rebuild. Nothing here was programmed twice.
    let qc = (
        "qc_adsl.sas",
        "proc sort data=sdtm.dm out=work.dm; by usubjid; run;\n\
         proc compare base=adam.adsl compare=work.dm; run;\n",
    );
    assert!(checkers_of(&[ADSL, qc], "ADAM.ADSL").is_empty());
}

#[test]
fn a_side_built_from_several_datasets_credits_none_of_them() {
    // Which one was being checked cannot be read from the code, and guessing
    // would credit a check nobody wrote.
    let qc = (
        "qc_mix.sas",
        "data work.prod; merge adam.adsl adam.adtte; by usubjid; run;\n\
         data qc.mix; set sdtm.dm; run;\n\
         proc compare base=work.prod compare=qc.mix; run;\n",
    );
    for dataset in ["ADAM.ADSL", "ADAM.ADTTE"] {
        assert!(
            checkers_of(&[ADSL, ADTTE, qc], dataset).is_empty(),
            "{dataset}"
        );
    }
}
