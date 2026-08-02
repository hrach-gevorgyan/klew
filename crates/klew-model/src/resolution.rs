use serde::{Deserialize, Serialize};

use crate::span::SourceSpan;

/// How confidently a name was determined without expanding macros.
/// The core honesty mechanism — see `DECISIONS.md` D004.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum Resolution {
    /// Name known exactly: `data adsl;`
    Literal,
    /// Resolved from a statically visible `%let` or macro parameter.
    ResolvedMacroVar {
        source: SourceSpan,
        resolved_from: String,
    },
    /// Part of the name known: `&prefix._adsl` → `_ADSL` known.
    PartiallyResolved {
        known_part: String,
        raw_text: String,
    },
    /// Computed at runtime.
    Unresolvable {
        raw_text: String,
        reason: UnresolvableReason,
    },
}

/// Why a reference could not be resolved. Carried so `TRACE001` can explain the
/// gap rather than merely report it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub enum UnresolvableReason {
    RuntimeMacroVariable,
    CallSymput,
    SysfuncComputed,
    ConditionalAssignment,
    UnknownMacroVariable,
    Other,
}
