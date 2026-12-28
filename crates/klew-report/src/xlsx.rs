//! The Excel workbook — the surface a reviewer actually edits.
//!
//! `audit.html` is read-only, deliberately: nothing here writes back into it.
//! Review happens the way a P21 issue tracker works today — a shared file on
//! a network drive, one editor at a time, Excel's own file lock doing the
//! coordination Klew doesn't need to build. `audit.xlsx` is that file: one row
//! per finding, a Status column with a dropdown, and `klew-cli::review` reads
//! the decisions back out of it on the next run the same way it already reads
//! them out of a saved report's embedded review block.
//!
//! Every sheet here is derived from `AuditResult` alone — nothing is computed
//! specially for Excel that the HTML report doesn't already have, so the two
//! can never disagree about a number.

use std::collections::HashMap;

use rust_xlsxwriter::{
    Color, ConditionalFormatText, ConditionalFormatTextRule, DataValidation, Format, FormatAlign,
    FormatBorder, Workbook, Worksheet, XlsxError,
};

use klew_model::{
    AuditResult, Entity, EntityKind, Finding, FindingKind, ReviewStatus, Severity, SourceSpan,
};

/// The three words a reviewer picks from, in the Status dropdown. Matching
/// `REVIEW_STATES` in `viewer/app.js` — the two surfaces speak the same
/// language for the same three states on purpose.
const STATUS_WORDS: [&str; 3] = ["Open", "In review", "Closed"];

const ACCENT: u32 = 0x0E_9F_8E;
const ACCENT_DARK: u32 = 0x0B_6E_63;
const SLATE_TAB: u32 = 0x8A_8A_92;
const SLATE: u32 = 0x54_54_5C;
const HAIRLINE: u32 = 0xE4_E4_E8;

/// Renders the review workbook. Never fails on the data — `AuditResult` is
/// already validated by construction — only on something going wrong inside
/// the xlsx writer itself (out of memory, essentially).
pub fn render(audit: &AuditResult) -> Result<Vec<u8>, XlsxError> {
    let files = file_index(audit);
    let mut workbook = Workbook::new();

    summary_sheet(&mut workbook, audit)?;
    issues_sheet(&mut workbook, audit, &files)?;
    rules_sheet(&mut workbook, audit)?;
    datasets_sheet(&mut workbook, audit)?;
    programs_sheet(&mut workbook, audit)?;

    workbook.save_to_buffer()
}

fn file_index(audit: &AuditResult) -> HashMap<klew_model::FileId, &str> {
    audit
        .files
        .iter()
        .map(|f| (f.id, f.path.as_str()))
        .collect()
}

fn where_text(files: &HashMap<klew_model::FileId, &str>, span: &SourceSpan) -> String {
    let path = files.get(&span.file).copied().unwrap_or("(unknown file)");
    if span.line_start == span.line_end {
        format!("{path}:{}", span.line_start)
    } else {
        format!("{path}:{}-{}", span.line_start, span.line_end)
    }
}

// ---- Shared formatting: one look across every sheet ----

fn header_format() -> Format {
    Format::new()
        .set_bold()
        .set_font_color(Color::White)
        .set_background_color(Color::RGB(ACCENT))
        .set_align(FormatAlign::Left)
        .set_align(FormatAlign::VerticalCenter)
        .set_border(FormatBorder::Thin)
        .set_border_color(Color::RGB(ACCENT_DARK))
}

fn body_format() -> Format {
    Format::new()
        .set_text_wrap()
        .set_align(FormatAlign::Top)
        .set_border(FormatBorder::Thin)
        .set_border_color(Color::RGB(HAIRLINE))
}

fn title_format() -> Format {
    Format::new().set_bold().set_font_size(20)
}

fn label_format() -> Format {
    Format::new().set_bold().set_font_color(Color::RGB(SLATE))
}

/// Writes a header row with the shared look and freezes it below the cursor.
fn write_header(sheet: &mut Worksheet, headers: &[&str]) -> Result<(), XlsxError> {
    let format = header_format();
    for (col, title) in headers.iter().enumerate() {
        sheet.write_string_with_format(0, col as u16, *title, &format)?;
    }
    sheet.set_row_height(0, 22)?;
    sheet.set_freeze_panes(1, 0)?;
    Ok(())
}

/// Every body cell across `cols` columns gets the shared bordered, wrapped
/// format, and every row gets enough height for a wrapped line or two — set
/// once over the whole block so the look can't drift as columns are added.
fn format_body(sheet: &mut Worksheet, row_count: u32, cols: u16) -> Result<(), XlsxError> {
    if row_count == 0 || cols == 0 {
        return Ok(());
    }
    sheet.set_column_range_format(0, cols - 1, &body_format())?;
    for row in 1..=row_count {
        sheet.set_row_height(row, 32)?;
    }
    Ok(())
}

fn severity_color(s: Severity) -> (u32, u32) {
    // (background, text) — the word itself is still the primary signal; this
    // is a second channel on top of it, not instead of it.
    match s {
        Severity::Critical => (0xFC_E4_E4, 0xB3_26_1E),
        Severity::High => (0xFF_EA_D6, 0xB8_5C_00),
        Severity::Medium => (0xFF_F6_D2, 0x8A_6D_00),
        Severity::Low => (0xE3_F0_FD, 0x15_65_C0),
        Severity::Info => (0xEE_EE_F0, 0x5A_5A_60),
    }
}

fn status_color(word: &str) -> (u32, u32) {
    match word {
        "Closed" => (0xE1_F5_E9, 0x1B_7A_43),
        "In review" => (0xFF_F6_D2, 0x8A_6D_00),
        _ => (0xEE_EE_F0, 0x5A_5A_60),
    }
}

/// A `Contains`-rule conditional format: every row in `col` whose text is
/// exactly `word` gets `bg`/`fg`. `Contains` rather than an equality rule
/// because it needs no extra dependency and none of our status or severity
/// words is a substring of another, so it behaves as an exact match here.
fn color_column_by_word(
    sheet: &mut Worksheet,
    last_row: u32,
    col: u16,
    word: &str,
    bg: u32,
    fg: u32,
) -> Result<(), XlsxError> {
    let format = Format::new()
        .set_background_color(Color::RGB(bg))
        .set_font_color(Color::RGB(fg))
        .set_bold();
    let rule = ConditionalFormatText::new()
        .set_rule(ConditionalFormatTextRule::Contains(word.to_string()))
        .set_format(format);
    sheet.add_conditional_format(1, col, last_row, col, &rule)?;
    Ok(())
}

// ---- Summary: the front page ----

fn summary_sheet(workbook: &mut Workbook, audit: &AuditResult) -> Result<(), XlsxError> {
    let sheet = workbook.add_worksheet().set_name("Summary")?;
    sheet.set_tab_color(Color::RGB(ACCENT));
    sheet.set_column_width(0, 28)?;
    sheet.set_column_width(1, 62)?;

    sheet.merge_range(0, 0, 0, 1, &audit.project.name, &title_format())?;
    sheet.write_string(
        1,
        0,
        format!("Klew audit — {}", generated_at_text(audit.generated_at)),
    )?;
    sheet.write_string(2, 0, crate::CREDIT)?;

    let label = label_format();
    let mut row = 4u32;
    let line = |sheet: &mut Worksheet,
                row: &mut u32,
                text: &str,
                value: String|
     -> Result<(), XlsxError> {
        sheet.write_string_with_format(*row, 0, text, &label)?;
        sheet.write_string(*row, 1, value)?;
        *row += 1;
        Ok(())
    };

    line(sheet, &mut row, "Study root", audit.project.root.clone())?;
    line(sheet, &mut row, "Klew version", audit.klew_version.clone())?;
    line(
        sheet,
        &mut row,
        "Schema version",
        audit.schema_version.clone(),
    )?;
    row += 1;

    section(sheet, &mut row, "The study")?;
    line(
        sheet,
        &mut row,
        "Files scanned",
        audit.files.len().to_string(),
    )?;
    line(
        sheet,
        &mut row,
        "Programs",
        audit.metrics.program_count.to_string(),
    )?;
    line(
        sheet,
        &mut row,
        "Macros",
        audit.metrics.macro_count.to_string(),
    )?;
    line(
        sheet,
        &mut row,
        "Lines of code",
        audit.metrics.total_loc.to_string(),
    )?;
    line(
        sheet,
        &mut row,
        "Permanent datasets",
        audit.metrics.permanent_dataset_count.to_string(),
    )?;
    line(
        sheet,
        &mut row,
        "Resolution coverage",
        format!(
            "{:.0}% of references resolved without expanding a macro",
            audit.metrics.resolution_coverage * 100.0
        ),
    )?;
    row += 1;

    section(sheet, &mut row, "Findings")?;
    let to_fix = audit
        .findings
        .iter()
        .filter(|f| f.kind == FindingKind::Problem && !f.is_closed())
        .count();
    let in_review = audit
        .findings
        .iter()
        .filter(|f| f.status() == ReviewStatus::InReview)
        .count();
    let closed = audit
        .findings
        .iter()
        .filter(|f| f.status() == ReviewStatus::Closed)
        .count();
    let limitations = audit
        .findings
        .iter()
        .filter(|f| f.kind == FindingKind::Limitation)
        .count();
    line(sheet, &mut row, "To fix", to_fix.to_string())?;
    line(sheet, &mut row, "In review", in_review.to_string())?;
    line(sheet, &mut row, "Closed", closed.to_string())?;
    line(
        sheet,
        &mut row,
        "Klew could not follow",
        limitations.to_string(),
    )?;

    for severity in [
        Severity::Critical,
        Severity::High,
        Severity::Medium,
        Severity::Low,
        Severity::Info,
    ] {
        let count = audit
            .findings
            .iter()
            .filter(|f| f.kind == FindingKind::Problem && f.severity == severity)
            .count();
        if count == 0 {
            continue;
        }
        let (bg, fg) = severity_color(severity);
        let chip = Format::new()
            .set_background_color(Color::RGB(bg))
            .set_font_color(Color::RGB(fg))
            .set_bold()
            .set_align(FormatAlign::Center);
        sheet.write_string_with_format(row, 0, severity_word(severity), &chip)?;
        sheet.write_string(row, 1, count.to_string())?;
        row += 1;
    }
    row += 1;

    section(sheet, &mut row, "Rules")?;
    let ran = audit.checks.iter().filter(|c| c.ran).count();
    let fired = audit
        .checks
        .iter()
        .filter(|c| c.ran && c.instances > 0)
        .count();
    line(
        sheet,
        &mut row,
        "Rules run",
        format!("{ran} of {}", audit.checks.len()),
    )?;
    line(
        sheet,
        &mut row,
        "Rules that found something",
        format!("{fired} of {ran}"),
    )?;
    row += 1;

    section(sheet, &mut row, "How to review")?;
    for note in [
        "Work through the Issues sheet. Status has a dropdown: Open, In review, or Closed.",
        "Closing a row needs a Reason — the next audit refuses a close with none, the same \
         rule the report itself has always enforced.",
        "Save normally. Klew reads this file back the next time it audits the study and \
         carries every decision forward.",
    ] {
        sheet.write_string(row, 0, note)?;
        sheet.merge_range(row, 0, row, 1, note, &Format::new().set_text_wrap())?;
        row += 1;
    }

    Ok(())
}

fn section(sheet: &mut Worksheet, row: &mut u32, title: &str) -> Result<(), XlsxError> {
    let format = Format::new()
        .set_bold()
        .set_font_color(Color::RGB(ACCENT_DARK))
        .set_font_size(13);
    sheet.write_string_with_format(*row, 0, title, &format)?;
    *row += 1;
    Ok(())
}

fn generated_at_text(unix_seconds: i64) -> String {
    // No chrono here: the report's own JS does this conversion in the
    // reader's local time, which a static string in a spreadsheet cannot
    // match anyway. UTC, explicitly labelled, is the honest fixed point.
    let days = unix_seconds.div_euclid(86_400);
    let secs = unix_seconds.rem_euclid(86_400);
    let (y, m, d) = civil_date(days);
    format!(
        "{y:04}-{m:02}-{d:02} {:02}:{:02} UTC",
        secs / 3600,
        (secs % 3600) / 60
    )
}

/// Howard Hinnant's days-from-civil, inverted — the standard algorithm for
/// this, not something specific to Klew.
fn civil_date(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    (y, m, d)
}

// ---- Issues: what a reviewer actually works from ----

/// One reviewable row: a whole finding, or one of its occurrences.
struct IssueRow<'a> {
    finding: &'a Finding,
    key: &'a str,
    where_at: SourceSpan,
    label: Option<&'a str>,
    status: ReviewStatus,
    reason: &'a str,
    who: &'a str,
    date: &'a str,
}

fn issues_sheet(
    workbook: &mut Workbook,
    audit: &AuditResult,
    files: &HashMap<klew_model::FileId, &str>,
) -> Result<(), XlsxError> {
    let sheet = workbook.add_worksheet().set_name("Issues")?;
    sheet.set_tab_color(Color::RGB(ACCENT));
    let headers = [
        "Key",
        "Rule",
        "Severity",
        "Category",
        "Title",
        "Where",
        "Occurrence",
        "What Klew found",
        "What to do",
        "Status",
        "Reason",
        "Who",
        "Date",
    ];
    write_header(sheet, &headers)?;
    for (col, width) in [
        (0, 4.0),
        (1, 12.0),
        (2, 11.0),
        (3, 16.0),
        (4, 34.0),
        (5, 26.0),
        (6, 20.0),
        (7, 46.0),
        (8, 34.0),
        (9, 13.0),
        (10, 34.0),
        (11, 14.0),
        (12, 13.0),
    ] {
        sheet.set_column_width(col as u16, width)?;
    }
    // The identity column stays — round-tripping decisions on the next audit
    // run matches on it — but nobody reviewing findings needs to look at it.
    sheet.set_column_hidden(0)?;

    let mut rows: Vec<IssueRow> = audit
        .findings
        .iter()
        .filter(|f| f.kind == FindingKind::Problem)
        .flat_map(|finding| {
            if finding.instances.is_empty() {
                let review = finding.review.as_ref();
                vec![IssueRow {
                    finding,
                    key: &finding.key,
                    where_at: finding.locations.first().copied().unwrap_or(SourceSpan {
                        file: klew_model::FileId(0),
                        line_start: 0,
                        line_end: 0,
                        col_start: 0,
                        col_end: 0,
                    }),
                    label: None,
                    status: review.map_or(ReviewStatus::Open, |r| r.status),
                    reason: review.map_or("", |r| r.reason.as_str()),
                    who: review.map_or("", |r| r.who.as_str()),
                    date: review.map_or("", |r| r.date.as_str()),
                }]
            } else {
                finding
                    .instances
                    .iter()
                    .map(|instance| {
                        let review = instance.review.as_ref();
                        IssueRow {
                            finding,
                            key: &instance.key,
                            where_at: instance.at,
                            label: Some(instance.label.as_str()),
                            status: review.map_or(ReviewStatus::Open, |r| r.status),
                            reason: review.map_or("", |r| r.reason.as_str()),
                            who: review.map_or("", |r| r.who.as_str()),
                            date: review.map_or("", |r| r.date.as_str()),
                        }
                    })
                    .collect()
            }
        })
        .collect();

    // Worst first, so the sheet reads in the order a lead actually triages —
    // exactly the order `docs/RULES-CATALOG.md` and the report's own
    // checklist already use. Stable, and no tiebreak on the key itself: two
    // occurrences of the same finding stay in the order they were found in
    // rather than being reshuffled by a string compare that would put
    // occurrence 40 ahead of occurrence 5.
    rows.sort_by(|a, b| {
        b.finding
            .severity
            .cmp(&a.finding.severity)
            .then_with(|| a.finding.rule.as_str().cmp(b.finding.rule.as_str()))
    });

    for (i, row) in rows.iter().enumerate() {
        let r = (i + 1) as u32;
        sheet.write_string(r, 0, row.key)?;
        sheet.write_string(r, 1, row.finding.rule.as_str())?;
        sheet.write_string(r, 2, severity_word(row.finding.severity))?;
        sheet.write_string(r, 3, format!("{:?}", row.finding.category))?;
        sheet.write_string(r, 4, &row.finding.title)?;
        sheet.write_string(r, 5, where_text(files, &row.where_at))?;
        sheet.write_string(r, 6, row.label.unwrap_or(""))?;
        sheet.write_string(r, 7, &row.finding.detail)?;
        sheet.write_string(r, 8, row.finding.remedy.as_deref().unwrap_or(""))?;
        sheet.write_string(r, 9, status_word(row.status))?;
        sheet.write_string(r, 10, row.reason)?;
        sheet.write_string(r, 11, row.who)?;
        sheet.write_string(r, 12, row.date)?;
    }

    // Decisions that matched nothing in this run — a rule switched off, a
    // file renamed, something already fixed. `ReviewEntry`'s own doc comment
    // is the rule: "a stale entry is worth reporting and is never worth
    // deleting on the reviewer's behalf." The report and the JSON already
    // keep these; the workbook has to as well, or a decision made here
    // vanishes the moment this file becomes what the next audit reads from.
    let matched = rows.len() as u32;
    for (i, entry) in audit.reviews_unmatched.iter().enumerate() {
        let r = matched + 1 + i as u32;
        let (rule, title) = split_key(&entry.key);
        sheet.write_string(r, 0, &entry.key)?;
        sheet.write_string(r, 1, rule)?;
        sheet.write_string(r, 2, "—")?;
        sheet.write_string(r, 3, "Not in this run")?;
        sheet.write_string(r, 4, title)?;
        sheet.write_string(
            r,
            7,
            "This finding did not appear in the current audit — a rule \
                                   that stopped firing, a file that moved, or something already \
                                   fixed. The decision below is kept in case it comes back.",
        )?;
        sheet.write_string(r, 9, status_word(entry.review.status))?;
        sheet.write_string(r, 10, &entry.review.reason)?;
        sheet.write_string(r, 11, &entry.review.who)?;
        sheet.write_string(r, 12, &entry.review.date)?;
    }

    let last = matched + audit.reviews_unmatched.len() as u32;
    format_body(sheet, last, headers.len() as u16)?;

    if last > 0 {
        sheet.autofilter(0, 0, last, headers.len() as u16 - 1)?;

        let validation = DataValidation::new().allow_list_strings(&STATUS_WORDS)?;
        sheet.add_data_validation(1, 9, last, 9, &validation)?;

        for severity in [
            Severity::Critical,
            Severity::High,
            Severity::Medium,
            Severity::Low,
            Severity::Info,
        ] {
            let (bg, fg) = severity_color(severity);
            color_column_by_word(sheet, last, 2, severity_word(severity), bg, fg)?;
        }
        for word in STATUS_WORDS {
            let (bg, fg) = status_color(word);
            color_column_by_word(sheet, last, 9, word, bg, fg)?;
        }
    }

    Ok(())
}

/// `Finding::key`/`FindingInstance::key` are built as `"{rule}|{file}|{title}"`
/// — split back into (rule, title) for a row that has no live `Finding` to
/// read those from. Falls back to the whole key when it doesn't have the
/// shape a key normally has, rather than showing nothing.
fn split_key(key: &str) -> (&str, &str) {
    let mut parts = key.splitn(3, '|');
    let rule = parts.next().unwrap_or(key);
    let _file = parts.next();
    let title = parts.next().unwrap_or(key);
    (rule, title)
}

fn severity_word(s: Severity) -> &'static str {
    match s {
        Severity::Info => "Info",
        Severity::Low => "Low",
        Severity::Medium => "Medium",
        Severity::High => "High",
        Severity::Critical => "Critical",
    }
}

fn status_word(s: ReviewStatus) -> &'static str {
    match s {
        ReviewStatus::Open => STATUS_WORDS[0],
        ReviewStatus::InReview => STATUS_WORDS[1],
        ReviewStatus::Closed => STATUS_WORDS[2],
        // ReviewStatus is #[non_exhaustive] in klew-model — a future variant
        // shows up here as Open rather than failing to compile or panicking.
        _ => STATUS_WORDS[0],
    }
}

// ---- Rules: the full catalogue, fired or not ----

fn rules_sheet(workbook: &mut Workbook, audit: &AuditResult) -> Result<(), XlsxError> {
    let sheet = workbook.add_worksheet().set_name("Rules")?;
    sheet.set_tab_color(Color::RGB(SLATE_TAB));
    let headers = [
        "Rule",
        "Name",
        "Looks for",
        "Family",
        "Category",
        "Severity",
        "Ran",
        "Instances",
    ];
    write_header(sheet, &headers)?;
    for (col, width) in [
        (0, 12.0),
        (1, 32.0),
        (2, 50.0),
        (3, 10.0),
        (4, 16.0),
        (5, 11.0),
        (6, 8.0),
        (7, 10.0),
    ] {
        sheet.set_column_width(col as u16, width)?;
    }

    let mut checks: Vec<&klew_model::CheckSummary> = audit.checks.iter().collect();
    checks.sort_by(|a, b| a.rule.as_str().cmp(b.rule.as_str()));

    for (i, check) in checks.iter().enumerate() {
        let r = (i + 1) as u32;
        sheet.write_string(r, 0, check.rule.as_str())?;
        sheet.write_string(r, 1, &check.name)?;
        sheet.write_string(r, 2, &check.looks_for)?;
        sheet.write_string(r, 3, &check.family)?;
        sheet.write_string(r, 4, format!("{:?}", check.category))?;
        sheet.write_string(r, 5, severity_word(check.severity))?;
        sheet.write_string(r, 6, if check.ran { "yes" } else { "no" })?;
        sheet.write_number(r, 7, check.instances as f64)?;
    }

    let last = checks.len() as u32;
    format_body(sheet, last, headers.len() as u16)?;
    if !checks.is_empty() {
        sheet.autofilter(0, 0, last, headers.len() as u16 - 1)?;
        color_column_by_word(sheet, last, 6, "no", 0xEE_EE_F0, 0x8A_8A_92)?;
    }

    Ok(())
}

// ---- Datasets: the permanent ones — WORK is scratch, not a study fact ----

fn datasets_sheet(workbook: &mut Workbook, audit: &AuditResult) -> Result<(), XlsxError> {
    let sheet = workbook.add_worksheet().set_name("Datasets")?;
    sheet.set_tab_color(Color::RGB(SLATE_TAB));
    let headers = ["Library", "Name", "Resolution", "External"];
    write_header(sheet, &headers)?;
    for (col, width) in [(0, 14.0), (1, 30.0), (2, 24.0), (3, 10.0)] {
        sheet.set_column_width(col as u16, width)?;
    }

    // WORK is scratch, rebuilt by the next run of the program that made it —
    // not a fact about the study a reviewer needs to see, and the metrics
    // block already counts permanent and work datasets apart for exactly
    // this reason.
    let mut datasets: Vec<&Entity> = audit
        .entities
        .iter()
        .filter(|e| {
            e.kind == EntityKind::Dataset && !e.is_synthetic && !e.name.starts_with("WORK.")
        })
        .collect();
    datasets.sort_by(|a, b| a.name.cmp(&b.name));

    for (i, entity) in datasets.iter().enumerate() {
        let r = (i + 1) as u32;
        let (lib, name) = entity.name.split_once('.').unwrap_or(("", &entity.name));
        sheet.write_string(r, 0, lib)?;
        sheet.write_string(r, 1, name)?;
        sheet.write_string(r, 2, resolution_word(&entity.resolution))?;
        sheet.write_string(r, 3, if entity.is_external { "yes" } else { "no" })?;
    }

    let last = datasets.len() as u32;
    format_body(sheet, last, headers.len() as u16)?;
    if !datasets.is_empty() {
        sheet.autofilter(0, 0, last, headers.len() as u16 - 1)?;
    }

    Ok(())
}

fn resolution_word(r: &klew_model::Resolution) -> &'static str {
    match r {
        klew_model::Resolution::Literal => "Literal",
        klew_model::Resolution::ResolvedMacroVar { .. } => "Resolved via macro variable",
        klew_model::Resolution::PartiallyResolved { .. } => "Partially resolved",
        klew_model::Resolution::Unresolvable { .. } => "Unresolvable",
    }
}

// ---- Programs ----

fn programs_sheet(workbook: &mut Workbook, audit: &AuditResult) -> Result<(), XlsxError> {
    let sheet = workbook.add_worksheet().set_name("Programs")?;
    sheet.set_tab_color(Color::RGB(SLATE_TAB));
    let headers = ["Program", "Role"];
    write_header(sheet, &headers)?;
    sheet.set_column_width(0, 52.0)?;
    sheet.set_column_width(1, 16.0)?;

    let mut programs: Vec<&Entity> = audit
        .entities
        .iter()
        .filter(|e| e.kind == EntityKind::Program)
        .collect();
    // `raw_name` is the path as it appears in the study — proper case, and
    // the same string the report shows. `name` is the same path normalised
    // to uppercase for internal matching, which reads as shouting on a sheet
    // a person is meant to scan.
    programs.sort_by(|a, b| a.raw_name.cmp(&b.raw_name));

    for (i, entity) in programs.iter().enumerate() {
        let r = (i + 1) as u32;
        sheet.write_string(r, 0, &entity.raw_name)?;
        sheet.write_string(
            r,
            1,
            entity
                .role
                .map(|role| format!("{role:?}"))
                .unwrap_or_default(),
        )?;
    }

    let last = programs.len() as u32;
    format_body(sheet, last, headers.len() as u16)?;
    if !programs.is_empty() {
        sheet.autofilter(0, 0, last, headers.len() as u16 - 1)?;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use calamine::{Data, Reader, Xlsx};
    use klew_model::{
        CheckSummary, EntityId, Evidence, FileEntry, FileId, FindingId, FindingInstance,
        FindingKind, ProgramRole, Resolution, Review, ReviewEntry, RuleId,
    };

    use super::*;

    /// A skeleton `AuditResult` with every field the wrapper itself needs and
    /// nothing else — the interesting parts are pushed on afterward as real
    /// struct literals, so a missing field is a compile error here rather
    /// than a JSON string quietly failing to deserialize at runtime.
    fn skeleton() -> AuditResult {
        serde_json::from_str(
            r#"{"schema_version":"0.6.0","klew_version":"0.1.0","generated_at":1770000000,
                "project":{"root":"c:/studies/demo001","name":"demo001","file_count":1,
                           "scanned_at":0,"code_identity":"","hash_algorithm":""},
                "files":[],"entities":[],"edges":[],"findings":[],
                "metrics":{"total_loc":120,"program_count":1,"macro_count":0,
                           "resolution_coverage":0.75,"permanent_dataset_count":1,
                           "work_dataset_count":0,"step_census":{}},
                "diagnostics":[],
                "config":{"risk_weights":{},"thresholds":{},"disabled_rules":[],
                          "severity_overrides":{},"rule_ignores":{},"no_snippets":false}}"#,
        )
        .expect("a minimal audit")
    }

    fn span(file: u32, line: u32) -> SourceSpan {
        SourceSpan {
            file: FileId(file),
            line_start: line,
            line_end: line,
            col_start: 1,
            col_end: 1,
        }
    }

    /// Reads one sheet's cells into a lookup by (row, header). Row 0 is the
    /// header row, used to name the columns rather than count them by index —
    /// a column added to the sheet must not silently break every test that
    /// only cared about a different one.
    fn read_sheet(bytes: &[u8], name: &str) -> Vec<HashMap<String, String>> {
        let mut wb: Xlsx<_> =
            calamine::open_workbook_from_rs(Cursor::new(bytes)).expect("a readable workbook");
        let range = wb.worksheet_range(name).expect("the sheet exists");
        let mut rows = range.rows();
        let headers: Vec<String> = rows
            .next()
            .expect("a header row")
            .iter()
            .map(|c| c.to_string())
            .collect();
        rows.map(|row| {
            headers
                .iter()
                .cloned()
                .zip(row.iter().map(|c: &Data| c.to_string()))
                .collect()
        })
        .collect()
    }

    #[test]
    fn a_single_occurrence_finding_is_one_row() {
        let mut audit = skeleton();
        audit.findings.push(Finding {
            id: FindingId(1),
            rule: RuleId::new("DEAD001"),
            kind: FindingKind::Problem,
            review: None,
            key: "DEAD001|prog.sas|m_unused".to_string(),
            severity: Severity::Medium,
            category: klew_model::FindingCategory::Maintainability,
            title: "m_unused is never called".to_string(),
            detail: "m_unused is defined but nothing in the study calls it.".to_string(),
            remedy: Some("Delete it, or confirm it is meant for a future study.".to_string()),
            locations: vec![span(0, 42)],
            instances: vec![],
            summary: None,
            entities: vec![],
            evidence: Evidence::DeadMacro {
                name: "m_unused".to_string(),
                defined_at: span(0, 1),
            },
            snippet: None,
        });
        audit.files.push(FileEntry {
            id: FileId(0),
            path: "programs/prog.sas".to_string(),
            content_hash: String::new(),
            source: None,
        });

        let bytes = render(&audit).expect("renders");
        let rows = read_sheet(&bytes, "Issues");

        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0]["Rule"], "DEAD001");
        assert_eq!(rows[0]["Severity"], "Medium");
        assert_eq!(rows[0]["Where"], "programs/prog.sas:42");
        assert_eq!(rows[0]["Status"], "Open");
        assert_eq!(rows[0]["Key"], "DEAD001|prog.sas|m_unused");
        assert_eq!(
            rows[0]["What Klew found"],
            "m_unused is defined but nothing in the study calls it."
        );
        assert_eq!(
            rows[0]["What to do"],
            "Delete it, or confirm it is meant for a future study."
        );
    }

    #[test]
    fn a_finding_with_instances_is_one_row_per_occurrence_not_one_row_per_finding() {
        let mut audit = skeleton();
        audit.findings.push(Finding {
            id: FindingId(2),
            rule: RuleId::new("DUP001"),
            kind: FindingKind::Problem,
            review: None,
            key: "DUP001|group|9-blocks".to_string(),
            severity: Severity::Low,
            category: klew_model::FindingCategory::Maintainability,
            title: "Duplicated block".to_string(),
            detail: "detail".to_string(),
            remedy: None,
            locations: vec![span(0, 5)],
            instances: vec![
                FindingInstance {
                    at: span(0, 5),
                    label: "a.sas:5".to_string(),
                    key: "DUP001|a.sas|5".to_string(),
                    review: None,
                },
                FindingInstance {
                    at: span(0, 40),
                    label: "a.sas:40".to_string(),
                    key: "DUP001|a.sas|40".to_string(),
                    review: Some(Review {
                        status: klew_model::ReviewStatus::Closed,
                        reason: "intentional".to_string(),
                        who: "L".to_string(),
                        date: "2026-08-06".to_string(),
                    }),
                },
            ],
            summary: Some("2 of 2 occurrences".to_string()),
            entities: vec![],
            evidence: Evidence::Duplication {
                clone_group: 1,
                token_count: 40,
                occurrences: 2,
            },
            snippet: None,
        });
        audit.files.push(FileEntry {
            id: FileId(0),
            path: "programs/a.sas".to_string(),
            content_hash: String::new(),
            source: None,
        });

        let bytes = render(&audit).expect("renders");
        let rows = read_sheet(&bytes, "Issues");

        assert_eq!(
            rows.len(),
            2,
            "two occurrences, not one row for the finding"
        );
        assert_eq!(rows[0]["Key"], "DUP001|a.sas|5");
        assert_eq!(rows[0]["Status"], "Open");
        assert_eq!(rows[1]["Key"], "DUP001|a.sas|40");
        assert_eq!(rows[1]["Status"], "Closed");
        assert_eq!(rows[1]["Reason"], "intentional");
    }

    #[test]
    fn issues_are_sorted_worst_first() {
        let mut audit = skeleton();
        for (rule, severity) in [
            ("LOW001", Severity::Low),
            ("CRIT001", Severity::Critical),
            ("MED001", Severity::Medium),
        ] {
            audit.findings.push(Finding {
                id: FindingId(audit.findings.len() as u32 + 1),
                rule: RuleId::new(rule),
                kind: FindingKind::Problem,
                review: None,
                key: format!("{rule}|a.sas|x"),
                severity,
                category: klew_model::FindingCategory::Maintainability,
                title: rule.to_string(),
                detail: "detail".to_string(),
                remedy: None,
                locations: vec![span(0, 1)],
                instances: vec![],
                summary: None,
                entities: vec![],
                evidence: Evidence::ExternalInclude {
                    target: "x".to_string(),
                },
                snippet: None,
            });
        }

        let bytes = render(&audit).expect("renders");
        let rows = read_sheet(&bytes, "Issues");

        assert_eq!(rows[0]["Rule"], "CRIT001");
        assert_eq!(rows[1]["Rule"], "MED001");
        assert_eq!(rows[2]["Rule"], "LOW001");
    }

    #[test]
    fn the_rules_sheet_lists_every_check_run_or_not() {
        let mut audit = skeleton();
        audit.checks.push(CheckSummary {
            rule: RuleId::new("RISK006"),
            name: "Run order contradicts the driver".to_string(),
            looks_for: "looks for".to_string(),
            family: "RISK".to_string(),
            category: klew_model::FindingCategory::Risk,
            severity: Severity::High,
            instances: 0,
            ran: false,
            skipped_because: Some("no driver program found".to_string()),
            unmatched_ignores: vec![],
        });

        let bytes = render(&audit).expect("renders");
        let rows = read_sheet(&bytes, "Rules");

        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0]["Rule"], "RISK006");
        assert_eq!(rows[0]["Ran"], "no");
        assert_eq!(rows[0]["Instances"], "0");
    }

    #[test]
    fn the_datasets_sheet_splits_library_from_name() {
        let mut audit = skeleton();
        audit.entities.push(Entity {
            id: EntityId(1),
            kind: EntityKind::Dataset,
            name: "ADAM.ADSL".to_string(),
            raw_name: "adsl".to_string(),
            resolution: Resolution::Literal,
            defined_at: None,
            is_external: false,
            is_synthetic: false,
            role: None,
            params: vec![],
            value_count: None,
            stage: None,
            metrics: None,
        });

        let bytes = render(&audit).expect("renders");
        let rows = read_sheet(&bytes, "Datasets");

        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0]["Library"], "ADAM");
        assert_eq!(rows[0]["Name"], "ADSL");
    }

    #[test]
    fn work_datasets_are_excluded_they_are_scratch_not_a_study_fact() {
        let mut audit = skeleton();
        for name in ["WORK.TEMP1", "ADAM.ADSL"] {
            audit.entities.push(Entity {
                id: EntityId(audit.entities.len() as u32 + 1),
                kind: EntityKind::Dataset,
                name: name.to_string(),
                raw_name: name.to_string(),
                resolution: Resolution::Literal,
                defined_at: None,
                is_external: false,
                is_synthetic: false,
                role: None,
                params: vec![],
                value_count: None,
                stage: None,
                metrics: None,
            });
        }

        let bytes = render(&audit).expect("renders");
        let rows = read_sheet(&bytes, "Datasets");

        assert_eq!(rows.len(), 1, "WORK.TEMP1 must not appear");
        assert_eq!(rows[0]["Name"], "ADSL");
    }

    #[test]
    fn synthetic_entities_are_excluded_the_same_way_the_html_report_excludes_them() {
        let mut audit = skeleton();
        audit.entities.push(Entity {
            id: EntityId(1),
            kind: EntityKind::Dataset,
            name: "&OUT".to_string(),
            raw_name: "&out".to_string(),
            resolution: Resolution::Unresolvable {
                raw_text: "&out".to_string(),
                reason: klew_model::UnresolvableReason::RuntimeMacroVariable,
            },
            defined_at: None,
            is_external: false,
            is_synthetic: true,
            role: None,
            params: vec![],
            value_count: None,
            stage: None,
            metrics: None,
        });

        let bytes = render(&audit).expect("renders");
        let rows = read_sheet(&bytes, "Datasets");

        assert!(rows.is_empty(), "a synthetic entity is not a real dataset");
    }

    #[test]
    fn the_programs_sheet_shows_the_path_as_written_and_its_role() {
        let mut audit = skeleton();
        audit.entities.push(Entity {
            id: EntityId(1),
            kind: EntityKind::Program,
            name: "PGM/SDTM/DM.SAS".to_string(),
            raw_name: "pgm/sdtm/dm.sas".to_string(),
            resolution: Resolution::Literal,
            defined_at: None,
            is_external: false,
            is_synthetic: false,
            role: Some(ProgramRole::Production),
            params: vec![],
            value_count: None,
            stage: None,
            metrics: None,
        });

        let bytes = render(&audit).expect("renders");
        let rows = read_sheet(&bytes, "Programs");

        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0]["Role"], "Production");
        // The path as written in the study, not the uppercased matching key
        // — a sheet somebody reads should not shout.
        assert_eq!(rows[0]["Program"], "pgm/sdtm/dm.sas");
    }

    #[test]
    fn a_decision_that_matches_nothing_this_run_still_gets_a_row() {
        // The exact bug a real run caught: a rule stops firing, or a file
        // moves, and the decision about it used to vanish the moment the
        // workbook — not the report — became what the next run read from.
        // `ReviewEntry`'s own doc comment is the rule this enforces: never
        // worth deleting on the reviewer's behalf.
        let mut audit = skeleton();
        audit.reviews_unmatched.push(ReviewEntry {
            key: "RISK001|adhoc/old.sas|11 other places depend on ADAM.ADAE".to_string(),
            review: Review {
                status: klew_model::ReviewStatus::Closed,
                reason: "The fan-in is the design, not a defect.".to_string(),
                who: "Biostatistics Lead".to_string(),
                date: "2024-03-11".to_string(),
            },
        });

        let bytes = render(&audit).expect("renders");
        let rows = read_sheet(&bytes, "Issues");

        assert_eq!(rows.len(), 1, "the stale decision must still be a row");
        assert_eq!(rows[0]["Rule"], "RISK001");
        assert_eq!(rows[0]["Status"], "Closed");
        assert_eq!(rows[0]["Reason"], "The fan-in is the design, not a defect.");
        assert_eq!(rows[0]["Who"], "Biostatistics Lead");
        assert_eq!(
            rows[0]["Key"],
            "RISK001|adhoc/old.sas|11 other places depend on ADAM.ADAE"
        );
    }

    #[test]
    fn the_summary_sheet_names_the_study() {
        let audit = skeleton();
        let bytes = render(&audit).expect("renders");

        let mut wb: Xlsx<_> =
            calamine::open_workbook_from_rs(Cursor::new(bytes)).expect("a readable workbook");
        let range = wb.worksheet_range("Summary").expect("the sheet exists");
        let found = range.rows().any(|row| row.iter().any(|c| c == "demo001"));
        assert!(
            found,
            "the study name appears somewhere on the summary sheet"
        );
        // A condition of the licence (LICENSE, Part 2).
        assert!(
            range.rows().any(|row| row
                .iter()
                .any(|c| c.to_string().contains("Hrach Gevorgyan"))),
            "the author is named on the summary sheet"
        );
    }
}
