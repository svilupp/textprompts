//! Lexing and structural parsing for prepared v2 prompt bodies.
use std::collections::HashSet;

use crate::{Error, ErrorKind};

#[derive(Debug)]
pub(crate) enum Node {
    Text(String),
    Variable(String),
    If {
        flag: String,
        negated: bool,
        body: Vec<Node>,
        otherwise: Option<Vec<Node>>,
    },
    Switch {
        flag: String,
        cases: Vec<(String, Vec<Node>)>,
        otherwise: Option<Vec<Node>>,
    },
}

// Bound both parser recursion and the recursive AST traversals that follow it.
// Normal prompts, including the specification's depth-20 cases, fit comfortably.
const MAX_NESTING: usize = 128;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Text,
    Variable,
    If,
    IfNot,
    Switch,
    Case,
    Else,
    End,
}

#[derive(Debug)]
struct Token {
    kind: Kind,
    value: String,
    line: usize,
    column: usize,
    // Determine placement against the original source, before stripping any
    // keyword lines. Adjacent variables and escaped braces count as content.
    alone: bool,
}

impl Token {
    fn error(&self, code: &'static str, message: impl Into<String>) -> Error {
        Error::coded(ErrorKind::Parse, code, message).at(self.line, self.column)
    }

    fn describe(&self) -> String {
        match self.kind {
            Kind::Text => "<text>".to_owned(),
            Kind::Variable => format!("{{{}}}", self.value),
            Kind::If => format!("{{if {}}}", self.value),
            Kind::IfNot => format!("{{if !{}}}", self.value),
            Kind::Switch => format!("{{switch {}}}", self.value),
            Kind::Case => format!("{{case {}}}", self.value),
            Kind::Else => "{else}".to_owned(),
            Kind::End => "{end}".to_owned(),
        }
    }
}

// Match the reference implementation's ECMAScript whitespace for tag checks,
// line placement and switch interstitial text (including BOM as whitespace).
pub(super) fn is_space(ch: char) -> bool {
    matches!(ch, '\u{0009}'..='\u{000d}' | ' ' | '\u{00a0}' | '\u{1680}'
        | '\u{2000}'..='\u{200a}' | '\u{2028}' | '\u{2029}' | '\u{202f}'
        | '\u{205f}' | '\u{3000}' | '\u{feff}')
}

fn validate_identifier(name: &str, context: &str, at: &Token) -> Result<(), Error> {
    if name.is_empty() {
        return Err(at.error("E_BAD_TAG", format!("Empty identifier in {context}")));
    }
    if !crate::is_identifier(name) {
        let reason = if name.contains('-') {
            "dashes are not allowed (use snake_case)"
        } else if name.as_bytes().first().is_some_and(u8::is_ascii_digit) {
            "identifiers must start with a letter or underscore"
        } else {
            "must match [a-zA-Z_][a-zA-Z0-9_]*"
        };
        return Err(at.error(
            "E_INVALID_IDENTIFIER",
            format!("Invalid identifier '{name}' in {context}: {reason}"),
        ));
    }
    if crate::is_reserved(name) {
        return Err(at.error(
            "E_RESERVED_IDENTIFIER",
            format!("Reserved keyword '{name}' cannot be used as an identifier in {context}"),
        ));
    }
    Ok(())
}

fn classify_tag(inner: &str, at: &Token) -> Result<(Kind, String), Error> {
    if inner.is_empty() {
        return Err(at.error(
            "E_BAD_TAG",
            "Empty placeholder '{}' is not supported in v2 (use a named variable like {name})",
        ));
    }
    if inner.bytes().all(|ch| ch.is_ascii_digit()) {
        return Err(at.error(
            "E_BAD_TAG",
            format!(
                "Positional placeholder '{{{inner}}}' is not supported in v2 (use a named variable)"
            ),
        ));
    }
    if inner.starts_with(is_space) || inner.ends_with(is_space) {
        return Err(at.error(
            "E_BAD_TAG",
            format!("Whitespace inside braces is not allowed: '{{{inner}}}'"),
        ));
    }

    let head = inner.split(is_space).next().unwrap_or("");
    let lowercase = head.to_ascii_lowercase();
    let keyword = matches!(lowercase.as_str(), "if" | "switch" | "case")
        || (matches!(lowercase.as_str(), "else" | "end") && inner == head);
    if keyword && head != lowercase {
        return Err(at.error(
            "E_BAD_TAG",
            format!("Keywords must be lowercase: '{{{inner}}}'"),
        ));
    }

    match inner {
        "else" => return Ok((Kind::Else, String::new())),
        "end" => return Ok((Kind::End, String::new())),
        "if" | "switch" => {
            return Err(at.error(
                "E_BAD_TAG",
                format!("Bare '{{{inner}}}' is missing a flag name"),
            ));
        }
        "case" => return Err(at.error("E_BAD_TAG", "Bare '{case}' is missing a value")),
        _ => {}
    }

    if let Some(rest) = inner.strip_prefix("if ") {
        let trimmed = rest.trim_start_matches(' ');
        let (kind, name) = if let Some(name) = trimmed.strip_prefix('!') {
            if rest.starts_with(' ') {
                return Err(at.error(
                    "E_BAD_TAG",
                    format!("Negation '{{if !flag}}' requires exactly one space after 'if': '{{{inner}}}'"),
                ));
            }
            if name.is_empty() {
                return Err(at.error("E_BAD_TAG", "Bare '{if !}' is missing a flag name"));
            }
            if name.starts_with(is_space) {
                return Err(at.error(
                    "E_BAD_TAG",
                    format!(
                        "Negation '!' must be immediately adjacent to the identifier: '{{{inner}}}'"
                    ),
                ));
            }
            (Kind::IfNot, name)
        } else {
            (Kind::If, trimmed)
        };
        validate_identifier(name, &format!("{{{inner}}}"), at)?;
        return Ok((kind, name.to_owned()));
    }
    for (prefix, kind) in [("switch ", Kind::Switch), ("case ", Kind::Case)] {
        if let Some(rest) = inner.strip_prefix(prefix) {
            let name = rest.trim_start_matches(' ');
            if kind == Kind::Case && name.starts_with('!') {
                return Err(at.error(
                    "E_BAD_TAG",
                    format!("Negation is not allowed in '{{case}}': '{{{inner}}}'"),
                ));
            }
            validate_identifier(name, &format!("{{{inner}}}"), at)?;
            return Ok((kind, name.to_owned()));
        }
    }
    validate_identifier(inner, &format!("{{{inner}}}"), at)?;
    Ok((Kind::Variable, inner.to_owned()))
}

fn tokenize(source: &str) -> Result<Vec<Token>, Error> {
    let mut tokens = Vec::new();
    let mut text = String::new();
    let (mut text_line, mut text_column) = (1, 1);
    let (mut position, mut line, mut column) = (0, 1, 1);
    let mut line_has_content = false;

    while position < source.len() {
        // position advances only over complete UTF-8 characters or ASCII tags.
        let ch = source[position..].chars().next().unwrap();
        let doubled =
            matches!(ch, '{' | '}') && source.as_bytes().get(position + 1) == Some(&(ch as u8));
        if ch == '{' && !doubled {
            if !text.is_empty() {
                tokens.push(Token {
                    kind: Kind::Text,
                    value: std::mem::take(&mut text),
                    line: text_line,
                    column: text_column,
                    alone: false,
                });
            }
            let mut token = Token {
                kind: Kind::Variable,
                value: String::new(),
                line,
                column,
                alone: false,
            };
            let mut end = None;
            for (offset, candidate) in source[position + 1..].char_indices() {
                match candidate {
                    '}' => {
                        end = Some(position + 1 + offset);
                        break;
                    }
                    '{' | '\n' => break,
                    _ => {}
                }
            }
            let end = end
                .ok_or_else(|| token.error("E_BAD_TAG", "Unterminated tag: missing closing '}'"))?;
            let inner = &source[position + 1..end];
            let (kind, value) = classify_tag(inner, &token)?;
            token.kind = kind;
            token.value = value;
            token.alone = !line_has_content
                && source[end + 1..]
                    .chars()
                    .take_while(|&next| next != '\n')
                    .all(is_space);
            tokens.push(token);
            // Use UTF-16 columns to agree with the TypeScript reference for
            // non-BMP prose preceding a tag. Locations remain one-based.
            column += source[position..=end].encode_utf16().count();
            position = end + 1;
            line_has_content = true;
            continue;
        }

        if text.is_empty() {
            text_line = line;
            text_column = column;
        }
        text.push(ch);
        if ch == '\n' {
            line += 1;
            column = 1;
            line_has_content = false;
        } else {
            column += if doubled { 2 } else { ch.len_utf16() };
            line_has_content |= !is_space(ch);
        }
        position += if doubled { 2 } else { ch.len_utf8() };
    }
    if !text.is_empty() {
        tokens.push(Token {
            kind: Kind::Text,
            value: text,
            line: text_line,
            column: text_column,
            alone: false,
        });
    }
    Ok(tokens)
}

fn trim_last_keyword_line(nodes: &mut Vec<Node>) {
    if let Some(Node::Text(text)) = nodes.last_mut() {
        let keep = text.rfind('\n').map_or(0, |position| position + 1);
        text.truncate(keep);
        if text.is_empty() {
            nodes.pop();
        }
    }
}

struct Parser {
    tokens: Vec<Token>,
    index: usize,
}

impl Parser {
    fn strip_following_keyword_line(&mut self) {
        if let Some(token) = self.tokens.get_mut(self.index)
            && token.kind == Kind::Text
        {
            let drop = token.value.find('\n').map_or(token.value.len(), |p| p + 1);
            token.value.drain(..drop);
        }
    }

    fn check_form(&self, opener: usize, keyword: usize) -> Result<(), Error> {
        let opening = &self.tokens[opener];
        let token = &self.tokens[keyword];
        let requirement = if opening.alone && !token.alone {
            Some("block-form keyword must be alone on its line")
        } else if !opening.alone && token.line != opening.line {
            Some("inline-form keyword must be on the same line as the opener")
        } else {
            None
        };
        if let Some(requirement) = requirement {
            return Err(token.error(
                "E_MIXED_FORM",
                format!(
                    "Mixed inline/block form in {} at '{}': {requirement}",
                    opening.describe(),
                    token.describe()
                ),
            ));
        }
        Ok(())
    }

    fn unclosed(&self, opener: usize, after_else: bool) -> Error {
        let token = &self.tokens[opener];
        let suffix = if after_else { " after '{else}'" } else { "" };
        token.error(
            if token.kind == Kind::Switch {
                "E_UNCLOSED_SWITCH"
            } else {
                "E_UNCLOSED_IF"
            },
            format!("Unclosed '{}': missing '{{end}}'{suffix}", token.describe()),
        )
    }

    fn parse_until(&mut self, stops: &[Kind], depth: usize) -> Result<Vec<Node>, Error> {
        let mut nodes = Vec::new();
        while self.index < self.tokens.len() {
            let token = &self.tokens[self.index];
            if stops.contains(&token.kind) {
                break;
            }
            match token.kind {
                Kind::Text => {
                    let value = std::mem::take(&mut self.tokens[self.index].value);
                    if !value.is_empty() {
                        nodes.push(Node::Text(value));
                    }
                    self.index += 1;
                }
                Kind::Variable => {
                    nodes.push(Node::Variable(token.value.clone()));
                    self.index += 1;
                }
                Kind::If | Kind::IfNot | Kind::Switch => {
                    if depth >= MAX_NESTING {
                        return Err(token.error(
                            "E_BAD_TAG",
                            format!(
                                "Conditional nesting exceeds the supported limit of {MAX_NESTING}"
                            ),
                        ));
                    }
                    let block = token.alone;
                    let node = if token.kind == Kind::Switch {
                        self.parse_switch(depth + 1)?
                    } else {
                        self.parse_if(depth + 1)?
                    };
                    if block {
                        trim_last_keyword_line(&mut nodes);
                    }
                    nodes.push(node);
                }
                Kind::End => {
                    return Err(token.error(
                        "E_EXTRA_END",
                        "Unexpected '{end}' with no matching '{if}' or '{switch}'",
                    ));
                }
                Kind::Else => {
                    return Err(token.error(
                        "E_ELSE_BEFORE_CASE",
                        "Unexpected '{else}' outside any '{if}' or '{switch}'",
                    ));
                }
                Kind::Case => {
                    return Err(token.error(
                        "E_BAD_TAG",
                        format!("Unexpected '{}' outside any '{{switch}}'", token.describe()),
                    ));
                }
            }
        }
        Ok(nodes)
    }

    fn parse_if(&mut self, depth: usize) -> Result<Node, Error> {
        let opener = self.index;
        let block = self.tokens[opener].alone;
        let negated = self.tokens[opener].kind == Kind::IfNot;
        self.index += 1;
        if block {
            self.strip_following_keyword_line();
        }
        let mut body = self.parse_until(&[Kind::Else, Kind::End], depth)?;
        if self.index == self.tokens.len() {
            return Err(self.unclosed(opener, false));
        }
        self.check_form(opener, self.index)?;
        if block {
            trim_last_keyword_line(&mut body);
        }

        let otherwise = if self.tokens[self.index].kind == Kind::Else {
            self.index += 1;
            if block {
                self.strip_following_keyword_line();
            }
            let mut branch = self.parse_until(&[Kind::End], depth)?;
            if self.index == self.tokens.len() {
                return Err(self.unclosed(opener, true));
            }
            self.check_form(opener, self.index)?;
            if block {
                trim_last_keyword_line(&mut branch);
            }
            Some(branch)
        } else {
            None
        };
        self.index += 1; // Matching end, guaranteed by parse_until above.
        if block {
            self.strip_following_keyword_line();
        }
        Ok(Node::If {
            flag: self.tokens[opener].value.clone(),
            negated,
            body,
            otherwise,
        })
    }

    fn parse_switch(&mut self, depth: usize) -> Result<Node, Error> {
        let opener = self.index;
        let block = self.tokens[opener].alone;
        self.index += 1;
        while let Some(token) = self.tokens.get(self.index) {
            match token.kind {
                Kind::Case | Kind::Else | Kind::End => break,
                Kind::Text if token.value.chars().all(is_space) => self.index += 1,
                _ => {
                    return Err(token.error(
                        "E_TEXT_BEFORE_FIRST_CASE",
                        format!(
                            "Content {} between '{}' and first '{{case}}': only '{{case}}' branches are allowed inside a switch",
                            token.describe(),
                            self.tokens[opener].describe()
                        ),
                    ));
                }
            }
        }
        let first = self.tokens.get(self.index);
        if first.is_none_or(|token| token.kind == Kind::End) {
            return Err(self.tokens[opener].error(
                "E_SWITCH_NO_CASES",
                format!(
                    "Switch on '{}' has no cases; remove the switch or add cases",
                    self.tokens[opener].value
                ),
            ));
        }
        if first.is_some_and(|token| token.kind == Kind::Else) {
            return Err(self.tokens[self.index].error(
                "E_ELSE_BEFORE_CASE",
                format!(
                    "'{{else}}' before any '{{case}}' in switch on '{}'",
                    self.tokens[opener].value
                ),
            ));
        }

        let mut cases = Vec::new();
        let mut seen = HashSet::new();
        let mut otherwise = None;
        while let Some(token) = self.tokens.get(self.index) {
            match token.kind {
                Kind::End => break,
                Kind::Case => {
                    self.check_form(opener, self.index)?;
                    if !seen.insert(token.value.clone()) {
                        return Err(token.error(
                            "E_DUPLICATE_CASE",
                            format!(
                                "Duplicate '{}' in switch on '{}'",
                                token.describe(),
                                self.tokens[opener].value
                            ),
                        ));
                    }
                    let value = token.value.clone();
                    self.index += 1;
                    if block {
                        self.strip_following_keyword_line();
                    }
                    let mut body = self.parse_until(&[Kind::Case, Kind::Else, Kind::End], depth)?;
                    if block {
                        trim_last_keyword_line(&mut body);
                    }
                    cases.push((value, body));
                }
                Kind::Else => {
                    self.check_form(opener, self.index)?;
                    self.index += 1;
                    if block {
                        self.strip_following_keyword_line();
                    }
                    let mut body = self.parse_until(&[Kind::End, Kind::Case, Kind::Else], depth)?;
                    let stop = self
                        .tokens
                        .get(self.index)
                        .ok_or_else(|| self.unclosed(opener, false))?;
                    match stop.kind {
                        Kind::Case => {
                            return Err(stop.error(
                                "E_ELSE_BEFORE_CASE",
                                format!("'{}' appears after '{{else}}' in switch on '{}': the '{{else}}' branch must come last", stop.describe(), self.tokens[opener].value),
                            ));
                        }
                        Kind::Else => {
                            return Err(stop.error(
                                "E_ELSE_BEFORE_CASE",
                                format!(
                                    "Multiple '{{else}}' branches in switch on '{}'",
                                    self.tokens[opener].value
                                ),
                            ));
                        }
                        _ => {}
                    }
                    if block {
                        trim_last_keyword_line(&mut body);
                    }
                    otherwise = Some(body);
                }
                _ => {
                    return Err(token.error(
                        "E_BAD_TAG",
                        format!(
                            "Unexpected {} inside '{}'",
                            token.describe(),
                            self.tokens[opener].describe()
                        ),
                    ));
                }
            }
        }
        if self.index == self.tokens.len() {
            return Err(self.unclosed(opener, false));
        }
        self.check_form(opener, self.index)?;
        self.index += 1;
        if block {
            self.strip_following_keyword_line();
        }
        Ok(Node::Switch {
            flag: self.tokens[opener].value.clone(),
            cases,
            otherwise,
        })
    }
}

/// Parse a body after BOM, newline, frontmatter and optional dedent preparation.
pub(crate) fn parse(source: &str) -> Result<Vec<Node>, Error> {
    if source.chars().all(is_space) {
        return Err(
            Error::coded(ErrorKind::Parse, "E_EMPTY_PROMPT", "Prompt body is empty").at(1, 1),
        );
    }
    Parser {
        tokens: tokenize(source)?,
        index: 0,
    }
    .parse_until(&[], 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    // This deliberately small renderer verifies parser-owned whitespace and
    // branch structure independently of semantic reconciliation/rendering.
    fn render(nodes: &[Node], enabled: bool, choice: &str) -> String {
        let mut output = String::new();
        for node in nodes {
            match node {
                Node::Text(text) => output.push_str(text),
                Node::Variable(name) => output.push_str(match name.as_str() {
                    "first" => "A",
                    "last" => "B",
                    _ => "VALUE",
                }),
                Node::If {
                    negated,
                    body,
                    otherwise,
                    ..
                } => {
                    if enabled != *negated {
                        output.push_str(&render(body, enabled, choice));
                    } else if let Some(body) = otherwise {
                        output.push_str(&render(body, enabled, choice));
                    }
                }
                Node::Switch {
                    cases, otherwise, ..
                } => {
                    if let Some((_, body)) = cases.iter().find(|(value, _)| value == choice) {
                        output.push_str(&render(body, enabled, choice));
                    } else if let Some(body) = otherwise {
                        output.push_str(&render(body, enabled, choice));
                    }
                }
            }
        }
        output
    }

    #[test]
    fn syntax_lexes_all_tag_forms_and_keeps_keyword_prefix_identifiers() {
        let tokens = tokenize("{_name}{x1}{Ifx}{EndUser}{CaseStudy}{if   flag}{if !other}{switch   tier}{case   free}{else}{end}").unwrap();
        let actual: Vec<_> = tokens
            .iter()
            .map(|token| (token.kind, token.value.as_str()))
            .collect();
        assert_eq!(
            actual,
            [
                (Kind::Variable, "_name"),
                (Kind::Variable, "x1"),
                (Kind::Variable, "Ifx"),
                (Kind::Variable, "EndUser"),
                (Kind::Variable, "CaseStudy"),
                (Kind::If, "flag"),
                (Kind::IfNot, "other"),
                (Kind::Switch, "tier"),
                (Kind::Case, "free"),
                (Kind::Else, ""),
                (Kind::End, ""),
            ]
        );
    }

    #[test]
    fn syntax_escapes_are_adjacent_to_tags_without_eating_them() {
        for (source, expected) in [
            ("a{{b}}c", "a{b}c"),
            ("{{name}}", "{name}"),
            ("}}}}", "}}"),
            ("a}b", "a}b"),
            (r"a\nb", r"a\nb"),
            (r"\{name}", r"\VALUE"),
            ("{{{name}}}", "{VALUE}"),
            ("{{\"answer\": {value}}}", "{\"answer\": VALUE}"),
            ("{{{if f}X{end}}}", "{X}"),
            ("{if f}{{x}}{else}{{y}}{end}", "{x}"),
            ("{name}{{{name}}}", "VALUE{VALUE}"),
        ] {
            let nodes = parse(source).unwrap();
            assert_eq!(render(&nodes, true, "free"), expected, "{source:?}");
        }
    }

    #[test]
    fn syntax_reports_reference_lexical_diagnostics_and_locations() {
        for (source, code, message) in [
            ("{}", "E_BAD_TAG", "Empty placeholder"),
            ("{42}", "E_BAD_TAG", "Positional placeholder"),
            ("{name }", "E_BAD_TAG", "Whitespace inside braces"),
            ("{\tname}", "E_BAD_TAG", "Whitespace inside braces"),
            ("{\u{feff}name}", "E_BAD_TAG", "Whitespace inside braces"),
            ("{IF flag}", "E_BAD_TAG", "lowercase"),
            ("{End}", "E_BAD_TAG", "lowercase"),
            ("{Switch tier}", "E_BAD_TAG", "lowercase"),
            ("{CASE value}", "E_BAD_TAG", "lowercase"),
            ("{if}", "E_BAD_TAG", "missing a flag name"),
            ("{switch}", "E_BAD_TAG", "missing a flag name"),
            ("{case}", "E_BAD_TAG", "missing a value"),
            ("{if !}", "E_BAD_TAG", "missing a flag name"),
            ("{if ! flag}", "E_BAD_TAG", "immediately adjacent"),
            ("{if  !flag}", "E_BAD_TAG", "exactly one space"),
            ("{if   !flag}", "E_BAD_TAG", "exactly one space"),
            ("{case !free}", "E_BAD_TAG", "Negation is not allowed"),
            ("{if flag", "E_BAD_TAG", "Unterminated tag"),
            ("{name\nx}", "E_BAD_TAG", "Unterminated tag"),
            ("{if {name}}", "E_BAD_TAG", "Unterminated tag"),
            ("{my-var}", "E_INVALID_IDENTIFIER", "dashes are not allowed"),
            ("{1abc}", "E_INVALID_IDENTIFIER", "start with a letter"),
            ("{naïve}", "E_INVALID_IDENTIFIER", "must match"),
            ("{if\tflag}", "E_INVALID_IDENTIFIER", "must match"),
            ("{switch !tier}", "E_INVALID_IDENTIFIER", "must match"),
            ("{flags}", "E_RESERVED_IDENTIFIER", "Reserved keyword"),
            ("{if flags}", "E_RESERVED_IDENTIFIER", "Reserved keyword"),
            ("{switch end}", "E_RESERVED_IDENTIFIER", "Reserved keyword"),
            ("{case if}", "E_RESERVED_IDENTIFIER", "Reserved keyword"),
        ] {
            let error = tokenize(source).unwrap_err();
            assert_eq!(error.kind(), ErrorKind::Parse, "{source:?}");
            assert_eq!(error.code(), Some(code), "{source:?}: {error}");
            assert!(error.to_string().contains(message), "{source:?}: {error}");
            assert_eq!(error.location(), Some((1, 1)), "{source:?}");
        }
        let error = parse("😀 text\n😀 {bad-name}").unwrap_err();
        assert_eq!(error.location(), Some((2, 4)));
    }

    #[test]
    fn syntax_rejects_structural_and_mixed_form_errors() {
        for (source, code) in [
            (" \t\n", "E_EMPTY_PROMPT"),
            ("{end}", "E_EXTRA_END"),
            ("{else}", "E_ELSE_BEFORE_CASE"),
            ("{case a}", "E_BAD_TAG"),
            ("{if f}A", "E_UNCLOSED_IF"),
            ("{if f}A{else}B{else}C{end}", "E_ELSE_BEFORE_CASE"),
            ("{if f}A{case a}B{end}", "E_BAD_TAG"),
            ("{if f}A{else}B", "E_UNCLOSED_IF"),
            ("{switch t}", "E_SWITCH_NO_CASES"),
            ("{switch t}{case a}A", "E_UNCLOSED_SWITCH"),
            ("{switch t}{case a}A{case a}B{end}", "E_DUPLICATE_CASE"),
            ("{switch t}A{case a}{end}", "E_TEXT_BEFORE_FIRST_CASE"),
            ("{switch t}{else}A{end}", "E_ELSE_BEFORE_CASE"),
            ("{switch t}{x}{case a}{end}", "E_TEXT_BEFORE_FIRST_CASE"),
            (
                "{switch t}{if f}X{end}{case a}{end}",
                "E_TEXT_BEFORE_FIRST_CASE",
            ),
            (
                "{switch t}{switch u}{case x}X{end}{case a}{end}",
                "E_TEXT_BEFORE_FIRST_CASE",
            ),
            ("{switch t}{case a}A{else}B", "E_UNCLOSED_SWITCH"),
            (
                "{switch t}{case a}A{else}B{case b}B{end}",
                "E_ELSE_BEFORE_CASE",
            ),
            (
                "{switch t}{case a}A{else}B{else}C{end}",
                "E_ELSE_BEFORE_CASE",
            ),
            ("prefix {if f}\nA\n{end}", "E_MIXED_FORM"),
            ("{if f}\nA\n{end} suffix", "E_MIXED_FORM"),
            ("{if f}\nA {end}", "E_MIXED_FORM"),
            ("{if f}A{else}\nB{end}", "E_MIXED_FORM"),
            ("{switch t}\n{case a}A\n{end}", "E_MIXED_FORM"),
            ("{switch t}{case a}A\n{end}", "E_MIXED_FORM"),
            ("{switch t}\n{case a}\nA\n{else}B\n{end}", "E_MIXED_FORM"),
            ("{if f}\nA\n{last} {end}", "E_MIXED_FORM"),
            ("{if f}\nA\n{end} {last}", "E_MIXED_FORM"),
            ("{{ {if f}\nA\n{end}", "E_MIXED_FORM"),
            // Regression: a variable or nested closer immediately before an
            // inline end must not conceal its physical line (550/551).
            ("Start {if show}a\n{last}{end}", "E_MIXED_FORM"),
            ("Start {if show}a\n{if inner}X{end}{end}", "E_MIXED_FORM"),
        ] {
            let error = parse(source).unwrap_err();
            assert_eq!(error.kind(), ErrorKind::Parse, "{source:?}");
            assert_eq!(error.code(), Some(code), "{source:?}: {error}");
            assert!(error.location().is_some(), "{source:?}");
        }
    }

    #[test]
    fn syntax_preserves_inline_whitespace_including_shared_071_072() {
        for (source, enabled, choice, expected) in [
            ("{first} {if show} {last} {end}", true, "free", "A  B "),
            ("{first} {if show} {last} {end}", false, "free", "A "),
            (
                "{first} {switch tier} {case free} {last} {else}OTHER{end}",
                true,
                "free",
                "A  B ",
            ),
            (
                "{first} {switch tier} {case free} {last} {else}OTHER{end}",
                true,
                "paid",
                "A OTHER",
            ),
            ("x {if f}a{else}b{end} y", true, "free", "x a y"),
            ("x {if f}a{else}b{end} y", false, "free", "x b y"),
            ("{if !f}A{else}B{end}", false, "free", "A"),
            ("{if !f}A{else}B{end}", true, "free", "B"),
            ("{if a}A{end}{if b}B{end}\n", true, "free", "AB\n"),
            (
                "Plan: {switch tier}{case free}free{case paid}paid{else}other{end}.",
                true,
                "paid",
                "Plan: paid.",
            ),
            ("{if flag}{end}", true, "free", ""),
            ("{switch t}{case a}{case b}B{end}", true, "a", ""),
        ] {
            assert_eq!(
                render(&parse(source).unwrap(), enabled, choice),
                expected,
                "{source:?}"
            );
        }
    }

    #[test]
    fn syntax_strips_complete_block_keyword_lines_and_keeps_body_bytes() {
        for (source, enabled, choice, expected) in [
            (
                "Hello\n{if f}\nWorld\n{end}\n!\n",
                true,
                "a",
                "Hello\nWorld\n!\n",
            ),
            ("Hello\n{if f}\nWorld\n{end}\n!", false, "a", "Hello\n!"),
            (
                "A\n \t{if f}\t \n  B\n\n\tC\n \t{else}\t\n D\n \t{end}\t \nE",
                true,
                "a",
                "A\n  B\n\n\tC\nE",
            ),
            (
                "A\n \t{if f}\t \n  B\n\n\tC\n \t{else}\t\n D\n \t{end}\t \nE",
                false,
                "a",
                "A\n D\nE",
            ),
            ("{if f}\n{end}", true, "a", ""),
            ("{if f}\n{else}\n{end}\n", false, "a", ""),
            (
                "{switch t}\n\n  {case a}\n  A\n\n  {case b}\nB\n  {else}\nOther\n{end}\n",
                true,
                "a",
                "  A\n\n",
            ),
            ("{switch t}\n{case a}\n{case b}\nB\n{end}", true, "a", ""),
            (
                "{switch t}\n{case a}\nA\n{else}\nOther\n{end}",
                true,
                "x",
                "Other\n",
            ),
            (
                "{if flag} short {end}\n{if flag}\nlong\n{end}\n",
                true,
                "a",
                " short \nlong\n",
            ),
        ] {
            assert_eq!(
                render(&parse(source).unwrap(), enabled, choice),
                expected,
                "{source:?}"
            );
        }
    }

    #[test]
    fn syntax_nests_if_switch_and_inline_forms_independently() {
        let source = "Begin\n{if outer}\n  {switch tier}\n  {case free}\n  {if inner}\n    {name}: {if detail}yes{else}no{end}\n  {end}\n  {else}\n  Paid\n  {end}\n{end}\nFinish";
        assert_eq!(
            render(&parse(source).unwrap(), true, "free"),
            "Begin\n    VALUE: yes\nFinish"
        );
        assert_eq!(
            render(&parse(source).unwrap(), true, "paid"),
            "Begin\n  Paid\nFinish"
        );
        assert_eq!(
            render(&parse(source).unwrap(), false, "free"),
            "Begin\nFinish"
        );
    }

    #[test]
    fn syntax_accepts_spec_depth_and_rejects_pathological_nesting_cleanly() {
        let source = format!("{}leaf\n{}", "{if f}\n".repeat(20), "{end}\n".repeat(20));
        assert_eq!(render(&parse(&source).unwrap(), true, "a"), "leaf\n");
        for opening in ["{if f}", "{switch t}{case a}"] {
            let source = format!(
                "{}leaf{}",
                opening.repeat(MAX_NESTING),
                "{end}".repeat(MAX_NESTING)
            );
            assert_eq!(render(&parse(&source).unwrap(), true, "a"), "leaf");
            let source = format!("{}leaf{}", opening.repeat(5000), "{end}".repeat(5000));
            let error = parse(&source).unwrap_err();
            assert_eq!(error.code(), Some("E_BAD_TAG"));
            assert!(error.to_string().contains("nesting"));
        }
    }

    #[test]
    fn syntax_handles_a_large_flat_prompt_without_recursive_growth() {
        let source = "{if f}{name}{else}other{end}\n".repeat(5000);
        let nodes = parse(&source).unwrap();
        assert_eq!(render(&nodes, true, "a"), "VALUE\n".repeat(5000));
    }
}
