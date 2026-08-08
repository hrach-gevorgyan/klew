//! Per-entity counting metrics. Pure functions over a token range, so every
//! one of them can be checked against a value computed by hand.

use klew_lexer::{Token, TokenKind};

/// Line counts for a range of tokens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LineCounts {
    /// Every line the range covers, blank ones included.
    pub loc: u32,
    /// Lines carrying at least one token that is not whitespace or a comment.
    pub effective_loc: u32,
    /// Lines carrying at least one comment token.
    pub comment_lines: u32,
}

impl LineCounts {
    /// Comment lines over total lines. Zero for an empty range rather than a
    /// division by zero.
    pub fn comment_ratio(&self) -> f32 {
        if self.loc == 0 {
            return 0.0;
        }
        self.comment_lines as f32 / self.loc as f32
    }
}

/// Extends a macro's token range backwards over the comment block written
/// directly above `%macro`, returning the new start index.
///
/// SAS convention puts a macro's documentation above the definition, not
/// inside it. Measured over the body alone, every well-documented macro
/// reports a comment ratio of zero and carries maximum documentation risk.
/// A blank line detaches the comment: a file header separated by one belongs
/// to the file, not to whichever macro is defined first.
pub fn with_header_comment(tokens: &[Token], start: usize) -> usize {
    let mut index = start;
    let mut attached = start;

    while index > 0 {
        let token = &tokens[index - 1];
        match token.kind {
            TokenKind::Whitespace => {
                // A run crossing more than one line break contains a blank
                // line, and a blank line ends the header.
                if token.span.line_end.saturating_sub(token.span.line_start) > 1 {
                    break;
                }
                index -= 1;
            }
            TokenKind::BlockComment { .. }
            | TokenKind::StatementComment { .. }
            | TokenKind::MacroComment { .. } => {
                index -= 1;
                attached = index;
            }
            _ => break,
        }
    }

    attached
}

/// A line that holds both code and a trailing comment counts as both — the
/// two figures answer different questions and are not meant to sum to `loc`.
pub fn line_counts(tokens: &[Token]) -> LineCounts {
    // The first token that is not *whitespace* — which means a leading
    // comment block is inside the span rather than before it.
    //
    // This used to skip all trivia, and comments are trivia, so the span began
    // at the first line of code and every line of the file header fell outside
    // it. A twenty-three line header on a hundred-line macro measured four per
    // cent, from two inline comments further down. DOC003 and RISK002 were
    // reporting the best-documented programs in a study as undocumented, and
    // the more a team wrote in their headers the worse they scored.
    let Some(first) = tokens
        .iter()
        .find(|t| t.kind != TokenKind::Whitespace)
        .or(tokens.first())
    else {
        return LineCounts::default();
    };
    let Some(last) = tokens.last() else {
        return LineCounts::default();
    };

    let start = first.span.line_start;
    let end = last.span.line_end.max(start);
    let span = (end - start + 1) as usize;

    let mut code = vec![false; span];
    let mut comment = vec![false; span];

    for token in tokens {
        let is_comment = matches!(
            token.kind,
            TokenKind::BlockComment { .. }
                | TokenKind::StatementComment { .. }
                | TokenKind::MacroComment { .. }
        );
        if token.kind == TokenKind::Whitespace {
            continue;
        }

        let from = token.span.line_start.max(start);
        let to = token.span.line_end.max(from);
        for line in from..=to {
            let Some(index) = line.checked_sub(start).map(|i| i as usize) else {
                continue;
            };
            let Some(slot) = code.get_mut(index) else {
                continue;
            };
            if is_comment {
                comment[index] = true;
            } else {
                *slot = true;
            }
        }
    }

    LineCounts {
        loc: span as u32,
        effective_loc: code.iter().filter(|c| **c).count() as u32,
        comment_lines: comment.iter().filter(|c| **c).count() as u32,
    }
}

/// Cyclomatic complexity: one, plus a point for every branch.
///
/// Counted per `SAS-PARSING.md`: `if`, `%if`, `when`, `while`, `until`, and
/// the boolean operators that make a condition compound. `else` is not counted
/// — the branch it belongs to was already counted at its `if`, and counting
/// both double-charges every if/else in the study.
pub fn cyclomatic_complexity(tokens: &[Token], source: &str) -> u32 {
    let mut complexity = 1u32;

    // `do i = 1 to n;` is a loop and a branch. `if x then do;` is not — the
    // IF is the decision and the DO only groups what it guards, so counting
    // both would double every conditional in every program. The two are told
    // apart by what follows: an iterative DO names an index and assigns to it.
    let significant: Vec<usize> = (0..tokens.len())
        .filter(|i| tokens.get(*i).is_some_and(|t| !t.is_trivia()))
        .collect();
    let is_iterative_do = |position: usize| -> bool {
        let after = |offset: usize| {
            significant
                .get(position + offset)
                .and_then(|i| tokens.get(*i))
                .map(|t| t.text(source).to_string())
                .unwrap_or_default()
        };
        // `do i = …` — a name, then `=`.
        !after(1).is_empty() && after(2) == "="
    };

    for (position, index) in significant.iter().enumerate() {
        let Some(token) = tokens.get(*index) else {
            continue;
        };
        let branch = match token.kind {
            TokenKind::Word => {
                let word = token.text(source).to_ascii_lowercase();
                matches!(
                    word.as_str(),
                    "if" | "when" | "while" | "until" | "and" | "or"
                ) || (word == "do" && is_iterative_do(position))
            }
            TokenKind::MacroCall => matches!(
                token.text(source).to_ascii_lowercase().as_str(),
                "%if" | "%while" | "%until"
            ),
            _ => false,
        };
        if branch {
            complexity = complexity.saturating_add(1);
        }
    }

    complexity
}

/// Deepest nesting of `do`/`end`, `select`/`end` and `%do`/`%end`.
///
/// An unbalanced `end` clamps at zero rather than wrapping: a broken file
/// should report a shallow nesting, not four billion.
pub fn max_nesting_depth(tokens: &[Token], source: &str) -> u32 {
    let mut depth = 0u32;
    let mut deepest = 0u32;

    // The next significant token decides what two of these words mean.
    let significant: Vec<usize> = (0..tokens.len())
        .filter(|i| tokens.get(*i).is_some_and(|t| !t.is_trivia()))
        .collect();
    let next_text = |position: usize| -> String {
        significant
            .get(position + 1)
            .and_then(|i| tokens.get(*i))
            .map(|t| t.text(source).to_ascii_lowercase())
            .unwrap_or_default()
    };

    for (position, index) in significant.iter().enumerate() {
        let Some(token) = tokens.get(*index) else {
            continue;
        };
        let text = token.text(source).to_ascii_lowercase();
        match token.kind {
            TokenKind::Word => match text.as_str() {
                "do" => {
                    depth = depth.saturating_add(1);
                    deepest = deepest.max(depth);
                }
                // `select` is two different words. The SAS statement —
                // `select (expr);` or `select;` — opens a block that `end`
                // closes. The SQL clause — `select a, b from …` — opens
                // nothing and has no `end` anywhere, so counting it added a
                // level per PROC SQL step that never came back down: three
                // ordinary queries measured three levels deep.
                "select" if matches!(next_text(position).as_str(), "(" | ";") => {
                    depth = depth.saturating_add(1);
                    deepest = deepest.max(depth);
                }
                // `set adam.adsl end = eof;` names the last-record flag and
                // closes nothing. Inside a DO block it closed one anyway.
                "end" if next_text(position) != "=" => depth = depth.saturating_sub(1),
                _ => {}
            },
            TokenKind::MacroCall => match text.as_str() {
                "%do" => {
                    depth = depth.saturating_add(1);
                    deepest = deepest.max(depth);
                }
                "%end" => depth = depth.saturating_sub(1),
                _ => {}
            },
            _ => {}
        }
    }

    deepest
}

/// Absolute paths with their locations, for the rule that reports them.
pub fn hardcoded_path_spans(
    tokens: &[Token],
    source: &str,
) -> Vec<(klew_model::SourceSpan, String)> {
    let mut found: Vec<(klew_model::SourceSpan, String)> = tokens
        .iter()
        .filter(|t| matches!(t.kind, TokenKind::Str { .. }))
        .filter_map(|t| {
            let text = t.text(source).trim_matches(|c| c == '"' || c == '\'');
            looks_like_path(text).then(|| (t.span, text.to_string()))
        })
        .collect();

    found.extend(unquoted_let_paths(tokens, source));
    found.sort_by_key(|(span, _)| (span.line_start, span.col_start));
    found.dedup_by(|a, b| a.0.line_start == b.0.line_start && a.1 == b.1);
    found
}

/// `%let outpath = /prod/studies/abc/output;` — a path with no quotes round it.
///
/// The scan above reads string tokens, and this is not one. Quoting is optional
/// in a `%let` and plenty of shops do not bother, so the single most common way
/// a study names the machine it runs on was invisible to the rule that exists
/// to find exactly that.
///
/// The value is read out of the source between the `=` and the `;` rather than
/// by joining tokens back together: `/prod/studies` lexes as five of them, and
/// any rule for reassembling them is a rule for getting it wrong.
fn unquoted_let_paths(tokens: &[Token], source: &str) -> Vec<(klew_model::SourceSpan, String)> {
    let mut out = Vec::new();
    let live: Vec<usize> = (0..tokens.len())
        .filter(|i| !tokens[*i].is_trivia())
        .collect();

    for (n, &i) in live.iter().enumerate() {
        if !tokens[i].text(source).eq_ignore_ascii_case("%let") {
            continue;
        }
        // %let NAME = value ;
        let Some(&eq) = live.get(n + 2) else { continue };
        if tokens[eq].text(source) != "=" {
            continue;
        }
        let Some(end) = live[n + 3..]
            .iter()
            .copied()
            .find(|k| tokens[*k].kind == TokenKind::Semicolon)
        else {
            continue;
        };

        let from = tokens[eq].span.col_end as usize;
        let _ = from;
        let start_byte = tokens[live[n + 3]].span;
        let end_span = tokens[end].span;
        let Some(text) = slice_between(source, start_byte, end_span) else {
            continue;
        };
        let text = text.trim();

        // A quoted value is already reported by the scan above, and reporting
        // it here as well would double every one of them.
        if text.starts_with('"') || text.starts_with('\'') {
            continue;
        }
        if looks_like_path(text) {
            out.push((tokens[live[n + 3]].span, text.to_string()));
        }
    }

    out
}

/// The source from the start of `first` up to the start of `last`.
fn slice_between(
    source: &str,
    first: klew_model::SourceSpan,
    last: klew_model::SourceSpan,
) -> Option<&str> {
    let start = offset_of(source, first.line_start, first.col_start)?;
    let end = offset_of(source, last.line_start, last.col_start)?;
    (start <= end).then(|| source.get(start..end)).flatten()
}

/// Byte offset of a 1-based line and column.
///
/// Walks raw bytes looking for `\n`, rather than `str::lines()` plus an
/// assumed `+ 1` per line: `lines()` strips a trailing `\r` along with the
/// `\n`, so a length-based walk is one byte short per line on any CRLF file
/// — real SAS almost always is, coming out of a Windows editor — and drifts
/// further with every line above the target. Finding the actual `\n` bytes
/// sidesteps the question entirely: whatever precedes one, `\r` or not, is
/// part of the previous line, and the next line starts right after it.
fn offset_of(source: &str, line: u32, col: u32) -> Option<usize> {
    let mut current_line = 1u32;
    let mut line_start = 0usize;
    if current_line == line {
        return Some(line_start + col.saturating_sub(1) as usize);
    }
    for (index, byte) in source.bytes().enumerate() {
        if byte == b'\n' {
            current_line += 1;
            line_start = index + 1;
            if current_line == line {
                return Some(line_start + col.saturating_sub(1) as usize);
            }
        }
    }
    None
}

/// Absolute filesystem paths written into the source.
///
/// The single most common reason a study will not run on another machine, and
/// the one hardcoding measure with almost no false positives — a string
/// starting `C:\`, `/` or `\\` is a path and nothing else.
pub fn hardcoded_paths(tokens: &[Token], source: &str) -> u32 {
    tokens
        .iter()
        .filter(|t| matches!(t.kind, TokenKind::Str { .. }))
        .filter(|t| {
            let text = t.text(source).trim_matches(|c| c == '"' || c == '\'');
            looks_like_path(text)
        })
        .count() as u32
}

fn looks_like_path(text: &str) -> bool {
    let bytes = text.as_bytes();

    // UNC share, or a Unix absolute path with at least one separator after it.
    if text.starts_with("\\\\") {
        return true;
    }
    if text.starts_with('/') && text.len() > 1 && text[1..].contains('/') {
        return true;
    }

    // Drive letter: C:\ or C:/
    matches!(bytes.first(), Some(c) if c.is_ascii_alphabetic())
        && matches!(bytes.get(1), Some(b':'))
        && matches!(bytes.get(2), Some(b'\\') | Some(b'/'))
}

#[cfg(test)]
mod tests {
    use super::*;
    use klew_lexer::lex;
    use klew_model::FileId;

    fn lexed(source: &str) -> klew_lexer::LexResult {
        lex(FileId(0), source.as_bytes())
    }

    #[test]
    fn a_macro_header_comment_is_part_of_the_macro() {
        // The conventional place to document a macro is directly above
        // `%macro`, not inside the body. Measured over the body alone, a
        // fully documented macro reports zero comments.
        let source = "/* Descriptive statistics. */\n%macro desc(data=);\n   proc means;\n   run;\n%mend desc;\n";
        let result = lexed(source);
        let body = result
            .tokens
            .iter()
            .position(|t| t.span.line_start == 2)
            .expect("the %macro line");

        assert_eq!(
            line_counts(&result.tokens[body..]).comment_lines,
            0,
            "the body on its own has no comments"
        );

        let start = with_header_comment(&result.tokens, body);
        assert_eq!(
            line_counts(&result.tokens[start..]).comment_lines,
            1,
            "the header above %macro counts"
        );
    }

    #[test]
    fn offset_of_accounts_for_crlf_line_endings() {
        // `\r\n` is two bytes per line break, not one. A walk that adds
        // `line.len() + 1` per line — as `str::lines()` invites, since it
        // strips the `\r` and yields a length that is one byte short of what
        // is actually in the source — drifts one byte short per CRLF line
        // above the target. Found by running Klew against a real (CRLF)
        // file, where the drift was large enough to land 176 lines early, in
        // an unrelated comment block, and report its text as a hardcoded
        // path.
        let source = "one\r\ntwo\r\nthree\r\n";
        let start = source.find("three").expect("fixture contains it");
        assert_eq!(offset_of(source, 3, 1), Some(start));
    }

    #[test]
    fn an_unquoted_path_in_a_let_is_a_hardcoded_path() {
        // How most studies write their root. It is not a string token, so a
        // scan of string literals alone never saw it — and this is the single
        // most common way a study names the machine it runs on.
        let source = "%let outpath = /prod/studies/abc/output;\n";
        let result = lexed(source);
        let found = hardcoded_path_spans(&result.tokens, &result.source);

        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].1, "/prod/studies/abc/output");
    }

    #[test]
    fn an_unquoted_path_is_read_correctly_after_several_crlf_lines() {
        // Same fact as the LF test above, but with the line-ending the real
        // file that found this bug actually used, and enough lines above the
        // `%let` for the byte-offset drift to matter — one CRLF line was not
        // enough to reach a different token; several are exactly what a real
        // program looks like.
        let source = "%macro m;\r\n\t/* one */\r\n\t/* two */\r\n\t/* three */\r\n\t%let outpath = /prod/studies/abc/output;\r\n%mend m;\r\n";
        let result = lexed(source);
        let found = hardcoded_path_spans(&result.tokens, &result.source);

        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].1, "/prod/studies/abc/output");
    }

    #[test]
    fn a_macro_variable_value_after_several_crlf_lines_is_not_a_false_path() {
        // The exact real-world shape of the bug: `%let exp = &in_exp;` is not
        // a path, several CRLF lines below other statements. Before the fix,
        // the drifted offset read from the wrong location in the source
        // entirely and reported whatever garbage sat there as a path.
        let source = "%macro m;\r\n\t/* one */\r\n\t/* two */\r\n\t/* three */\r\n\t%global exp;\r\n\t%let exp = &in_exp;\r\n%mend m;\r\n";
        let result = lexed(source);
        let found = hardcoded_path_spans(&result.tokens, &result.source);

        assert!(found.is_empty(), "{found:?}");
    }

    #[test]
    fn a_quoted_path_in_a_let_is_still_found_once() {
        // Both scans can see this one. It must be reported once, not twice.
        let source = "%let root = \"/prod/studies/abc\";\n";
        let result = lexed(source);
        let found = hardcoded_path_spans(&result.tokens, &result.source);

        assert_eq!(found.len(), 1, "{found:?}");
    }

    #[test]
    fn a_let_that_is_not_a_path_is_left_alone() {
        // The near-misses. A division, a value built from another macro
        // variable, and a plain word are all ordinary and none is a path.
        for source in [
            "%let ratio = num/den;\n",
            "%let out = &root./listings;\n",
            "%let studyid = ABC001;\n",
            "%let n = 42;\n",
        ] {
            let result = lexed(source);
            let found = hardcoded_path_spans(&result.tokens, &result.source);
            assert!(found.is_empty(), "{source} produced {found:?}");
        }
    }

    #[test]
    fn a_blank_line_detaches_a_comment_from_the_macro_below() {
        // A file header separated by a blank line documents the file, not
        // whichever macro happens to be defined first.
        let source = "/* File header. */\n\n/* This macro. */\n%macro desc(data=);\n%mend desc;\n";
        let result = lexed(source);
        let body = result
            .tokens
            .iter()
            .position(|t| t.span.line_start == 4)
            .expect("the %macro line");

        let start = with_header_comment(&result.tokens, body);
        assert_eq!(
            line_counts(&result.tokens[start..]).comment_lines,
            1,
            "only the attached comment, not the file header"
        );
    }

    #[test]
    fn a_macro_with_code_above_it_keeps_its_own_range() {
        let source = "data a;\nrun;\n%macro desc(data=);\n%mend desc;\n";
        let result = lexed(source);
        let body = result
            .tokens
            .iter()
            .position(|t| t.span.line_start == 3)
            .expect("the %macro line");

        assert_eq!(
            with_header_comment(&result.tokens, body),
            body,
            "nothing to attach"
        );
    }

    #[test]
    fn line_counts_are_what_a_person_would_count() {
        // 5 lines. Code on 1, 2, 4, 5. A comment on 3. Line 2 has both.
        let result = lexed("data a;\n   set b; * note ;\n/* header */\n   x = 1;\nrun;\n");
        let counts = line_counts(&result.tokens);

        assert_eq!(counts.loc, 6, "five code lines plus the trailing newline");
        assert_eq!(counts.effective_loc, 4);
        assert_eq!(
            counts.comment_lines, 2,
            "the trailing comment and the block"
        );
    }

    #[test]
    fn comment_ratio_of_an_empty_range_is_zero_not_a_panic() {
        assert_eq!(LineCounts::default().comment_ratio(), 0.0);
        assert_eq!(line_counts(&[]), LineCounts::default());
    }

    #[test]
    fn complexity_counts_branches_and_not_elses() {
        // 1 + if + else-if's `if` + and + when + when = 6.
        let source = "\
data a;
   if x = 1 and y = 2 then z = 1;
   else if x = 3 then z = 2;
   select (w);
      when (\"A\") z = 3;
      when (\"B\") z = 4;
   end;
run;
";
        let result = lexed(source);
        assert_eq!(cyclomatic_complexity(&result.tokens, &result.source), 6);
    }

    #[test]
    fn a_straight_line_program_has_complexity_one() {
        let result = lexed("data a;\n   set b;\n   x = 1;\nrun;\n");
        assert_eq!(cyclomatic_complexity(&result.tokens, &result.source), 1);
    }

    #[test]
    fn macro_branches_count_too() {
        // 1 + %if + %do while's `%while` = 3.
        let result =
            lexed("%macro m;\n%if &x = 1 %then %do;\n%end;\n%do %while (&i < 3);\n%end;\n%mend;\n");
        assert_eq!(cyclomatic_complexity(&result.tokens, &result.source), 3);
    }

    #[test]
    fn nesting_depth_is_the_deepest_point_not_the_total() {
        // do -> do -> end -> end -> do gives a maximum of 2, not 3.
        let source = "\
data a;
   do i = 1 to 10;
      do j = 1 to 10;
         x = 1;
      end;
   end;
   do k = 1 to 2;
   end;
run;
";
        let result = lexed(source);
        assert_eq!(max_nesting_depth(&result.tokens, &result.source), 2);
    }

    #[test]
    fn select_nests_like_do() {
        let source = "data a;\n   do i = 1 to 2;\n      select (x);\n         when (1) y = 1;\n      end;\n   end;\nrun;\n";
        let result = lexed(source);
        assert_eq!(max_nesting_depth(&result.tokens, &result.source), 2);
    }

    #[test]
    fn an_unbalanced_end_does_not_wrap_around() {
        let result = lexed("data a;\n   end;\n   end;\n   do i = 1 to 2;\n   end;\nrun;\n");
        assert_eq!(max_nesting_depth(&result.tokens, &result.source), 1);
    }

    #[test]
    fn absolute_paths_are_counted_and_relative_ones_are_not() {
        let source = "\
libname a \"C:\\studies\\abc001\";
libname b \"\\\\fileserver\\studies\";
libname c \"/data/study/raw\";
libname d \"macros/setup.sas\";
%let title = \"Adverse Events\";
%let ratio = \"1/2\";
";
        let result = lexed(source);
        assert_eq!(
            hardcoded_paths(&result.tokens, &result.source),
            3,
            "the drive letter, the UNC share and the Unix path; \
             not the relative path, the title, or the fraction"
        );
    }

    #[test]
    fn a_lone_slash_is_not_a_path() {
        assert!(!looks_like_path("/"));
        assert!(!looks_like_path("/tmp"));
        assert!(looks_like_path("/tmp/x"));
        assert!(looks_like_path("C:/studies"));
        assert!(!looks_like_path("C:"));
    }
}
