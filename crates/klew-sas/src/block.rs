use std::ops::Range;

use klew_model::SourceSpan;

/// What a block is. Pass 1 identifies boundaries only — nothing here says
/// which datasets a step touches, which is Phase 3's job.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum BlockKind {
    /// `%macro NAME(params);` … `%mend;`
    MacroDef {
        /// Uppercased, as SAS macro names are case-insensitive.
        name: String,
        params: Vec<MacroParam>,
    },
    /// `data ...;` … `run;`
    DataStep,
    /// `proc NAME ...;` … `run;` or `quit;`
    ProcStep {
        /// Uppercased. Recorded even for procs Klew knows nothing about.
        name: String,
    },
    /// `%include "path";`
    Include,
    /// `%let NAME = value;`
    Let { name: String },
    /// `libname LIBREF ...;`
    Libname { libref: String },
    /// `filename FILEREF ...;`
    Filename { fileref: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MacroParam {
    /// Uppercased.
    pub name: String,
    /// `None` for a positional parameter; `Some("")` for `key=` with no
    /// default, which is the common clinical idiom.
    pub default: Option<String>,
}

/// How a block ended. Distinguishing these is the point of the phase: SAS
/// allows implicit termination, so a missing `run;` is normal code that must be
/// reported without being treated as an error.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Terminator {
    /// `run;`
    Run,
    /// `quit;`
    Quit,
    /// `%mend;`
    Mend,
    /// The statement's own `;` — for single-statement blocks.
    Semicolon,
    /// Closed by the start of the next step, as SAS itself does.
    ImplicitNextStep,
    /// Closed by `%mend` while still open.
    ImplicitMacroEnd,
    /// The file ended first.
    EndOfFile,
}

impl Terminator {
    /// True where the source said explicitly where the block ended.
    pub fn is_explicit(&self) -> bool {
        matches!(
            self,
            Terminator::Run | Terminator::Quit | Terminator::Mend | Terminator::Semicolon
        )
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Block {
    pub kind: BlockKind,
    pub span: SourceSpan,
    /// Indices into the token stream this block was parsed from, covering the
    /// block including its terminator.
    pub tokens: Range<u32>,
    pub terminator: Terminator,
    /// Steps inside a macro definition, or a macro defined inside a macro.
    pub children: Vec<Block>,
}

impl Block {
    /// The block and all its descendants, parents before children.
    pub fn walk(&self) -> Vec<&Block> {
        let mut out = vec![self];
        for child in &self.children {
            out.extend(child.walk());
        }
        out
    }

    /// A short label for diagnostics and test failures: `macro BUILD_DOMAIN`,
    /// `proc SORT`, `data step`.
    pub fn label(&self) -> String {
        match &self.kind {
            BlockKind::MacroDef { name, .. } => format!("macro {name}"),
            BlockKind::DataStep => "data step".to_string(),
            BlockKind::ProcStep { name } => format!("proc {name}"),
            BlockKind::Include => "%include".to_string(),
            BlockKind::Let { name } => format!("%let {name}"),
            BlockKind::Libname { libref } => format!("libname {libref}"),
            BlockKind::Filename { fileref } => format!("filename {fileref}"),
        }
    }
}
