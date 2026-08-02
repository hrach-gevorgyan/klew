use std::borrow::Cow;

use serde::{Deserialize, Serialize};

/// Index into [`crate::AuditResult::files`]. Paths appear once in the output,
/// not on every span.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct FileId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct EntityId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct FindingId(pub u32);

/// Stable rule identifier, e.g. `"DUP001"`.
///
/// `DATA-MODEL.md` specifies `&'static str`, but the model must deserialize
/// from `audit.json`, where the string is owned. `Cow` keeps rule constants
/// allocation-free (`RuleId::new("DUP001")` is const) while allowing an owned
/// value on the read path.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct RuleId(pub Cow<'static, str>);

impl RuleId {
    pub const fn new(id: &'static str) -> Self {
        RuleId(Cow::Borrowed(id))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}
