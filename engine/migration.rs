use std::fmt::Write;

pub const RISK_CARD: &str = "Tower of Migrations";

#[derive(Debug)]
pub struct Finding {
    file: Option<String>,
    line: usize,
    operation: &'static str,
}

struct Line<'a> {
    text: &'a str,
    number: usize,
    added: bool,
}

struct Token<'a> {
    text: &'a str,
    line: usize,
    added: bool,
}

impl Token<'_> {
    fn is(&self, keyword: &str) -> bool {
        self.text.eq_ignore_ascii_case(keyword)
    }
}

pub fn scan(input: &str) -> Vec<Finding> {
    if !input
        .lines()
        .any(|line| line.starts_with("@@ -") || line.starts_with("diff --git "))
    {
        let lines = input
            .lines()
            .enumerate()
            .map(|(index, text)| Line {
                text,
                number: index + 1,
                added: true,
            })
            .collect::<Vec<_>>();
        return scan_lines(None, &lines);
    }

    let mut findings = Vec::new();
    let mut file = None;
    let mut lines = Vec::new();
    let mut hunk = None;
    for line in input.lines() {
        if line.starts_with("diff --git ") {
            findings.extend(scan_lines(file, &lines));
            lines.clear();
            file = None;
            hunk = None;
        } else if line.starts_with("@@ -") {
            findings.extend(scan_lines(file.clone(), &lines));
            lines.clear();
            hunk = line.split_whitespace().nth(2).and_then(|range| {
                let range = range.strip_prefix('+')?;
                let (start, count) = range.split_once(',').unwrap_or((range, "1"));
                Some((start.parse::<usize>().ok()?, count.parse::<usize>().ok()?))
            });
        } else if let Some((number, remaining)) = hunk.as_mut().filter(|(_, count)| *count > 0) {
            match line.as_bytes().first() {
                Some(b' ' | b'+') => {
                    lines.push(Line {
                        text: &line[1..],
                        number: *number,
                        added: line.starts_with('+'),
                    });
                    *number = number.saturating_add(1);
                    *remaining -= 1;
                }
                Some(b'-' | b'\\') => {}
                _ => hunk = None,
            }
        } else if let Some(path) = line.strip_prefix("+++ ") {
            let path = path.split('\t').next().unwrap_or(path).trim_matches('"');
            file = Some(path.strip_prefix("b/").unwrap_or(path).to_owned());
        }
    }
    findings.extend(scan_lines(file, &lines));
    findings
}

fn scan_lines(file: Option<String>, lines: &[Line<'_>]) -> Vec<Finding> {
    if file
        .as_ref()
        .is_some_and(|name| !name.to_ascii_lowercase().ends_with(".sql"))
    {
        return Vec::new();
    }
    let tokens = tokenize(lines);
    let mut findings = Vec::new();
    for statement in tokens
        .split(|token| token.is(";"))
        .filter(|tokens| !tokens.is_empty())
    {
        let starts_with = |first, second| {
            statement.first().is_some_and(|token| token.is(first))
                && statement.get(1).is_some_and(|token| token.is(second))
        };
        let mut add = |tokens: &[Token<'_>], operation| {
            if let Some(changed) = tokens.iter().find(|token| token.added) {
                findings.push(Finding {
                    file: file.clone(),
                    line: changed.line,
                    operation,
                });
            }
        };

        if starts_with("DROP", "TABLE") {
            add(statement, "DROP TABLE");
        } else if statement[0].is("TRUNCATE") {
            add(statement, "TRUNCATE");
        } else {
            let alter = starts_with("ALTER", "TABLE");
            let fragment = file.is_some()
                && (starts_with("DROP", "COLUMN") || starts_with("RENAME", "COLUMN"));
            if alter || fragment {
                for (index, pair) in statement.windows(2).enumerate() {
                    if !pair[1].is("COLUMN") {
                        continue;
                    }
                    let operation = if pair[0].is("DROP") {
                        "DROP COLUMN"
                    } else if pair[0].is("RENAME") {
                        "RENAME COLUMN"
                    } else {
                        continue;
                    };
                    let end = statement[index + 2..]
                        .iter()
                        .position(|token| token.is(","))
                        .map_or(statement.len(), |offset| index + 2 + offset);
                    let clause = &statement[index..end];
                    add(clause, operation);
                }
            }
        }
    }
    findings
}

fn tokenize<'a>(lines: &[Line<'a>]) -> Vec<Token<'a>> {
    let mut tokens = Vec::new();
    let mut block_depth: usize = 0;
    let mut quote = None;
    let mut dollar_quote: Option<&str> = None;

    for line in lines {
        let bytes = line.text.as_bytes();
        let mut at = 0;
        while at < bytes.len() {
            let rest = &bytes[at..];
            let byte = bytes[at];
            if block_depth > 0 {
                if rest.starts_with(b"*/") {
                    block_depth -= 1;
                    at += 2;
                } else if rest.starts_with(b"/*") {
                    block_depth += 1;
                    at += 2;
                } else {
                    at += 1;
                }
                continue;
            }
            if let Some(delimiter) = dollar_quote {
                if rest.starts_with(delimiter.as_bytes()) {
                    at += delimiter.len();
                    dollar_quote = None;
                } else {
                    at += 1;
                }
                continue;
            }
            if let Some(delimiter) = quote {
                if byte == delimiter {
                    if bytes.get(at + 1) == Some(&delimiter) {
                        at += 2;
                        continue;
                    }
                    quote = None;
                }
                at += 1;
                continue;
            }
            if rest.starts_with(b"--") {
                break;
            }
            if rest.starts_with(b"/*") {
                block_depth = 1;
                at += 2;
                continue;
            }
            if byte.is_ascii_whitespace() {
                at += 1;
                continue;
            }
            let start = at;
            let text = match byte {
                b'\'' | b'"' | b'`' | b'[' => {
                    quote = Some(if byte == b'[' { b']' } else { byte });
                    at += 1;
                    ""
                }
                b'$' => {
                    let tag = rest[1..]
                        .iter()
                        .take_while(|byte| byte.is_ascii_alphanumeric() || **byte == b'_')
                        .count();
                    if rest.get(tag + 1) == Some(&b'$') {
                        at += tag + 2;
                        dollar_quote = Some(&line.text[start..at]);
                    } else {
                        at += 1;
                    }
                    ""
                }
                b';' | b',' => {
                    at += 1;
                    &line.text[start..at]
                }
                byte if word_byte(byte) => {
                    at += rest.iter().take_while(|byte| word_byte(**byte)).count();
                    &line.text[start..at]
                }
                _ => {
                    at += 1;
                    ""
                }
            };
            tokens.push(Token {
                text,
                line: line.number,
                added: line.added,
            });
        }
    }
    tokens
}

fn word_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_' || !byte.is_ascii()
}

pub fn render_card(findings: &[Finding], limit: usize) -> String {
    if findings.is_empty() {
        return "Temperance\nNo matching migration risks in the supplied SQL. Review the full migration before deploying.".to_owned();
    }

    let mut report = format!(
        "{RISK_CARD}\nReview the change before deploying. Check whether the previous app version can run against the new schema."
    );
    report.push('\n');
    for finding in findings.iter().take(limit) {
        let _ = match &finding.file {
            Some(file) => write!(
                report,
                "\n    {file}:{}: {}",
                finding.line, finding.operation
            ),
            None => write!(report, "\n    line {}: {}", finding.line, finding.operation),
        };
    }
    if findings.len() > limit {
        let _ = write!(report, "\n… and {} more", findings.len() - limit);
    }
    report
}
