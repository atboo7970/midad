//! Formatter. Rewrites indentation, spacing and blank lines inside executable
//! blocks. Prose, frontmatter and non-mdx code fences are left untouched
//! except for trailing whitespace and runs of blank lines.

const CODE_KINDS: [&str; 4] = ["exec", "fn:", "route:", "command:"];

fn is_code_info(info: &str) -> bool {
    CODE_KINDS.iter().any(|k| if k.ends_with(':') { info.starts_with(k) } else { info == *k })
}

fn is_state(info: &str) -> bool {
    info == "state"
}

fn is_mdx_block(info: &str) -> bool {
    is_code_info(info) || is_state(info) || info == "ai:intent" || info.starts_with("native:")
}

pub fn format_source(src: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut in_front = false;
    let mut front_done = false;
    let mut fence: Option<String> = None; // info of open block
    let mut depth: usize = 0;
    let mut blank = false;
    for (i, raw) in src.lines().enumerate() {
        let line = raw.trim_end();
        if i == 0 && line == "---" {
            in_front = true;
            out.push(line.to_string());
            continue;
        }
        if in_front && !front_done {
            out.push(line.to_string());
            if line == "---" {
                front_done = true;
                in_front = false;
            }
            continue;
        }
        let t = line.trim();
        if let Some(info) = &fence {
            if t.starts_with("```") {
                out.push("```".to_string());
                fence = None;
                depth = 0;
                blank = false;
                continue;
            }
            if t.is_empty() {
                if !blank {
                    out.push(String::new());
                }
                blank = true;
                continue;
            }
            blank = false;
            if is_code_info(info) {
                let word = t.split(|c: char| c.is_whitespace() || c == '(').next().unwrap_or("");
                if word == "end" || word == "else" {
                    depth = depth.saturating_sub(1);
                }
                out.push(format!("{}{}", "  ".repeat(depth), norm_stmt(t)));
                if word == "else" || (word == "if" || word == "while") && (t.ends_with(" then") || t.ends_with(" do")) {
                    depth += 1;
                }
            } else if is_state(info) {
                out.push(norm_state(t));
            } else if is_mdx_block(info) {
                out.push(t.to_string());
            } else {
                out.push(line.to_string());
            }
            continue;
        }
        if t.starts_with("```") {
            let info = t.trim_start_matches('`').trim().to_string();
            out.push(if is_mdx_block(&info) { format!("```{info}") } else { line.to_string() });
            fence = Some(info);
            depth = 0;
            blank = false;
            continue;
        }
        if t.is_empty() {
            if !blank {
                out.push(String::new());
            }
            blank = true;
        } else {
            blank = false;
            out.push(line.to_string());
        }
    }
    while out.last().is_some_and(|l| l.is_empty()) {
        out.pop();
    }
    out.push(String::new());
    out.join("\n")
}

/// Normalize `a   =   b` style spacing around the first `=` for let/set, and
/// `key:   value` for header lines. Expressions themselves are not rewritten.
fn norm_stmt(t: &str) -> String {
    for kw in ["let ", "set "] {
        if let Some(rest) = t.strip_prefix(kw) {
            if let Some((n, e)) = rest.split_once('=') {
                return format!("{kw}{} = {}", n.trim(), e.trim());
            }
        }
    }
    for key in ["params:", "returns:"] {
        if let Some(rest) = t.strip_prefix(key) {
            return format!("{key} {}", rest.trim());
        }
    }
    t.to_string()
}

fn norm_state(t: &str) -> String {
    if let Some((n, rest)) = t.split_once(':') {
        if let Some((ty, v)) = rest.split_once('=') {
            return format!("{}: {} = {}", n.trim(), ty.trim(), v.trim());
        }
    }
    t.to_string()
}
