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

pub trait Rule: Send + Sync {
    fn id(&self) -> RuleId;
    fn category(&self) -> FindingCategory;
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
    fn evaluate(&self, context: &AnalysisContext) -> Vec<Draft>;
}

/// A finding before ids and severity overrides are applied. Rules produce
/// these; the registry turns them into `Finding`s so numbering and
/// configuration are handled in exactly one place.
#[derive(Debug, Clone)]
pub struct Draft {
    pub title: String,
    pub detail: String,
    pub remedy: Option<String>,
    pub locations: Vec<SourceSpan>,
    pub entities: Vec<klew_model::EntityId>,
    pub evidence: Evidence,
    pub estimated_cost_hours: Option<f32>,
    /// Overrides the rule's default, for rules whose severity scales.
    pub severity: Option<Severity>,
}

pub struct DraftBuilder {
    title: String,
    detail: String,
    remedy: Option<String>,
    locations: Vec<SourceSpan>,
    entities: Vec<klew_model::EntityId>,
    evidence: Evidence,
    cost: Option<f32>,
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
            locations: vec![span],
            entities: Vec::new(),
            evidence,
            cost: None,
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

    pub fn cost_hours(mut self, hours: f32) -> Self {
        self.cost = Some(hours);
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
            locations: self.locations,
            entities: self.entities,
            evidence: self.evidence,
            estimated_cost_hours: self.cost,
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
        // Status, key and acceptance need the file table, which rules do not
        // have. The CLI fills them in once the report is being assembled.
        status: klew_model::FindingStatus::default(),
        acceptance: None,
        key: String::new(),
        severity: draft.severity.unwrap_or(severity),
        category,
        title: draft.title,
        detail: draft.detail,
        remedy: draft.remedy,
        locations: draft.locations,
        entities: draft.entities,
        evidence: draft.evidence,
        estimated_cost_hours: draft.estimated_cost_hours,
        snippet: None,
    }
}
