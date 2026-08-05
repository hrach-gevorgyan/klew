//! Reading statements back out of the token stream.
//!
//! Klew does not build an AST (D003), so a rule that needs the *shape* of a
//! statement rather than the facts extracted from it reads the tokens here.
//! Kept in one place so two rules asking the same question get the same
//! answer.

use klew_lexer::TokenKind;
use klew_model::SourceSpan;
use klew_sas::BlockKind;

use crate::context::ProgramView;

/// One `MERGE` statement, as written.
pub struct Merge {
    /// The datasets being merged, in source order.
    pub datasets: Vec<String>,
    /// How many of them carry `IN=`.
    pub in_count: usize,
    /// Whether the data step containing it has a `BY`.
    pub has_by: bool,
    pub at: SourceSpan,
}

/// Every `MERGE` in a program, with enough of its shape to judge it.
///
/// `BY` is looked for across the whole data step rather than adjacent to the
/// merge, because that is where SAS looks: the statements may be separated by
/// others and it still applies.
pub fn merges_in(program: &ProgramView) -> Vec<Merge> {
    let source = &program.lexed.source;
    let tokens = &program.lexed.tokens;
    let mut out = Vec::new();

    for block in &program.parsed.blocks {
        if block.kind != BlockKind::DataStep {
            continue;
        }
        let range = block.tokens.start as usize..(block.tokens.end as usize).min(tokens.len());
        let Some(step) = tokens.get(range.clone()) else {
            continue;
        };

        let has_by = step.iter().enumerate().any(|(i, t)| {
            t.text(source).eq_ignore_ascii_case("by") && at_statement_start(step, i, source)
        });

        let mut i = 0;
        while i < step.len() {
            if !step[i].text(source).eq_ignore_ascii_case("merge")
                || !at_statement_start(step, i, source)
            {
                i += 1;
                continue;
            }

            let mut datasets: Vec<String> = Vec::new();
            let mut in_count = 0;
            let mut j = i + 1;
            let mut depth = 0usize;

            while j < step.len() && step[j].kind != TokenKind::Semicolon {
                let text = step[j].text(source);
                if text == "(" {
                    depth += 1;
                    // A dataset option list. `in=` inside it names the flag
                    // that says which side a record came from.
                    let mut k = j + 1;
                    let mut nested = 1usize;
                    while k < step.len() && nested > 0 {
                        let inner = step[k].text(source);
                        if inner == "(" {
                            nested += 1;
                        } else if inner == ")" {
                            nested -= 1;
                        } else if inner.eq_ignore_ascii_case("in") {
                            in_count += 1;
                        }
                        k += 1;
                    }
                } else if text == ")" {
                    depth = depth.saturating_sub(1);
                } else if depth == 0 && step[j].kind == TokenKind::Word {
                    // `lib.name` arrives as three tokens.
                    let mut name = text.to_string();
                    if step.get(j + 1).map(|t| t.text(source)) == Some(".") {
                        if let Some(member) = step.get(j + 2) {
                            name = format!("{name}.{}", member.text(source));
                            j += 2;
                        }
                    }
                    datasets.push(klew_sas::normalize_dataset(&name));
                }
                j += 1;
            }

            if !datasets.is_empty() {
                out.push(Merge {
                    datasets,
                    in_count,
                    has_by,
                    at: step[i].span,
                });
            }
            i = j + 1;
        }
    }

    out
}

/// Whether the token at `index` begins a statement.
///
/// Only a semicolon ends one, and the first significant token of the step
/// begins one. Without this, the `merge` in `if merge_flag = 1` would be read
/// as a MERGE statement.
fn at_statement_start(tokens: &[klew_lexer::Token], index: usize, source: &str) -> bool {
    let mut i = index;
    while i > 0 {
        i -= 1;
        if tokens[i].is_trivia() {
            continue;
        }
        return tokens[i].kind == TokenKind::Semicolon;
    }
    let _ = source;
    true
}

/// One `OPTIONS` statement setting, as written.
pub struct OptionSetting {
    /// Uppercased option name, without its value.
    pub name: String,
    /// The value, uppercased, or empty for a bare switch like `NODATE`.
    pub value: String,
    pub at: SourceSpan,
}

/// Every global option set anywhere in a program.
///
/// `OPTIONS` is not a step, so these are read from the token stream directly
/// rather than from blocks. A bare `NOTES` and `MISSING=' '` are both settings
/// and both matter — one changes what the log records, the other changes what
/// every table after it prints.
pub fn options_in(program: &ProgramView) -> Vec<OptionSetting> {
    let source = &program.lexed.source;
    let tokens = &program.lexed.tokens;
    let mut out = Vec::new();

    let mut i = 0;
    while i < tokens.len() {
        if !tokens[i].text(source).eq_ignore_ascii_case("options")
            || !at_statement_start(tokens, i, source)
        {
            i += 1;
            continue;
        }

        let mut j = i + 1;
        while j < tokens.len() && tokens[j].kind != TokenKind::Semicolon {
            if tokens[j].is_trivia() || tokens[j].kind != TokenKind::Word {
                j += 1;
                continue;
            }
            let name = tokens[j].text(source).to_ascii_uppercase();
            let mut value = String::new();

            // `missing = ' '` — the value may be several tokens away.
            let next = (j + 1..tokens.len()).find(|k| !tokens[*k].is_trivia());
            if let Some(eq) = next {
                if tokens[eq].text(source) == "=" {
                    if let Some(v) = (eq + 1..tokens.len()).find(|k| !tokens[*k].is_trivia()) {
                        value = tokens[v].text(source).to_ascii_uppercase();
                        j = v;
                    }
                }
            }

            out.push(OptionSetting {
                name,
                value,
                at: tokens[j].span,
            });
            j += 1;
        }
        i = j + 1;
    }

    out
}

/// `proc printto log=…;` — the log sent somewhere else.
///
/// A more complete way of switching the log off than any option, and the one
/// GPP021 could not see: `options nonotes` thins the log, `proc printto log=`
/// removes it. Whatever the run did afterwards, there is no record of it.
///
/// A bare `proc printto;` is the opposite — it restores the default
/// destination, which is how a program *ends* a redirect. Firing on that would
/// flag the fix rather than the fault, so only a `log=` counts.
pub fn log_redirects(program: &ProgramView) -> Vec<SourceSpan> {
    let restores = log_restores(program);

    printto_targets(program)
        .into_iter()
        .filter(|target| target.stream == PrintToStream::Log)
        // A redirect the program puts back is not a run with no log. It is a
        // programmer keeping one noisy step out of the reviewer's way, which
        // is what a good study does:
        //
        //     proc printto log = "&root/logs/detail.log" new;  run;
        //     proc freq ...;                                   run;
        //     proc printto;                                    run;
        //
        // Only a restore *after* the redirect counts. One before it happened
        // when there was nothing to put back.
        .filter(|target| !restores.iter().any(|r| r.line_start > target.at.line_start))
        .map(|target| target.at)
        .collect()
}

/// Where a program puts the log back.
///
/// A bare `proc printto;` — no `log=`, no `print=` — resets both destinations
/// to default. `proc printto print=x;` sets the listing and leaves the log
/// exactly where it was, so it does not restore anything.
fn log_restores(program: &ProgramView) -> Vec<SourceSpan> {
    let source = &program.lexed.source;
    let tokens = &program.lexed.tokens;
    let mut out = Vec::new();

    for block in &program.parsed.blocks {
        let BlockKind::ProcStep { name } = &block.kind else {
            continue;
        };
        if !name.eq_ignore_ascii_case("PRINTTO") {
            continue;
        }
        let range = block.tokens.start as usize..(block.tokens.end as usize).min(tokens.len());
        let Some(step) = tokens.get(range) else {
            continue;
        };

        let names_a_destination = step.iter().enumerate().any(|(i, token)| {
            let word = token.text(source);
            (word.eq_ignore_ascii_case("log") || word.eq_ignore_ascii_case("print"))
                && (i + 1..step.len())
                    .find(|k| !step[*k].is_trivia())
                    .is_some_and(|k| step[k].text(source) == "=")
        });

        if !names_a_destination {
            out.push(block.span);
        }
    }

    out
}

/// Which output stream a `proc printto` sends somewhere else.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrintToStream {
    /// `log=` — the run's log.
    Log,
    /// `print=` — the listing, where `PROC COMPARE` writes what differed.
    Print,
}

/// A destination a program names for its own output.
pub struct PrintToTarget {
    pub stream: PrintToStream,
    /// The filename as written, quotes stripped. May contain `&macro` text —
    /// the caller decides what it can do with that.
    pub path: String,
    pub at: SourceSpan,
}

/// `proc printto log=… print=…;` — the output this program names for itself.
///
/// Read once and used twice. GPP021 asks whether the log went somewhere the
/// run cannot be seen; RUN001 and RUN002 ask which file on disk belongs to
/// this program. Both questions are answered by the same statement, and
/// answering them separately is how RUN001 came to report "has no log" about a
/// program whose log was sitting in the folder under the name the program
/// itself had chosen.
///
/// A bare `proc printto;` names nothing — it restores the default destination,
/// which is how a program *ends* a redirect — so it yields no target.
pub fn printto_targets(program: &ProgramView) -> Vec<PrintToTarget> {
    let source = &program.lexed.source;
    let tokens = &program.lexed.tokens;
    let mut out = Vec::new();

    for block in &program.parsed.blocks {
        let BlockKind::ProcStep { name } = &block.kind else {
            continue;
        };
        if !name.eq_ignore_ascii_case("PRINTTO") {
            continue;
        }
        let range = block.tokens.start as usize..(block.tokens.end as usize).min(tokens.len());
        let Some(step) = tokens.get(range) else {
            continue;
        };

        for (i, token) in step.iter().enumerate() {
            let word = token.text(source);
            let stream = if word.eq_ignore_ascii_case("log") {
                PrintToStream::Log
            } else if word.eq_ignore_ascii_case("print") {
                PrintToStream::Print
            } else {
                continue;
            };

            // `log` has to be an option name, not a destination: `printto
            // log;` and `file log;` both mention it and neither redirects.
            let mut after = (i + 1..step.len()).filter(|k| !step[*k].is_trivia());
            let Some(equals) = after.next().filter(|k| step[*k].text(source) == "=") else {
                continue;
            };
            let _ = equals;

            // The value may be quoted or a bare fileref. Only a quoted path
            // names a file this code can look for on disk; a fileref was
            // resolved by a `filename` statement Klew does not follow, so the
            // target is recorded with an empty path and claims nothing.
            let path = after
                .next()
                .and_then(|k| step.get(k))
                .filter(|t| matches!(t.kind, TokenKind::Str { .. }))
                .map(|t| {
                    t.text(source)
                        .trim_matches(|c| c == '"' || c == '\'')
                        .to_string()
                })
                .unwrap_or_default();

            out.push(PrintToTarget {
                stream,
                path,
                at: block.span,
            });
        }
    }

    out
}

/// A `PROC SQL` query whose `FROM` lists two tables with nothing relating them.
///
/// `from a, b` with no `where` is a cartesian product: every row of one against
/// every row of the other. A thousand subjects and fifty thousand adverse
/// events becomes fifty million rows, and the step succeeds.
///
/// This is the SQL form of a `MERGE` with no `BY`, and SAFE010 knew only the
/// older one. Most joins in a study written this decade are SQL.
///
/// What does **not** count, and each is ordinary correct SAS:
///
/// * a comma join carrying a `where` — that is an inner join, written the way
///   a great deal of SAS is written
/// * `cross join` — the same product, asked for on purpose
/// * `join … on …` — it says what to match on
/// * commas in the select list of a single-table query
pub struct SqlJoin {
    /// The tables listed in the `FROM`, as written.
    pub tables: Vec<String>,
    pub at: SourceSpan,
}

pub fn unrelated_sql_joins(program: &ProgramView) -> Vec<SqlJoin> {
    let source = &program.lexed.source;
    let tokens = &program.lexed.tokens;
    let mut out = Vec::new();

    for block in &program.parsed.blocks {
        let BlockKind::ProcStep { name } = &block.kind else {
            continue;
        };
        if !name.eq_ignore_ascii_case("SQL") {
            continue;
        }
        let range = block.tokens.start as usize..(block.tokens.end as usize).min(tokens.len());
        let Some(step) = tokens.get(range) else {
            continue;
        };

        let live: Vec<usize> = (0..step.len()).filter(|i| !step[*i].is_trivia()).collect();
        let word = |i: usize| step[live[i]].text(source);

        for pos in 0..live.len() {
            if !word(pos).eq_ignore_ascii_case("from") {
                continue;
            }

            let mut tables: Vec<String> = Vec::new();
            let mut commas = 0usize;
            let mut depth = 0usize;
            let mut relates = false;
            let mut expect_table = true;
            let mut i = pos + 1;

            while i < live.len() {
                let text = word(i);
                if text == "(" {
                    depth += 1;
                    i += 1;
                    continue;
                }
                if text == ")" {
                    depth = depth.saturating_sub(1);
                    i += 1;
                    continue;
                }
                if depth > 0 {
                    i += 1;
                    continue;
                }
                if text == ";" {
                    break;
                }
                // Anything that says what to match on, or that ends the FROM.
                if text.eq_ignore_ascii_case("where")
                    || text.eq_ignore_ascii_case("on")
                    || text.eq_ignore_ascii_case("using")
                    || text.eq_ignore_ascii_case("cross")
                    || text.eq_ignore_ascii_case("natural")
                {
                    relates = true;
                    break;
                }
                if text.eq_ignore_ascii_case("group")
                    || text.eq_ignore_ascii_case("having")
                    || text.eq_ignore_ascii_case("order")
                {
                    break;
                }
                if text == "," {
                    commas += 1;
                    expect_table = true;
                    i += 1;
                    continue;
                }
                if expect_table && step[live[i]].kind == TokenKind::Word {
                    // `lib.member` arrives as three tokens.
                    let mut named = text.to_string();
                    if i + 2 < live.len() && word(i + 1) == "." {
                        named = format!("{named}.{}", word(i + 2));
                        i += 2;
                    }
                    tables.push(klew_sas::normalize_dataset(&named));
                    expect_table = false;
                }
                i += 1;
            }

            if !relates && commas >= 1 && tables.len() >= 2 {
                out.push(SqlJoin {
                    tables,
                    at: step[live[pos]].span,
                });
            }
        }
    }

    out
}

/// The variables that hold a subject identifier, in CDISC and in the ordinary
/// names a study uses before it gets there.
///
/// Deliberately short. Every name here identifies a person; nothing here is a
/// grouping, a parameter or a visit, because the moment this list widens the
/// rule becomes "any literal" — which is what HARD002 was, and why it was
/// removed (D036).
const SUBJECT_VARIABLES: &[&str] = &[
    "USUBJID",
    "SUBJID",
    "SUBJECTID",
    "SUBJECT",
    "PATID",
    "PATIENTID",
];

/// Whether the statement holding `live[n]` is one where a comparison can
/// occur: `if`, `else if`, `where`, `until`, `while`.
///
/// Everything else — `attrib`, `label`, `put`, `format`, a bare assignment —
/// can carry a variable, an `=` and a string without any of it being a test.
fn in_condition(tokens: &[klew_lexer::Token], live: &[usize], at: usize, source: &str) -> bool {
    let start = (0..at)
        .rev()
        .find(|k| tokens[live[*k]].kind == TokenKind::Semicolon)
        .map(|k| k + 1)
        .unwrap_or(0);

    let Some(&first) = live.get(start) else {
        return false;
    };
    let opens_a_condition = matches!(
        tokens[first].text(source).to_ascii_uppercase().as_str(),
        "IF" | "ELSE" | "WHERE" | "UNTIL" | "WHILE"
    );
    if !opens_a_condition {
        return false;
    }

    // And nothing between the condition and the variable that turns the `=`
    // into something else. `if missing(adt) then put "…" USUBJID= "…";`
    // opens with `if` and the `=` belongs to the PUT — which the near-miss
    // fixture caught before this rule shipped, which is what it is for.
    !live[start..at].iter().any(|k| {
        matches!(
            tokens[*k].text(source).to_ascii_uppercase().as_str(),
            "PUT" | "ATTRIB" | "LABEL" | "FORMAT" | "INFORMAT" | "LENGTH" | "RENAME"
        )
    })
}

/// One subject identifier written into the code.
pub struct HardcodedSubject {
    /// The variable it was compared or assigned to, as written.
    pub variable: String,
    /// The identifier itself, without its quotes.
    pub subject: String,
    pub at: SourceSpan,
}

/// `if usubjid = "ABC-001-045"`, `where subjid ne '045'`, `in ("A", "B")`.
///
/// What is **not** reported, and each is ordinary:
///
/// * a macro variable on the right — `where usubjid = "&subject"` is how a
///   parameterised program is written
/// * building the identifier — `usubjid = catx("-", studyid, siteid, subjid)`
///   is how every SDTM program starts
/// * the empty string — `if usubjid = ""` is a test for missing
pub fn hardcoded_subjects(program: &ProgramView) -> Vec<HardcodedSubject> {
    let source = &program.lexed.source;
    let tokens = &program.lexed.tokens;
    let live: Vec<usize> = (0..tokens.len())
        .filter(|i| !tokens[*i].is_trivia())
        .collect();

    let mut out = Vec::new();

    for (n, &i) in live.iter().enumerate() {
        let name = tokens[i].text(source).to_ascii_uppercase();
        if !SUBJECT_VARIABLES.contains(&name.as_str()) {
            continue;
        }

        /* Only where a comparison can happen.
         *
         * `=` after a variable is not always a test. Two ordinary idioms read
         * exactly like one and produced five false positives on the first run:
         *
         *   attrib USUBJID = "Unique Subject Identifier"   — a label
         *   put "no date for " USUBJID= "; excluded."      — named PUT output
         *
         * A whitelist rather than a list of things to skip, because this rule
         * has to stay narrow. HARD002 reported hardcoded thresholds and was
         * removed for its false-positive rate (D036); the way this one avoids
         * that is by only ever looking at conditions. */
        if !in_condition(tokens, &live, n, source) {
            continue;
        }
        // A qualified reference — `a.usubjid` — is the same variable.
        let Some(&op_index) = live.get(n + 1) else {
            continue;
        };
        let op = tokens[op_index].text(source).to_ascii_uppercase();

        let comparison = matches!(op.as_str(), "=" | "EQ" | "NE" | "^=" | "~=" | "IN");
        if !comparison {
            continue;
        }

        // `in (...)` carries a list; everything else carries one value.
        let mut at = n + 2;
        let mut wants_list = false;
        if op == "IN" && live.get(at).map(|k| tokens[*k].text(source)) == Some("(") {
            at += 1;
            wants_list = true;
        }

        while let Some(value) = live.get(at).copied() {
            let text = tokens[value].text(source);

            if text == ")" || text == ";" {
                break;
            }
            if text == "," {
                at += 1;
                continue;
            }

            // Only a string literal counts. A bare word is another variable,
            // and a macro reference is a parameter.
            let literal = matches!(tokens[value].kind, TokenKind::Str { .. });
            if !literal {
                break;
            }
            let subject = text.trim_matches(|c| c == '"' || c == '\'');

            // `""` is a test for missing, and `"&subject"` is a parameter.
            if !subject.is_empty() && !subject.contains('&') {
                out.push(HardcodedSubject {
                    variable: tokens[i].text(source).to_string(),
                    subject: subject.to_string(),
                    at: tokens[value].span,
                });
            }

            if !wants_list {
                break;
            }
            at += 1;
        }
    }

    out
}

/// One `PROC COMPARE`, with the options that decide whether it proves
/// anything.
pub struct Compare {
    pub base: String,
    pub compare: String,
    /// `criterion=` if given.
    pub criterion: Option<String>,
    pub has_listall: bool,
    pub has_allobs: bool,
    /// `method=absolute` and similar.
    pub method: Option<String>,
    /// The variables on an `id` statement, as written.
    ///
    /// An `id` statement changes what is matched against what: observations
    /// pair by key rather than by position. Routine, often correct, and it
    /// means two datasets in a different order can pass — which a reader
    /// judging the check needs to know.
    pub id_variables: Vec<String>,
    /// `keep=` and `drop=` dataset options, one entry per side, as
    /// `"base drop=x y"`. A variable that was never compared is a variable
    /// nobody validated.
    pub narrowed: Vec<String>,
    /// The variables on a `var` statement, as written.
    ///
    /// The strongest narrowing `PROC COMPARE` has. `var AVAL BASE CHG;` on a
    /// thirty-variable dataset checks three of them and passes without having
    /// looked at the other twenty-seven — a wider hole than `criterion=`,
    /// which at least compares everything and only forgives small differences.
    pub var_variables: Vec<String>,
    pub at: SourceSpan,
}

/// Whether this study runs any `PROC COMPARE` at all.
///
/// The three QC rules all judge comparisons. A study with none has no
/// unfair ones, no unread ones and no copied checkers — all true, all
/// useless, and printed as three passes. Whether a study has independent
/// checking at all is a different question, and QC coverage answers it.
pub fn runs_no_comparison(context: &crate::context::AnalysisContext) -> bool {
    context
        .programs
        .iter()
        .all(|program| compares_in(program).is_empty())
}
/// Every `PROC COMPARE` step in a program.
pub fn compares_in(program: &ProgramView) -> Vec<Compare> {
    let source = &program.lexed.source;
    let tokens = &program.lexed.tokens;
    let mut out = Vec::new();

    for block in &program.parsed.blocks {
        let BlockKind::ProcStep { name } = &block.kind else {
            continue;
        };
        if !name.eq_ignore_ascii_case("COMPARE") {
            continue;
        }
        let range = block.tokens.start as usize..(block.tokens.end as usize).min(tokens.len());
        let Some(step) = tokens.get(range) else {
            continue;
        };

        let mut compare = Compare {
            base: String::new(),
            compare: String::new(),
            criterion: None,
            has_listall: false,
            has_allobs: false,
            method: None,
            id_variables: Vec::new(),
            narrowed: Vec::new(),
            var_variables: Vec::new(),
            at: block.span,
        };

        for (i, token) in step.iter().enumerate() {
            if token.is_trivia() {
                continue;
            }
            let text = token.text(source);
            if text.eq_ignore_ascii_case("listall") {
                compare.has_listall = true;
            }
            if text.eq_ignore_ascii_case("allobs") {
                compare.has_allobs = true;
            }
            // `id` is a statement, not an option, which is why the option scan
            // above never saw it. Only at the start of a statement: `id` is
            // also a perfectly ordinary variable name, and one appearing in a
            // `var` list is not an id statement.
            if text.eq_ignore_ascii_case("id") && starts_statement(step, i, source) {
                compare.id_variables = words_until_semicolon(step, i, source);
            }
            // Same rule for : only at a statement start. VAR is a real
            // column name — it is what PROC TRANSPOSE calls its output — and
            // one appearing in an ID list is not a VAR statement.
            if text.eq_ignore_ascii_case("var") && starts_statement(step, i, source) {
                compare.var_variables = words_until_semicolon(step, i, source);
            }
            for (keyword, slot) in [
                ("base", 0usize),
                ("compare", 1),
                ("criterion", 2),
                ("method", 3),
            ] {
                if !text.eq_ignore_ascii_case(keyword) {
                    continue;
                }
                let Some(value) = value_after(step, i, source) else {
                    continue;
                };
                match slot {
                    0 | 1 => {
                        let side = if slot == 0 { "base" } else { "compare" };
                        if let Some(narrowing) = dataset_option(step, i, source) {
                            compare.narrowed.push(format!("{side} {narrowing}"));
                        }
                        let name = klew_sas::normalize_dataset(&value);
                        if slot == 0 {
                            compare.base = name;
                        } else {
                            compare.compare = name;
                        }
                    }
                    2 => compare.criterion = Some(value),
                    _ => compare.method = Some(value.to_ascii_uppercase()),
                }
            }
        }

        out.push(compare);
    }

    out
}

/// Whether the token at `index` opens a statement — it is the first thing in
/// the step, or the last thing before it was a `;`.
fn starts_statement(tokens: &[klew_lexer::Token], index: usize, source: &str) -> bool {
    match (0..index).rev().find(|k| !tokens[*k].is_trivia()) {
        Some(previous) => tokens[previous].text(source) == ";",
        None => true,
    }
}

/// The words of a statement opened at `index`, up to its semicolon.
fn words_until_semicolon(tokens: &[klew_lexer::Token], index: usize, source: &str) -> Vec<String> {
    let mut out = Vec::new();
    for token in tokens.iter().skip(index + 1) {
        if token.is_trivia() {
            continue;
        }
        let text = token.text(source);
        if text == ";" {
            break;
        }
        out.push(text.to_string());
    }
    out
}

/// A `keep=` or `drop=` inside the parentheses following `keyword=value`, as
/// `"drop=x y"`. `None` when there are no parentheses or nothing narrowing in
/// them — `base=x(where=(age>18))` narrows the rows, not the variables, and is
/// a different claim this does not make.
fn dataset_option(tokens: &[klew_lexer::Token], index: usize, source: &str) -> Option<String> {
    let live: Vec<usize> = (index..tokens.len())
        .filter(|k| !tokens[*k].is_trivia())
        .collect();

    // keyword `=` name, then optionally `.` member, then perhaps `(`.
    let mut at = 3;
    if live.get(at).map(|k| tokens[*k].text(source)) == Some(".") {
        at += 2;
    }
    let open = *live.get(at)?;
    if tokens[open].text(source) != "(" {
        return None;
    }

    let mut keyword: Option<String> = None;
    let mut values: Vec<String> = Vec::new();
    for k in live.into_iter().skip(at + 1) {
        let text = tokens[k].text(source);
        if text == ")" {
            break;
        }
        if text == "=" || text == "," {
            continue;
        }
        if text.eq_ignore_ascii_case("keep") || text.eq_ignore_ascii_case("drop") {
            keyword = Some(text.to_ascii_lowercase());
            continue;
        }
        if keyword.is_some() {
            values.push(text.to_string());
        }
    }

    let keyword = keyword?;
    if values.is_empty() {
        return None;
    }
    Some(format!("{keyword}={}", values.join(" ")))
}

/// The value of `keyword=` starting at `index`, joining `lib.name`.
fn value_after(tokens: &[klew_lexer::Token], index: usize, source: &str) -> Option<String> {
    let eq = (index + 1..tokens.len()).find(|k| !tokens[*k].is_trivia())?;
    if tokens[eq].text(source) != "=" {
        return None;
    }
    let start = (eq + 1..tokens.len()).find(|k| !tokens[*k].is_trivia())?;

    let mut value = tokens[start].text(source).to_string();
    if tokens.get(start + 1).map(|t| t.text(source)) == Some(".") {
        if let Some(member) = tokens.get(start + 2) {
            value = format!("{value}.{}", member.text(source));
        }
    }
    Some(value)
}
