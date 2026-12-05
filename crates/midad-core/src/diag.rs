/// Errors stop the program. Warnings are printed and do not change the exit
/// code: they point at something a reader would call a mistake in structure,
/// which is advice, not a refusal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
}

/// The two sides of a mismatch: the type or target the checker wanted, and the
/// one it found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sides {
    pub expected: Box<str>,
    pub actual: Box<str>,
}

/// A single diagnostic pointing at a byte range of the original `.md` file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub severity: Severity,
    pub code: &'static str,
    pub message: String,
    pub label: String,
    pub start: usize,
    pub len: usize,
    pub help: Option<String>,
    /// The two sides of a mismatch, when the checker knows both. One boxed
    /// pair rather than two fields: a `Diagnostic` is built on the recursive
    /// paths of the parser and the checker, where its size is paid per level of
    /// nesting, and clippy's `result_large_err` measures it too.
    pub sides: Option<Box<Sides>>,
}

impl Diagnostic {
    pub fn new(code: &'static str, message: impl Into<String>, start: usize, len: usize) -> Self {
        let message = message.into();
        Diagnostic {
            severity: Severity::Error,
            code,
            label: message.clone(),
            message,
            start,
            len: len.max(1),
            help: None,
            sides: None,
        }
    }
    /// A structural warning: printed, never fatal. The code starts with `W` so
    /// it cannot be mistaken for an error code.
    pub fn warn(code: &'static str, message: impl Into<String>, start: usize, len: usize) -> Self {
        Diagnostic { severity: Severity::Warning, ..Diagnostic::new(code, message, start, len) }
    }
    pub fn is_warning(&self) -> bool {
        self.severity == Severity::Warning
    }
    pub fn help(mut self, h: impl Into<String>) -> Self {
        self.help = Some(h.into());
        self
    }
    /// The two sides of a mismatch, for a reader that is not a person: an
    /// editor, a linter, or a model that has to repair the program. Both are
    /// short type or target names, never a sentence.
    /// What the checker wanted and what it found, for a reader that is not a
    /// person: an editor, a linter, or a model that has to repair the program.
    /// Both are short type or target names, never a sentence.
    pub fn set_sides(&mut self, expected: &str, actual: &str) {
        self.sides = Some(Box::new(Sides { expected: expected.into(), actual: actual.into() }));
    }
    pub fn expected(&self) -> Option<&str> {
        self.sides.as_ref().map(|s| &*s.expected)
    }
    pub fn actual(&self) -> Option<&str> {
        self.sides.as_ref().map(|s| &*s.actual)
    }
    /// 1-based (line, column) of the diagnostic start in `src`.
    pub fn line_col(&self, src: &str) -> (usize, usize) {
        let upto = self.start.min(src.len());
        let head = src.as_bytes().get(..upto).unwrap_or(&[]);
        let line = head.iter().filter(|b| **b == b'\n').count() + 1;
        let col = match head.iter().rposition(|b| *b == b'\n') {
            Some(p) => upto - p,
            None => upto + 1,
        };
        (line, col)
    }
}
