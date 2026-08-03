//! Behaviour on the constructs that make SAS hard. Every assertion names a
//! concrete expected value — the fixture READMEs explain why each one matters.

use klew_lexer::{lex, LexResult, Quote, Token, TokenKind};
use klew_model::{DiagnosticKind, FileId};

fn lex_str(source: &str) -> LexResult {
    lex(FileId(0), source.as_bytes())
}

/// Tokens that carry meaning, with their text — trivia removed so the
/// assertions stay readable.
fn significant(result: &LexResult) -> Vec<(TokenKind, String)> {
    result
        .tokens
        .iter()
        .filter(|t| !t.is_trivia())
        .map(|t| (t.kind.clone(), t.text(&result.source).to_string()))
        .collect()
}

fn texts_of(result: &LexResult, wanted: fn(&Token) -> bool) -> Vec<String> {
    result
        .tokens
        .iter()
        .filter(|t| wanted(t))
        .map(|t| t.text(&result.source).to_string())
        .collect()
}

fn kinds(result: &LexResult) -> Vec<DiagnosticKind> {
    result.diagnostics.iter().map(|d| d.kind).collect()
}

// ---------------------------------------------------------------- comments

#[test]
fn block_comments_do_not_nest() {
    // SAS ends the comment at the FIRST */. The trailing ` outer */` is code.
    let result = lex_str("/* outer /* inner */ outer */\ndata a;\nrun;\n");

    let comments = texts_of(&result, |t| {
        matches!(t.kind, TokenKind::BlockComment { .. })
    });
    assert_eq!(comments, vec!["/* outer /* inner */"]);

    let words = texts_of(&result, |t| t.kind == TokenKind::Word);
    assert_eq!(words, vec!["outer", "data", "a", "run"]);
}

#[test]
fn statement_comment_ends_at_the_first_semicolon_even_inside_quotes() {
    // A `*` comment is a statement: it ends at the first `;`, and quoting does
    // not protect it. This is precisely why SAS warns against unmatched quotes
    // in comments — the `'` left stranded afterwards opens a string that eats
    // the rest of the file. Klew must reproduce that, not paper over it.
    let result = lex_str("* a comment with 'a;b' inside ;\ndata a;\nrun;\n");

    let comments = texts_of(&result, |t| {
        matches!(t.kind, TokenKind::StatementComment { .. })
    });
    assert_eq!(comments, vec!["* a comment with 'a;"]);

    let strings = texts_of(&result, |t| matches!(t.kind, TokenKind::Str { .. }));
    assert_eq!(
        strings,
        vec!["' inside ;\ndata a;\nrun;\n"],
        "the stranded quote swallows everything after it"
    );
    assert_eq!(kinds(&result), vec![DiagnosticKind::UnterminatedString]);
}

#[test]
fn apostrophe_in_a_statement_comment_does_not_open_a_string() {
    let result = lex_str("* don't do this ;\ndata a;\n   x = 1;\nrun;\n");

    assert!(
        kinds(&result).is_empty(),
        "this file is perfectly valid SAS"
    );
    let words = texts_of(&result, |t| t.kind == TokenKind::Word);
    assert_eq!(words, vec!["data", "a", "x", "run"]);
}

#[test]
fn star_is_multiplication_when_not_at_a_statement_boundary() {
    let result = lex_str("data a;\n   x = b * c;\nrun;\n");

    assert!(
        !result
            .tokens
            .iter()
            .any(|t| matches!(t.kind, TokenKind::StatementComment { .. })),
        "`*` after `=` is an operator, not a comment"
    );
}

#[test]
fn macro_comment_ends_at_the_semicolon() {
    let result = lex_str("%* a macro comment ;\ndata a;\nrun;\n");
    let comments = texts_of(&result, |t| {
        matches!(t.kind, TokenKind::MacroComment { .. })
    });
    assert_eq!(comments, vec!["%* a macro comment ;"]);
}

#[test]
fn unterminated_block_comment_is_reported_not_silently_accepted() {
    let result = lex_str("data a;\nrun;\n/* never closed\ndata b;\n");

    assert_eq!(kinds(&result), vec![DiagnosticKind::UnterminatedComment]);
    assert!(result
        .tokens
        .iter()
        .any(|t| t.kind == TokenKind::BlockComment { terminated: false }));
}

// ----------------------------------------------------------------- strings

#[test]
fn quote_kind_is_recorded_because_macro_semantics_depend_on_it() {
    let result = lex_str("data a;\n   d = \"&lib\";\n   s = '&lib';\nrun;\n");

    let strings: Vec<_> = result
        .tokens
        .iter()
        .filter_map(|t| match t.kind {
            TokenKind::Str { quote, .. } => Some((quote, t.text(&result.source).to_string())),
            _ => None,
        })
        .collect();

    assert_eq!(
        strings,
        vec![
            (Quote::Double, "\"&lib\"".to_string()),
            (Quote::Single, "'&lib'".to_string()),
        ]
    );
}

#[test]
fn doubled_quotes_are_escapes_not_string_boundaries() {
    let result = lex_str("data a;\n   x = 'it''s';\n   y = \"say \"\"hi\"\"\";\nrun;\n");

    let strings = texts_of(&result, |t| matches!(t.kind, TokenKind::Str { .. }));
    assert_eq!(strings, vec!["'it''s'", "\"say \"\"hi\"\"\""]);
    assert!(kinds(&result).is_empty());
}

#[test]
fn semicolon_inside_a_string_does_not_end_the_statement() {
    let result = lex_str("data a;\n   x = \"a;b\";\nrun;\n");

    let semis = result
        .tokens
        .iter()
        .filter(|t| t.kind == TokenKind::Semicolon)
        .count();
    assert_eq!(
        semis, 3,
        "data;, assignment;, run; — not the one in the string"
    );
}

#[test]
fn unterminated_string_is_reported() {
    let result = lex_str("title \"Study ABC-001;\ndata b;\nrun;\n");

    assert_eq!(kinds(&result), vec![DiagnosticKind::UnterminatedString]);
    assert!(result.tokens.iter().any(|t| matches!(
        t.kind,
        TokenKind::Str {
            terminated: false,
            ..
        }
    )));
}

#[test]
fn name_literals_are_identifiers_not_strings() {
    let result = lex_str("data work.'ae log'n;\n   set raw.\"Adverse Events\"n;\nrun;\n");

    let literals = texts_of(&result, |t| matches!(t.kind, TokenKind::NameLiteral { .. }));
    assert_eq!(literals, vec!["'ae log'n", "\"Adverse Events\"n"]);
    assert!(
        !result
            .tokens
            .iter()
            .any(|t| matches!(t.kind, TokenKind::Str { .. })),
        "a name literal is not a string — treating it as one loses the dataset"
    );
}

// ------------------------------------------------------------ macro tokens

#[test]
fn macro_variable_references_and_dot_termination() {
    let result = lex_str("data &prefix._adsl;\n   set &lib..dm;\n   x = \"&&ds&i\";\nrun;\n");

    let refs: Vec<_> = result
        .tokens
        .iter()
        .filter_map(|t| match t.kind {
            TokenKind::MacroVarRef {
                ampersands,
                dot_terminated,
            } => Some((
                t.text(&result.source).to_string(),
                ampersands,
                dot_terminated,
            )),
            _ => None,
        })
        .collect();

    assert_eq!(
        refs,
        vec![
            // `&prefix.` consumes the dot as its terminator, leaving `_adsl`.
            ("&prefix.".to_string(), 1, true),
            // `&lib..dm` — first dot terminates, second is a literal dot.
            ("&lib.".to_string(), 1, true),
        ],
        "the `&&ds&i` inside double quotes stays part of the string token"
    );

    let words = texts_of(&result, |t| t.kind == TokenKind::Word);
    assert_eq!(words, vec!["data", "_adsl", "set", "dm", "x", "run"]);
}

#[test]
fn macro_quoting_hides_semicolons_and_ampersands() {
    let result = lex_str("%let a = %str(;);\n%let b = %nrstr(&x);\ndata t;\nrun;\n");

    let quoted = texts_of(&result, |t| t.kind == TokenKind::MacroQuoted);
    assert_eq!(quoted, vec!["%str(;)", "%nrstr(&x)"]);

    assert!(
        !result
            .tokens
            .iter()
            .any(|t| matches!(t.kind, TokenKind::MacroVarRef { .. })),
        "&x inside %nrstr is four literal characters, not a reference — \
         inventing an edge here is worse than missing one"
    );

    let semis = result
        .tokens
        .iter()
        .filter(|t| t.kind == TokenKind::Semicolon)
        .count();
    assert_eq!(semis, 4, "two %let, data, run — not the one inside %str()");
}

#[test]
fn macro_quoting_handles_nested_parentheses() {
    let result = lex_str("%let p = %bquote(f(a, g(b)) ; done);\n");
    let quoted = texts_of(&result, |t| t.kind == TokenKind::MacroQuoted);
    assert_eq!(quoted, vec!["%bquote(f(a, g(b)) ; done)"]);
}

#[test]
fn macro_calls_keep_their_original_casing() {
    let result = lex_str("%MACRO Build(ds=);\n%mend Build;\n%Build(ds=x);\n");
    let calls = texts_of(&result, |t| t.kind == TokenKind::MacroCall);
    assert_eq!(calls, vec!["%MACRO", "%mend", "%Build"]);
}

// -------------------------------------------------------------- datalines

#[test]
fn datalines_content_is_opaque() {
    let source = "data raw;\n   input x $;\n   datalines;\nrun; data not_a_step;\na;b\n;\nrun;\n";
    let result = lex_str(source);

    let data = texts_of(&result, |t| {
        matches!(t.kind, TokenKind::DatalinesData { .. })
    });
    assert_eq!(data, vec!["run; data not_a_step;\na;b\n"]);

    // The words inside the data block must not appear as code.
    let words = texts_of(&result, |t| t.kind == TokenKind::Word);
    assert_eq!(words, vec!["data", "raw", "input", "x", "datalines", "run"]);
}

#[test]
fn cards_is_the_same_as_datalines() {
    let result = lex_str("data raw;\n   input x $;\n   cards;\nSITE01 ;\n;\nrun;\n");
    let data = texts_of(&result, |t| {
        matches!(t.kind, TokenKind::DatalinesData { .. })
    });
    assert_eq!(data, vec!["SITE01 ;\n"]);
}

#[test]
fn datalines4_terminates_on_four_semicolons_so_a_line_may_be_one() {
    let result = lex_str("data raw;\n   input x $;\n   datalines4;\n;\n;;\nplain\n;;;;\nrun;\n");
    let data = texts_of(&result, |t| {
        matches!(t.kind, TokenKind::DatalinesData { .. })
    });
    assert_eq!(
        data,
        vec![";\n;;\nplain\n"],
        "single and doubled semicolons are data, not terminators"
    );
}

#[test]
fn the_word_datalines_elsewhere_is_not_a_data_block() {
    // `infile datalines dsd;` — datalines is an option here, not a statement.
    let result = lex_str("data raw;\n   infile datalines dsd;\n   input x $;\nrun;\n");
    assert!(
        !result
            .tokens
            .iter()
            .any(|t| matches!(t.kind, TokenKind::DatalinesData { .. })),
        "only a datalines statement opens a data block"
    );
}

#[test]
fn unterminated_datalines_is_reported() {
    let result = lex_str("data raw;\n   input x $;\n   datalines;\nSITE01\n");
    assert_eq!(kinds(&result), vec![DiagnosticKind::MissingStepTerminator]);
}

// ------------------------------------------------------------------ files

#[test]
fn empty_file_yields_no_tokens_and_no_diagnostics() {
    let result = lex_str("");
    assert!(result.tokens.is_empty());
    assert!(result.diagnostics.is_empty());
}

#[test]
fn file_without_a_trailing_newline_keeps_its_last_token() {
    let result = lex_str("data a;\n   x = 1;\nrun;");
    let last = result.tokens.last().expect("at least one token");
    assert_eq!(last.kind, TokenKind::Semicolon);
    assert_eq!(last.end as usize, result.source.len());
}

#[test]
fn keywords_are_case_insensitive_but_casing_is_preserved() {
    let result = lex_str("DaTa a;\n   SeT b;\nRuN;\n");
    let words = texts_of(&result, |t| t.kind == TokenKind::Word);
    assert_eq!(words, vec!["DaTa", "a", "SeT", "b", "RuN"]);
}

#[test]
fn nul_bytes_and_control_characters_do_not_stop_lexing() {
    let result = lex(FileId(0), b"data a;\x00\x01\x02\nrun;\n");
    assert!(result.tokens.iter().any(|t| t.kind == TokenKind::Unknown));
    let words = texts_of(&result, |t| t.kind == TokenKind::Word);
    assert_eq!(words, vec!["data", "a", "run"]);
}

#[test]
fn significant_tokens_of_a_small_program_are_exactly_as_expected() {
    let result = lex_str("data adsl;\n   set sdtm.dm;\nrun;\n");

    let expected: Vec<(TokenKind, String)> = vec![
        (TokenKind::Word, "data"),
        (TokenKind::Word, "adsl"),
        (TokenKind::Semicolon, ";"),
        (TokenKind::Word, "set"),
        (TokenKind::Word, "sdtm"),
        (TokenKind::Punct, "."),
        (TokenKind::Word, "dm"),
        (TokenKind::Semicolon, ";"),
        (TokenKind::Word, "run"),
        (TokenKind::Semicolon, ";"),
    ]
    .into_iter()
    .map(|(kind, text)| (kind, text.to_string()))
    .collect();

    assert_eq!(significant(&result), expected);
}

// ----------------------------------------------------------------- byte order mark

// Windows SAS editors routinely save UTF-8 with a byte order mark. Before this
// was handled, the BOM became an `Unknown` token, which cleared the
// statement-start flag and stopped the `%macro` on line 1 from being recognised
// as a definition — so Klew reported the macro as called-but-never-defined and
// lost the parameter binding for its whole body. A comment added at the top of
// a file was enough to trigger it, because that is when an editor rewrites the
// file and adds the mark.

const BOM: &str = "\u{feff}";

#[test]
fn a_leading_byte_order_mark_is_trivia() {
    let source = format!("{BOM}%macro build(ds=);");
    let result = lex_str(&source);

    let first = result.tokens.first().expect("a token");
    assert!(
        first.is_trivia(),
        "the mark must not start a statement, got {:?}",
        first.kind
    );
    assert_eq!(
        first.text(&result.source),
        BOM,
        "and it must cover exactly the mark"
    );
}

#[test]
fn a_byte_order_mark_does_not_hide_the_first_token() {
    let with = lex_str(&format!("{BOM}%macro build(ds=);"));
    let without = lex_str("%macro build(ds=);");

    assert_eq!(
        significant(&with),
        significant(&without),
        "a byte order mark must not change what the file means"
    );
}

#[test]
fn a_file_with_a_byte_order_mark_still_reconstructs_exactly() {
    // The critical property (CONSTRAINTS): tokens tile the source. Handling the
    // mark by deleting it would break this and every span after it.
    let source = format!("{BOM}data work.x;\n   set raw.y;\nrun;\n");
    let result = lex_str(&source);

    let rebuilt: String = result
        .tokens
        .iter()
        .map(|t| t.text(&result.source))
        .collect();
    assert_eq!(rebuilt, result.source);
}

#[test]
fn a_mark_in_the_middle_of_a_file_is_not_treated_as_whitespace() {
    // Only a *leading* mark is an encoding artifact. One in the middle is real
    // corruption and must stay visible rather than being quietly swallowed.
    let source = format!("data work.x;{BOM}\nrun;\n");
    let result = lex_str(&source);

    // It lexes as a Word, because a non-ASCII byte can begin a Latin-1
    // identifier. What matters is only that it is not trivia: swallowing it as
    // whitespace would hide real file corruption.
    let mark = result
        .tokens
        .iter()
        .find(|t| t.text(&result.source) == BOM)
        .expect("the mark is still in the token stream");

    assert!(
        !mark.is_trivia(),
        "only a leading mark is an encoding artifact; this one is corruption"
    );
}

#[test]
fn a_bare_byte_order_mark_is_not_a_panic() {
    let result = lex_str(BOM);
    assert_eq!(result.tokens.len(), 1);
    assert_eq!(result.source, BOM);
}
