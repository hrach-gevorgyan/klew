//! The extension point: a rule reads the context and emits findings.
//!
//! Two invariants hold for every rule, enforced here rather than trusted to
//! each implementation:
//!
//!   - **Every finding carries a span** (`CONSTRAINTS.md` C5). A finding
//!     without a location is a bug, not a minor omission, so
//!     [`FindingBuilder`] cannot produce one.
//!   - **Detail text is a template over structured evidence.** The same input
//!     always produces the same string; nothing is free prose.

use klew_model::{
    Evidence, Finding, FindingCategory, FindingId, FindingKind, RuleId, Severity, SourceSpan,
};

use crate::context::AnalysisContext;

/// How a rule's findings collapse into cards.
///
/// The question is what a reader treats as one decision. Ten hardcoded paths
/// in one setup file is one afternoon's work and one card; nine programs
/// missing a header is one convention to agree and one card; two circular
/// dependencies are two separate problems and two cards.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Aggregation {
    /// Each finding stands alone. For rules where every occurrence is its own
    /// decision — a dependency cycle, a driver ordering fault, a duplicated
    /// block that already spans its own occurrences.
    None,
    /// One card per file. For findings *inside* a file, where the file is what
    /// someone opens to fix them.
    PerFile,
    /// One card for the rule. For findings *about* whole files, where the
    /// occurrences are the files themselves and listing them separately says
    /// the same sentence once per program.
    PerRule,
}

pub trait Rule: Send + Sync {
    fn id(&self) -> RuleId;
    /// What this check is called on screen, in words a study lead reads
    /// without asking. "Macros that nothing calls", not "DEAD001".
    ///
    /// Required, with no default, so a new rule cannot reach a report without
    /// one. The ID is for filing a ticket; it was never a name.
    fn name(&self) -> &'static str;
    /// One line saying what the check looks for, in the same register — the
    /// answer to "what does this one actually do?".
    fn looks_for(&self) -> &'static str;
    fn category(&self) -> FindingCategory;
    /// How this rule's findings collapse. See [`Aggregation`].
    fn aggregation(&self) -> Aggregation {
        Aggregation::None
    }
    /// The **plural** noun phrase an aggregated card counts: "hardcoded
    /// paths", "macros nothing calls". Only read when `aggregation()` is not
    /// `None`, and only for a card standing for more than one occurrence.
    ///
    /// Plural rather than singular because these are noun phrases, and adding
    /// an `s` to one gives "dataset read repeatedlys". English inflects the
    /// head noun, not the end of the phrase, and no rule of thumb finds the
    /// head reliably — so the rule states it.
    fn thing(&self) -> &'static str {
        ""
    }
    /// Used unless `klew.toml` overrides it.
    fn default_severity(&self) -> Severity;
    /// Rules the catalog says ship disabled return false.
    fn enabled_by_default(&self) -> bool {
        true
    }
    /// Whether this rule reports a defect or a limit of the analysis. The two
    /// are presented separately in the report, because a list that mixes
    /// "delete this dead macro" with "I could not follow this name" reads as
    /// noise and gets ignored wholesale.
    fn kind(&self) -> FindingKind {
        FindingKind::Problem
    }
    /// One observation over the whole aggregated set, when the rule has one
    /// worth making.
    ///
    /// Counting is not the same as concluding. "16 macros nothing calls" is a
    /// number; "m_legacy.sas is entirely unused — 5 of 5" tells a reader
    /// which file to delete. Only reached for cards standing for more than
    /// one occurrence, and most rules have nothing to add.
    fn summary(
        &self,
        _instances: &[klew_model::FindingInstance],
        _context: &AnalysisContext,
    ) -> Option<String> {
        None
    }

    fn evaluate(&self, context: &AnalysisContext) -> Vec<Draft>;

    /// Why this rule cannot be applied to this study, if it cannot.
    ///
    /// `None` means it ran. Anything else is reported as a skip rather than
    /// a pass, because "we looked and it is fine" and "we could not look"
    /// are different sentences and only one of them is evidence.
    fn cannot_check(&self, _context: &AnalysisContext) -> Option<String> {
        None
    }
}

/// A finding before ids and severity overrides are applied. Rules produce
/// these; the registry turns them into `Finding`s so numbering and
/// configuration are handled in exactly one place.
#[derive(Debug, Clone)]
pub struct Draft {
    pub title: String,
    pub detail: String,
    pub remedy: Option<String>,
    /// Short label distinguishing this occurrence when the rule aggregates —
    /// the path, the macro name, the program. Ignored otherwise.
    pub instance_label: Option<String>,
    pub locations: Vec<SourceSpan>,
    pub entities: Vec<klew_model::EntityId>,
    pub evidence: Evidence,
    /// Overrides the rule's default, for rules whose severity scales.
    pub severity: Option<Severity>,
}

pub struct DraftBuilder {
    title: String,
    detail: String,
    remedy: Option<String>,
    instance_label: Option<String>,
    locations: Vec<SourceSpan>,
    entities: Vec<klew_model::EntityId>,
    evidence: Evidence,
    severity: Option<Severity>,
}

impl DraftBuilder {
    /// A draft always starts from a location, because there is no valid
    /// finding without one.
    pub fn at(span: SourceSpan, evidence: Evidence) -> Self {
        DraftBuilder {
            title: String::new(),
            detail: String::new(),
            remedy: None,
            instance_label: None,
            locations: vec![span],
            entities: Vec::new(),
            evidence,
            severity: None,
        }
    }

    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = title.into();
        self
    }

    pub fn detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = detail.into();
        self
    }

    /// What the reader should actually do. Phrased as an instruction, not as a
    /// restatement of the problem.
    pub fn remedy(mut self, remedy: impl Into<String>) -> Self {
        self.remedy = Some(remedy.into());
        self
    }

    /// The short label this occurrence carries inside an aggregated card.
    pub fn labelled(mut self, label: impl Into<String>) -> Self {
        self.instance_label = Some(label.into());
        self
    }

    pub fn also_at(mut self, span: SourceSpan) -> Self {
        self.locations.push(span);
        self
    }

    pub fn about(mut self, entity: klew_model::EntityId) -> Self {
        self.entities.push(entity);
        self
    }

    pub fn about_all(mut self, entities: impl IntoIterator<Item = klew_model::EntityId>) -> Self {
        self.entities.extend(entities);
        self
    }

    pub fn severity(mut self, severity: Severity) -> Self {
        self.severity = Some(severity);
        self
    }

    pub fn build(self) -> Draft {
        Draft {
            title: self.title,
            detail: self.detail,
            remedy: self.remedy,
            instance_label: self.instance_label,
            locations: self.locations,
            entities: self.entities,
            evidence: self.evidence,
            severity: self.severity,
        }
    }
}

/// Turns a draft into a finding. Only the registry calls this.
pub(crate) fn finalize(
    draft: Draft,
    id: FindingId,
    rule: RuleId,
    category: FindingCategory,
    severity: Severity,
    kind: FindingKind,
) -> Finding {
    Finding {
        id,
        rule,
        kind,
        // The key, and the review keyed by it, need the file table — which
        // rules do not have. The CLI fills both in once the report is being
        // assembled.
        review: None,
        key: String::new(),
        severity: draft.severity.unwrap_or(severity),
        category,
        title: draft.title,
        detail: draft.detail,
        remedy: draft.remedy,
        locations: draft.locations,
        instances: Vec::new(),
        // Filled by the registry, which is where aggregation happens.
        summary: None,
        entities: draft.entities,
        evidence: draft.evidence,
        snippet: None,
    }
}
