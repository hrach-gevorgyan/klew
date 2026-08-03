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
    let Some(first) = tokens.iter().find(|t| !t.is_trivia()).or(tokens.first()) else {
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

    for token in tokens {
        let branch = match token.kind {
            TokenKind::Word => matches!(
                token.text(source).to_ascii_lowercase().as_str(),
                "if" | "when" | "while" | "until" | "and" | "or"
            ),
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

    for token in tokens {
        let text = token.text(source).to_ascii_lowercase();
        match token.kind {
            TokenKind::Word => match text.as_str() {
                "do" | "select" => {
                    depth = depth.saturating_add(1);
                    deepest = deepest.max(depth);
                }
                "end" => depth = depth.saturating_sub(1),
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
    tokens
        .iter()
        .filter(|t| matches!(t.kind, TokenKind::Str { .. }))
        .filter_map(|t| {
            let text = t.text(source).trim_matches(|c| c == '"' || c == '\x27');
            looks_like_path(text).then(|| (t.span, text.to_string()))
        })
        .collect()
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
