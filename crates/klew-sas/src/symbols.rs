//! The macro variable symbol table and the resolution ladder
//! (`SAS-PARSING.md` §"Macro variable resolution", `DECISIONS.md` D004).
//!
//! Klew does not expand macros. This table answers a narrower question: for
//! this `&name`, at this point in the file, is the value statically knowable —
//! and if not, *why* not. The reason is what lets TRACE001 explain a lineage
//! gap instead of merely announcing one.

use std::collections::HashMap;

use klew_model::{Resolution, SourceSpan, UnresolvableReason};

/// A macro function whose result cannot be known without executing it.
const COMPUTED_FUNCTIONS: &[&str] = &[
    "%sysfunc",
    "%qsysfunc",
    "%sysget",
    "%eval",
    "%sysevalf",
    "%scan",
    "%qscan",
    "%substr",
    "%qsubstr",
    "%sysexec",
    "%symget",
];

#[derive(Debug, Clone)]
struct Value {
    /// The text the variable holds, with any nested references already
    /// resolved as far as they could be.
    text: String,
    resolution: Resolution,
}

#[derive(Debug, Default)]
struct Scope {
    vars: HashMap<String, Value>,
}

/// Global scope plus one scope per open macro definition.
#[derive(Debug)]
pub struct SymbolTable {
    global: Scope,
    locals: Vec<Scope>,
}

impl Default for SymbolTable {
    fn default() -> Self {
        Self::new()
    }
}

impl SymbolTable {
    pub fn new() -> Self {
        SymbolTable {
            global: Scope::default(),
            locals: Vec::new(),
        }
    }

    pub fn enter_macro(&mut self) {
        self.locals.push(Scope::default());
    }

    pub fn leave_macro(&mut self) {
        self.locals.pop();
    }

    /// Declares a macro parameter. Its value is whatever the call site passes,
    /// which pass 2 does not simulate, so the default is used when present and
    /// the parameter is otherwise unresolvable.
    pub fn declare_param(&mut self, name: &str, default: Option<&str>, at: SourceSpan) {
        let value = match default {
            Some(text) if !text.is_empty() => Value {
                text: text.to_string(),
                resolution: Resolution::ResolvedMacroVar {
                    source: at,
                    resolved_from: format!("macro parameter default {name}={text}"),
                },
            },
            _ => Value {
                text: String::new(),
                resolution: Resolution::Unresolvable {
                    raw_text: format!("&{name}"),
                    reason: UnresolvableReason::RuntimeMacroVariable,
                },
            },
        };
        self.scope_mut().vars.insert(upper(name), value);
    }

    /// Binds a parameter to the value a call site passed, already resolved in
    /// the caller's scope. This is resolution, not expansion: the argument's
    /// text is substituted, but `%do` and `%if` inside the body remain
    /// unevaluated.
    pub fn bind_param(&mut self, name: &str, text: String, resolution: Resolution) {
        self.scope_mut()
            .vars
            .insert(upper(name), Value { text, resolution });
    }

    /// `%local NAME;` — shadows any global of the same name for the rest of
    /// the macro. Getting this wrong points edges at the wrong dataset without
    /// any visible sign.
    pub fn declare_local(&mut self, name: &str) {
        if self.locals.is_empty() {
            return;
        }
        self.scope_mut().vars.insert(
            upper(name),
            Value {
                text: String::new(),
                resolution: Resolution::Unresolvable {
                    raw_text: format!("&{name}"),
                    reason: UnresolvableReason::UnknownMacroVariable,
                },
            },
        );
    }

    /// `%let NAME = value;`. `conditional` is true inside a `%if`, where the
    /// assignment may simply not happen.
    pub fn assign(
        &mut self,
        name: &str,
        raw_value: &str,
        at: SourceSpan,
        conditional: bool,
    ) -> Resolution {
        let resolved = self.resolve_text(raw_value, at);

        let resolution = if conditional {
            Resolution::Unresolvable {
                raw_text: raw_value.to_string(),
                reason: UnresolvableReason::ConditionalAssignment,
            }
        } else if computed_function(raw_value).is_some() {
            Resolution::Unresolvable {
                raw_text: raw_value.to_string(),
                reason: UnresolvableReason::SysfuncComputed,
            }
        } else {
            resolved.resolution.clone()
        };

        // A local `%let` writes to the innermost scope only if the name is
        // already local there; otherwise SAS updates the global.
        let key = upper(name);
        let target_is_local = self
            .locals
            .last()
            .is_some_and(|scope| scope.vars.contains_key(&key));

        let value = Value {
            text: resolved.text,
            resolution: resolution.clone(),
        };

        if target_is_local {
            self.scope_mut().vars.insert(key, value);
        } else {
            self.global.vars.insert(key, value);
        }

        resolution
    }

    /// `call symput`/`symputx` — the value comes from data, so nothing static
    /// can know it.
    pub fn assign_from_data(&mut self, name: &str, reason: UnresolvableReason) {
        self.global.vars.insert(
            upper(name),
            Value {
                text: String::new(),
                resolution: Resolution::Unresolvable {
                    raw_text: format!("&{name}"),
                    reason,
                },
            },
        );
    }

    fn lookup(&self, name: &str) -> Option<&Value> {
        let key = upper(name);
        for scope in self.locals.iter().rev() {
            if let Some(value) = scope.vars.get(&key) {
                return Some(value);
            }
        }
        self.global.vars.get(&key)
    }

    fn scope_mut(&mut self) -> &mut Scope {
        match self.locals.last_mut() {
            Some(scope) => scope,
            None => &mut self.global,
        }
    }

    /// Resolves the `&name` references in a piece of text as far as they go.
    pub fn resolve_text(&self, raw: &str, at: SourceSpan) -> Resolved {
        if let Some(function) = computed_function(raw) {
            return Resolved {
                text: raw.to_string(),
                known_part: strip_references(raw),
                resolution: Resolution::Unresolvable {
                    raw_text: raw.to_string(),
                    reason: UnresolvableReason::SysfuncComputed,
                },
                _function: Some(function.to_string()),
            };
        }

        let references = find_references(raw);
        if references.is_empty() {
            return Resolved {
                text: raw.to_string(),
                known_part: raw.to_string(),
                resolution: Resolution::Literal,
                _function: None,
            };
        }

        // `&&name` needs two passes to resolve and the second depends on a
        // value produced by the first. Klew does not expand macros, so this is
        // where honesty beats cleverness.
        if raw.contains("&&") {
            return Resolved {
                text: raw.to_string(),
                known_part: strip_references(raw),
                resolution: Resolution::Unresolvable {
                    raw_text: raw.to_string(),
                    reason: UnresolvableReason::RuntimeMacroVariable,
                },
                _function: None,
            };
        }

        let mut out = String::new();
        // The known part keeps whatever *did* resolve and drops only what did
        // not: in `work.&domain._pass&i` with domain bound to `ae`, the useful
        // answer is `work.ae_pass`, not `work._pass`.
        let mut known = String::new();
        let mut all_resolved = true;
        let mut worst: Option<UnresolvableReason> = None;
        let mut cursor = 0usize;

        for reference in &references {
            let literal = &raw[cursor..reference.start];
            out.push_str(literal);
            known.push_str(literal);

            match self.lookup(&reference.name) {
                Some(value)
                    if matches!(
                        value.resolution,
                        Resolution::Literal | Resolution::ResolvedMacroVar { .. }
                    ) =>
                {
                    out.push_str(&value.text);
                    known.push_str(&value.text);
                }
                Some(value) => {
                    all_resolved = false;
                    if let Resolution::Unresolvable { reason, .. } = &value.resolution {
                        worst = Some(*reason);
                    }
                }
                None => {
                    all_resolved = false;
                    worst.get_or_insert(UnresolvableReason::UnknownMacroVariable);
                }
            }
            cursor = reference.end;
        }
        let tail = &raw[cursor.min(raw.len())..];
        out.push_str(tail);
        known.push_str(tail);

        let known_part = known;
        let resolution = if all_resolved {
            Resolution::ResolvedMacroVar {
                source: at,
                resolved_from: raw.to_string(),
            }
        } else if known_part.trim_matches(|c| c == '.' || c == '_').is_empty() {
            // Nothing but the reference itself is known.
            Resolution::Unresolvable {
                raw_text: raw.to_string(),
                reason: worst.unwrap_or(UnresolvableReason::UnknownMacroVariable),
            }
        } else {
            Resolution::PartiallyResolved {
                known_part: upper(&known_part),
                raw_text: raw.to_string(),
            }
        };

        Resolved {
            text: if all_resolved { out } else { raw.to_string() },
            known_part,
            resolution,
            _function: None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Resolved {
    /// The text with references substituted where that was possible.
    pub text: String,
    /// The parts of the text that were literal, with references removed.
    pub known_part: String,
    pub resolution: Resolution,
    _function: Option<String>,
}

struct Reference {
    name: String,
    start: usize,
    end: usize,
}

/// Finds `&name` references, consuming a single trailing dot as the
/// terminator, exactly as the lexer does.
fn find_references(text: &str) -> Vec<Reference> {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;

    while i < bytes.len() {
        if bytes[i] != b'&' {
            i += 1;
            continue;
        }
        let start = i;
        i += 1;
        let name_start = i;
        while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
            i += 1;
        }
        if i == name_start {
            continue;
        }
        let name = text[name_start..i].to_string();
        if i < bytes.len() && bytes[i] == b'.' {
            i += 1;
        }
        out.push(Reference {
            name,
            start,
            end: i,
        });
    }
    out
}

/// The literal parts of a name, with every reference removed —
/// `&prefix._adsl` leaves `_adsl`.
/// The names referenced in a piece of text, for callers that need to know
/// what a string depends on.
pub fn reference_names(text: &str) -> Vec<String> {
    find_references(text)
        .into_iter()
        .map(|reference| reference.name)
        .collect()
}

fn strip_references(text: &str) -> String {
    let references = find_references(text);
    let mut out = String::new();
    let mut cursor = 0;
    for reference in references {
        out.push_str(&text[cursor..reference.start]);
        cursor = reference.end;
    }
    out.push_str(&text[cursor.min(text.len())..]);
    out
}

fn computed_function(text: &str) -> Option<&'static str> {
    let lower = text.to_ascii_lowercase();
    COMPUTED_FUNCTIONS
        .iter()
        .find(|f| lower.contains(*f))
        .copied()
}

fn upper(text: &str) -> String {
    text.trim().to_ascii_uppercase()
}

/// Normalizes a dataset name the way `DATA-MODEL.md` requires: uppercase, and
/// always `LIB.NAME` with a bare name landing in `WORK`. Deduplication in the
/// graph depends entirely on this being right.
pub fn normalize_dataset(name: &str) -> String {
    let trimmed = name.trim().trim_end_matches(';');
    let upper = trimmed.to_ascii_uppercase();

    match upper.split_once('.') {
        Some((lib, member)) if !lib.is_empty() && !member.is_empty() => {
            format!("{lib}.{member}")
        }
        _ => format!("WORK.{upper}"),
    }
}
