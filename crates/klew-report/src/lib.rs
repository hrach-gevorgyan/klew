//! `audit.json` and a self-contained `audit.html`.
//!
//! The JSON is a versioned public contract (`CONSTRAINTS.md` C9): it is what
//! the viewer reads, and what anything anyone builds later will read. The HTML
//! is that same JSON inlined next to a stylesheet and a script, so the report
//! opens from a `file://` path with the network off and shows the same numbers
//! six months later.

mod assemble;
mod bands;
mod html;
mod xlsx;

pub use assemble::{build, ReportInput};
pub use html::render as render_html;
pub use xlsx::render as render_xlsx;

use klew_model::AuditResult;

/// Who made this, on everything Klew hands to a person. Keeping it there is a
/// condition of the licence (LICENSE, Part 2).
pub const CREDIT: &str = "Klew © 2026 Hrach Gevorgyan · github.com/hrach-gevorgyan/klew";

/// Pretty-printed, because a contract people diff should be readable.
pub fn render_json(audit: &AuditResult) -> Result<String, serde_json::Error> {
    serde_json::to_string_pretty(audit)
}
