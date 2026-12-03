/// Errors stop the program. Warnings are printed and do not change the exit
/// code: they point at something a reader would call a mistake in structure,
/// which is advice, not a refusal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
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
}

impl Diagnostic {
    pub fn new(code: &'static str, message: impl Into<String>, start: usize, len: usize) -> Self {
        let message = message.into();
        Diagnostic { severity: Severity::Error, code, label: message.clone(), message, start, len: len.max(1), help: None }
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
