/// A single diagnostic pointing at a byte range of the original `.md` file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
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
        Diagnostic { code, label: message.clone(), message, start, len: len.max(1), help: None }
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
