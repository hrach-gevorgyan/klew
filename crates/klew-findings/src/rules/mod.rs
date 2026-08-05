//! Every rule Klew ships. Adding a check means adding a rule here, not
//! changing anything else — that is the point of the registry.

pub mod documentation;
pub mod driver;
pub mod efficiency;
pub mod formats;
pub mod integrity;
pub mod logs;
pub mod maintainability;
pub mod practice;
pub mod risk;
pub mod run_evidence;
pub mod safeguards;
pub mod statements;
pub mod traceability;

use crate::rule::Rule;

/// In catalog order, which is also the order they appear in the docs.
pub fn all() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(traceability::UnresolvableReference),
        Box::new(traceability::ExternalInclude),
        Box::new(traceability::UndefinedMacro),
        Box::new(traceability::ExternalInput),
        Box::new(traceability::GeneratedCode),
        Box::new(risk::SinglePointOfFailure),
        Box::new(risk::ComplexityHotspot),
        Box::new(risk::CircularDependency),
        Box::new(risk::StaleComplexProgram),
        Box::new(risk::UnparseableProgram),
        Box::new(driver::DriverOrder),
        Box::new(maintainability::DuplicatedBlock),
        Box::new(maintainability::NearDuplicateBlock),
        Box::new(maintainability::DeadMacro),
        Box::new(maintainability::OrphanedOutput),
        Box::new(driver::UnreachableProgram),
        Box::new(maintainability::HardcodedPath),
        Box::new(maintainability::HardcodedSubject),
        Box::new(maintainability::ExcessiveParameters),
        Box::new(maintainability::DeepNesting),
        Box::new(efficiency::RedundantSort),
        Box::new(documentation::MissingHeader),
        Box::new(documentation::UndocumentedMacro),
        Box::new(documentation::LowCommentRatio),
        Box::new(safeguards::SourceOverwritten),
        Box::new(safeguards::MultipleWriters),
        Box::new(safeguards::MergeWithoutBy),
        Box::new(safeguards::MergeWithoutIn),
        Box::new(safeguards::QcIndependence),
        Box::new(practice::InconsistentOptions),
        Box::new(integrity::SuppressedLogging),
        Box::new(integrity::ImplicitDatasetReference),
        Box::new(integrity::ReadBeforeWrite),
        Box::new(practice::WeakCompare),
        Box::new(practice::UncheckedCompare),
        Box::new(logs::LogErrors),
        Box::new(logs::LogNotes),
        Box::new(run_evidence::MissingLog),
        Box::new(run_evidence::MissingListing),
        Box::new(run_evidence::OrphanedArtifact),
        Box::new(run_evidence::EmptyArtifact),
        Box::new(run_evidence::EmptyProgram),
        Box::new(run_evidence::MissingDeliverable),
        Box::new(run_evidence::UnexplainedOutput),
        Box::new(formats::DuplicateFormat),
        Box::new(formats::UndefinedFormat),
    ]
}
