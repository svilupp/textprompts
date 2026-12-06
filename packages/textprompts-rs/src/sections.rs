//! Standalone Markdown and XML section discovery, anchors, and content extraction.
//!
//! Line numbers are one based. Character counts follow the shared textprompts
//! convention: UTF-8 bytes with CRLF line endings counted as a single newline.

use crate::{MetaValue, metadata};
use indexmap::IndexMap;
use regex::Regex;
use serde::{Serialize, Serializer};
use std::{borrow::Cow, collections::HashSet, ops::Range, sync::LazyLock};

/// The syntax that introduced a section.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SectionKind {
    /// Text outside any recognized section.
    Preamble,
    /// An ATX Markdown heading.
    Markdown,
    /// A matched XML-style opening and closing tag.
    Xml,
}

/// An inline Markdown link found in a section's content.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Link {
    pub target: String,
    pub fragment: String,
    pub label: String,
    pub line: usize,
}

/// A section and its position in the document hierarchy.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Section {
    pub kind: SectionKind,
    pub tag_name: String,
    pub heading: String,
    pub anchor_id: String,
    pub level: usize,
    pub start_line: usize,
    pub end_line: usize,
    pub char_count: usize,
    /// The containing section, or `None` for a root. Serialized roots use `-1`.
    #[serde(serialize_with = "serialize_parent")]
    pub parent_idx: Option<usize>,
    pub children: Vec<usize>,
    pub links: Vec<Link>,
    #[serde(skip)]
    content_range: Range<usize>,
    #[serde(skip)]
    source_range: Range<usize>,
    #[serde(skip)]
    content_window: Window,
}

impl Section {
    /// UTF-8 byte range of the body in the original source, before blank-line trimming.
    pub fn content_range(&self) -> Range<usize> {
        self.content_range.clone()
    }

    /// UTF-8 byte range from the section's first line through its last line.
    pub fn source_range(&self) -> Range<usize> {
        self.source_range.clone()
    }
}

fn serialize_parent<S: Serializer>(
    parent: &Option<usize>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    match parent {
        Some(idx) => serializer.serialize_u64(*idx as u64),
        None => serializer.serialize_i64(-1),
    }
}

/// A leading YAML or TOML frontmatter block.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FrontmatterBlock {
    pub raw: String,
    pub format: String,
    pub start_line: usize,
    pub end_line: usize,
    pub title: String,
}

/// Parsed sections with their shared source text and canonical anchor lookup.
/// Structure is exposed through shared references so indices and source ranges
/// remain bound to the source that produced them.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SectionDocument<'a> {
    sections: Vec<Section>,
    /// The first section registered for each normalized anchor.
    anchors: IndexMap<String, usize>,
    /// All indices sharing an explicit anchor, including the first occurrence.
    duplicate_anchors: IndexMap<String, Vec<usize>>,
    frontmatter: Option<FrontmatterBlock>,
    total_chars: usize,
    #[serde(skip)]
    source: Cow<'a, str>,
}

impl SectionDocument<'_> {
    /// Sections in source order, with immutable hierarchy and source ranges.
    pub fn sections(&self) -> &[Section] {
        &self.sections
    }

    /// The first section registered for each normalized anchor.
    pub fn anchors(&self) -> &IndexMap<String, usize> {
        &self.anchors
    }

    /// All indices sharing an explicit anchor, including the first occurrence.
    pub fn duplicate_anchors(&self) -> &IndexMap<String, Vec<usize>> {
        &self.duplicate_anchors
    }

    /// Leading frontmatter, when a complete delimiter pair was found.
    pub fn frontmatter(&self) -> Option<&FrontmatterBlock> {
        self.frontmatter.as_ref()
    }

    /// UTF-8 byte count of the document body with CRLF counted as one newline.
    pub fn total_chars(&self) -> usize {
        self.total_chars
    }

    /// Original source, or the rewritten source returned by [`inject_anchors`].
    pub fn source(&self) -> &str {
        &self.source
    }

    /// Extract the first registered section for an exact or normalized anchor.
    /// Only boundary blank lines are removed; indentation and trailing spaces remain.
    pub fn get_section_text(&self, id: &str) -> Option<String> {
        let idx = self
            .anchors
            .get(id)
            .or_else(|| self.anchors.get(&normalize_anchor_id(id)))?;
        self.slice_section_content(*idx)
    }

    /// Extract a section body by index, normalizing CRLF and trimming boundary blank lines.
    pub fn slice_section_content(&self, idx: usize) -> Option<String> {
        let section = self.sections.get(idx)?;
        let lines = Lines::new(self.source());
        let segments = window_segments(&lines, section.content_window, None);
        let start = segments
            .iter()
            .position(|(_, line)| !line.trim().is_empty());
        let Some(start) = start else {
            return Some(String::new());
        };
        let end = segments
            .iter()
            .rposition(|(_, line)| !line.trim().is_empty())
            .unwrap();
        Some(
            segments[start..=end]
                .iter()
                .map(|(_, line)| *line)
                .collect::<Vec<_>>()
                .join("\n"),
        )
    }

    /// Borrow a section's untrimmed body directly from the original source.
    /// Unlike extraction, this retains original CRLF line endings.
    pub fn slice_section_raw(&self, idx: usize) -> Option<&str> {
        self.source()
            .get(self.sections.get(idx)?.content_range.clone())
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Window {
    start_line: usize,
    start_col: usize,
    end_line: usize,
    end_col: usize,
}

struct Lines<'a> {
    raw: Vec<&'a str>,
    offsets: Vec<usize>,
    source_len: usize,
}

impl<'a> Lines<'a> {
    fn new(source: &'a str) -> Self {
        let raw: Vec<_> = source.split('\n').collect();
        let mut offset = 0;
        let offsets = raw
            .iter()
            .map(|line| {
                let current = offset;
                offset += line.len() + 1;
                current
            })
            .collect();
        Self {
            raw,
            offsets,
            source_len: source.len(),
        }
    }
    fn len(&self) -> usize {
        self.raw.len()
    }
    fn line(&self, num: usize) -> &'a str {
        self.raw
            .get(num.wrapping_sub(1))
            .map(|line| line.strip_suffix('\r').unwrap_or(line))
            .unwrap_or("")
    }
    fn end_col(&self, num: usize) -> usize {
        self.line(num).len()
    }
    fn position(&self, line: usize, col: usize) -> usize {
        self.offsets
            .get(line.wrapping_sub(1))
            .map(|offset| offset + col.min(self.end_col(line)))
            .unwrap_or(self.source_len)
    }
    fn range(&self, window: Window) -> Range<usize> {
        let start = self.position(window.start_line, window.start_col);
        let end = self.position(window.end_line, window.end_col).max(start);
        start..end
    }
}

#[derive(Clone)]
struct PendingAnchor {
    id: String,
    start_line: usize,
}

#[derive(Clone)]
struct SectionState {
    idx: usize,
    kind: SectionKind,
    tag_name: String,
    markdown_level: usize,
    content_start_line: usize,
    content_start_col: usize,
    source_start_line: usize,
}

#[derive(Clone)]
struct XmlStart {
    tag_name: String,
    attrs: IndexMap<String, String>,
    start_line: usize,
    open_end_col: usize,
    self_closing: bool,
}

#[derive(Clone)]
struct XmlBlock {
    token: XmlStart,
    end_line: usize,
    close_start_col: usize,
}

#[derive(Default)]
struct Fence {
    marker: Option<char>,
    count: usize,
}

impl Fence {
    /// Returns true for a fence transition. A closing fence may only have spaces/tabs after its marker.
    fn update(&mut self, line: &str) -> bool {
        let trimmed = line.trim_start_matches([' ', '\t']);
        let Some(marker @ ('`' | '~')) = trimmed.chars().next() else {
            return false;
        };
        let count = trimmed.chars().take_while(|c| *c == marker).count();
        if count < 3 {
            return false;
        }
        if self.marker.is_none() {
            self.marker = Some(marker);
            self.count = count;
            return true;
        }
        if self.marker == Some(marker)
            && count >= self.count
            && trimmed[count..].trim_matches([' ', '\t']).is_empty()
        {
            self.marker = None;
            self.count = 0;
            return true;
        }
        false
    }
    fn active(&self) -> bool {
        self.marker.is_some()
    }
}

static HEADING: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\s{0,3}(#{1,6})[ \t]+(.+?)\s*$").unwrap());
static ATTR_ID: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\s+\{#([a-zA-Z0-9._-]+)\}\s*$").unwrap());
static XML_COMMENT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\s*<!--\s*@id:([a-zA-Z0-9._-]+)\s*-->\s*$").unwrap());
static OPEN_TAG: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"^\s*<([A-Za-z][A-Za-z0-9:._-]*)((?:[^"'>]|"[^"]*"|'[^']*')*)>"#).unwrap()
});
static CLOSE_TAG: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"</\s*([A-Za-z][A-Za-z0-9:._-]*)\s*>").unwrap());
static TAG_ATTR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"([A-Za-z_:][A-Za-z0-9:._-]*)\s*=\s*("([^"]*)"|'([^']*)')"#).unwrap()
});
static MARKDOWN_LINK: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\[([^\]]*)\]\(([^)]+)\)").unwrap());
static INLINE_LINK: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\[([^\]]*)\]\([^)]+\)").unwrap());
static HTML_TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"</?[^>]+>").unwrap());
static FORMATTING: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[*_~`]").unwrap());
static IDENTIFIER_PARTS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[-_:]|\s+").unwrap());

/// Lowercase ASCII letters/digits, collapse other characters to underscores,
/// and return `section` when no characters survive.
pub fn normalize_anchor_id(value: &str) -> String {
    let mut out = String::new();
    for ch in value.chars().flat_map(char::to_lowercase) {
        if ch.is_ascii_alphanumeric() {
            out.push(ch);
        } else if !out.is_empty() && !out.ends_with('_') {
            out.push('_');
        }
    }
    out.truncate(out.trim_end_matches('_').len());
    if out.is_empty() {
        "section".to_owned()
    } else {
        out
    }
}

/// Derive an anchor from a heading, removing inline link URLs, HTML, and Markdown formatting.
pub fn generate_slug(heading: &str) -> String {
    let slug = INLINE_LINK.replace_all(heading, "$1");
    let slug = HTML_TAG.replace_all(&slug, "");
    normalize_anchor_id(&FORMATTING.replace_all(&slug, ""))
}

/// Discover Markdown headings, matched XML blocks, frontmatter, links, and anchor duplicates.
/// The document borrows its source; no template metadata or rendering is involved.
pub fn parse_sections(source: &str) -> SectionDocument<'_> {
    let lines = Lines::new(source);
    let frontmatter = detect_frontmatter(&lines);
    let body_start = frontmatter.as_ref().map_or(1, |fm| fm.end_line + 1);
    let full_window = Window {
        start_line: body_start,
        start_col: 0,
        end_line: lines.len(),
        end_col: lines.end_col(lines.len()),
    };
    let mut result = SectionDocument {
        sections: Vec::new(),
        anchors: IndexMap::new(),
        duplicate_anchors: IndexMap::new(),
        frontmatter,
        total_chars: window_stats(&lines, full_window, None).0,
        source: Cow::Borrowed(source),
    };
    let (blocks, unclosed) = collect_xml_blocks(&lines, body_start);
    let mut starts: IndexMap<usize, Vec<&XmlBlock>> = IndexMap::new();
    let mut ends: IndexMap<usize, Vec<&XmlBlock>> = IndexMap::new();
    for block in &blocks {
        starts
            .entry(block.token.start_line)
            .or_default()
            .push(block);
        ends.entry(block.end_line).or_default().push(block);
    }
    for blocks in ends.values_mut() {
        blocks.sort_by_key(|block| {
            (
                std::cmp::Reverse(block.token.start_line),
                block.close_start_col,
            )
        });
    }
    let mut anchor_lines = HashSet::new();
    let mut used = HashSet::new();
    let mut stack: Vec<SectionState> = Vec::new();
    let mut pending: Option<PendingAnchor> = None;
    let mut gap_start = body_start;
    let mut fence = Fence::default();

    for line_num in body_start..=lines.len() {
        let line = lines.line(line_num);
        if fence.update(line) || fence.active() {
            pending = None;
            continue;
        }
        if let Some(anchor) = standalone_anchor(line)
            .or_else(|| comment_anchor(line))
            .or_else(|| {
                unclosed
                    .get(&line_num)
                    .and_then(|token| explicit_anchor(&token.attrs))
            })
        {
            anchor_lines.insert(line_num);
            let start_line = pending.as_ref().map_or(line_num, |p| p.start_line);
            pending = Some(PendingAnchor {
                id: anchor,
                start_line,
            });
            continue;
        }
        if line.trim().is_empty() {
            pending = None;
        }

        if let Some(start_blocks) = starts.get(&line_num) {
            let was_top_level = stack.is_empty();
            let event_start = pending.as_ref().map_or(line_num, |p| p.start_line);
            if was_top_level {
                gap_start = append_preamble(
                    &mut result,
                    &lines,
                    gap_start,
                    event_start - 1,
                    &anchor_lines,
                );
            }
            for (block_idx, block) in start_blocks.iter().enumerate() {
                let token = &block.token;
                let start_line = if block_idx == 0 {
                    pending.as_ref().map_or(line_num, |p| p.start_line)
                } else {
                    line_num
                };
                let heading = derive_xml_heading(&token.tag_name, &token.attrs);
                let parent_idx = stack.last().map(|s| s.idx);
                let level = parent_idx.map_or(1, |idx| result.sections[idx].level + 1);
                let explicit_id = explicit_anchor(&token.attrs)
                    .unwrap_or_else(|| normalize_anchor_id(&token.tag_name));
                let (anchor_id, explicit) =
                    resolve_anchor(&heading, pending.as_ref(), Some(&explicit_id), &used);
                let idx = append_section(
                    &mut result,
                    Section {
                        kind: SectionKind::Xml,
                        tag_name: token.tag_name.clone(),
                        heading,
                        anchor_id: anchor_id.clone(),
                        level,
                        start_line,
                        end_line: block.end_line,
                        char_count: 0,
                        parent_idx,
                        children: Vec::new(),
                        links: Vec::new(),
                        content_range: 0..0,
                        source_range: 0..0,
                        content_window: Window::default(),
                    },
                );
                register_anchor(&mut result, &mut used, anchor_id, idx, explicit);
                stack.push(SectionState {
                    idx,
                    kind: SectionKind::Xml,
                    tag_name: token.tag_name.clone(),
                    markdown_level: level,
                    content_start_line: line_num,
                    content_start_col: token.open_end_col,
                    source_start_line: line_num,
                });
            }
            pending = None;
            if was_top_level {
                gap_start = lines.len() + 1;
            }
        }

        if let Some((level, heading, attr_id)) = parse_heading(line) {
            let was_top_level = stack.is_empty();
            let event_start = pending.as_ref().map_or(line_num, |p| p.start_line);
            if was_top_level {
                gap_start = append_preamble(
                    &mut result,
                    &lines,
                    gap_start,
                    event_start - 1,
                    &anchor_lines,
                );
            }
            while stack
                .last()
                .is_some_and(|top| top.kind == SectionKind::Markdown && top.markdown_level >= level)
            {
                finalize_section(
                    &mut result,
                    &lines,
                    &stack.pop().unwrap(),
                    event_start - 1,
                    lines.end_col(event_start - 1),
                );
            }
            let start_line = pending.as_ref().map_or(line_num, |p| p.start_line);
            let parent_idx = stack.last().map(|s| s.idx);
            let (anchor_id, explicit) =
                resolve_anchor(&heading, pending.as_ref(), attr_id.as_deref(), &used);
            let idx = append_section(
                &mut result,
                Section {
                    kind: SectionKind::Markdown,
                    tag_name: String::new(),
                    heading,
                    anchor_id: anchor_id.clone(),
                    level,
                    start_line,
                    end_line: line_num,
                    char_count: 0,
                    parent_idx,
                    children: Vec::new(),
                    links: Vec::new(),
                    content_range: 0..0,
                    source_range: 0..0,
                    content_window: Window::default(),
                },
            );
            register_anchor(&mut result, &mut used, anchor_id, idx, explicit);
            stack.push(SectionState {
                idx,
                kind: SectionKind::Markdown,
                tag_name: String::new(),
                markdown_level: level,
                content_start_line: line_num + 1,
                content_start_col: 0,
                source_start_line: line_num,
            });
            pending = None;
            if was_top_level {
                gap_start = lines.len() + 1;
            }
        }

        if let Some(end_blocks) = ends.get(&line_num) {
            for block in end_blocks {
                while let Some(top) = stack.pop() {
                    finalize_section(
                        &mut result,
                        &lines,
                        &top,
                        block.end_line,
                        block.close_start_col,
                    );
                    if top.kind == SectionKind::Xml
                        && top.source_start_line == block.token.start_line
                        && top.tag_name == block.token.tag_name
                    {
                        break;
                    }
                }
            }
            if stack.is_empty() {
                gap_start = line_num + 1;
            }
        }
    }
    while let Some(top) = stack.pop() {
        finalize_section(
            &mut result,
            &lines,
            &top,
            lines.len(),
            lines.end_col(lines.len()),
        );
    }
    if result.sections.is_empty() {
        append_preamble(&mut result, &lines, body_start, lines.len(), &anchor_lines);
    } else if gap_start <= lines.len() {
        append_preamble(&mut result, &lines, gap_start, lines.len(), &anchor_lines);
    }
    result
}

/// Add explicit anchors before Markdown headings, then reparse the owned rewritten source.
/// Existing standalone, comment, and attribute anchors are left in place.
pub fn inject_anchors(text: &str) -> SectionDocument<'static> {
    let parsed = parse_sections(text);
    let mut lines: Vec<String> = text.split('\n').map(str::to_owned).collect();
    for section in parsed
        .sections
        .iter()
        .rev()
        .filter(|s| s.kind == SectionKind::Markdown)
    {
        let Some(heading_idx) = (section.start_line.saturating_sub(1)
            ..section.end_line.min(lines.len()))
            .find(|idx| parse_heading(&lines[*idx]).is_some())
        else {
            continue;
        };
        if heading_idx > 0
            && (standalone_anchor(lines[heading_idx - 1].trim()).is_some()
                || comment_anchor(lines[heading_idx - 1].trim()).is_some())
        {
            continue;
        }
        if parse_heading(&lines[heading_idx]).is_some_and(|(_, _, id)| id.is_some()) {
            continue;
        }
        lines.insert(heading_idx, format!("<a id=\"{}\"></a>", section.anchor_id));
    }
    let output = lines.join("\n");
    let parsed = parse_sections(&output);
    SectionDocument {
        sections: parsed.sections,
        anchors: parsed.anchors,
        duplicate_anchors: parsed.duplicate_anchors,
        frontmatter: parsed.frontmatter,
        total_chars: parsed.total_chars,
        source: Cow::Owned(output),
    }
}

/// Render a text table of contents using actual parent depth for indentation.
pub fn render_toc(document: &SectionDocument<'_>, path: &str) -> String {
    use std::fmt::Write;
    if document.sections.is_empty() {
        return String::new();
    }
    let count = document
        .sections
        .iter()
        .filter(|s| s.kind != SectionKind::Preamble)
        .count();
    let mut output = format!(
        "{path} ({} chars, {count} sections)\n",
        document.total_chars
    );
    for section in document
        .sections
        .iter()
        .filter(|s| s.kind != SectionKind::Preamble)
    {
        let mut depth = 0;
        let mut parent = section.parent_idx;
        while let Some(idx) = parent {
            depth += 1;
            parent = document.sections[idx].parent_idx;
        }
        let prefix = if section.kind == SectionKind::Xml {
            format!("<{}>", section.tag_name)
        } else if section.level == 0 {
            "-".to_owned()
        } else {
            "#".repeat(section.level)
        };
        writeln!(
            output,
            "{}{prefix} {} [#{}] (L{}-L{}, {} chars)",
            "  ".repeat(depth),
            section.heading,
            section.anchor_id,
            section.start_line,
            section.end_line,
            section.char_count
        )
        .unwrap();
    }
    output
}

fn detect_frontmatter(lines: &Lines<'_>) -> Option<FrontmatterBlock> {
    let delimiter = match lines.line(1).trim() {
        "---" => "---",
        "+++" => "+++",
        _ => return None,
    };
    for idx in 1..lines.len() {
        if lines.line(idx + 1).trim() == delimiter {
            // Preserve frontmatter raw text exactly, including any CR characters.
            let raw = lines.raw[1..idx].join("\n");
            let normalized = lines.raw[1..idx]
                .iter()
                .map(|line| line.strip_suffix('\r').unwrap_or(line))
                .collect::<Vec<_>>()
                .join("\n");
            let (format, parsed) = match metadata::parse_toml(&normalized) {
                Ok(table) => ("toml", Ok(table)),
                Err(error) if delimiter == "+++" => ("toml", Err(error)),
                Err(_) => ("yaml", metadata::parse_yaml(&normalized)),
            };
            let title = match parsed {
                Ok(MetaValue::Table(fields)) => ["title", "name"]
                    .iter()
                    .find_map(|key| match fields.get(*key) {
                        Some(MetaValue::String(value)) if !value.is_empty() => Some(value.clone()),
                        _ => None,
                    })
                    .unwrap_or_default(),
                Ok(_) => String::new(),
                Err(_) => malformed_frontmatter_title(&normalized, format),
            };
            return Some(FrontmatterBlock {
                raw,
                format: format.to_owned(),
                start_line: 1,
                end_line: idx + 1,
                title,
            });
        }
    }
    None
}

fn malformed_frontmatter_title(raw: &str, format: &str) -> String {
    for line in raw.lines().map(str::trim) {
        for key in ["title", "name"] {
            let Some(value) = line.strip_prefix(key) else {
                continue;
            };
            let separator = if format == "yaml" { ':' } else { '=' };
            if let Some(value) = value.trim_start().strip_prefix(separator) {
                return value.trim().trim_matches(['"', '\'']).to_owned();
            }
        }
    }
    String::new()
}

fn parse_heading(line: &str) -> Option<(usize, String, Option<String>)> {
    let captures = HEADING.captures(line.strip_suffix('\r').unwrap_or(line))?;
    let level = captures[1].len();
    let mut heading = captures[2].trim().to_owned();
    if let Some(idx) = heading.rfind(" #") {
        let suffix = heading[idx..].trim();
        if !suffix.is_empty() && suffix.chars().all(|ch| ch == '#') {
            heading.truncate(idx);
            heading = heading.trim().to_owned();
        }
    }
    let attr_id = ATTR_ID
        .captures(&heading)
        .map(|m| normalize_anchor_id(&m[1]));
    if attr_id.is_some() {
        heading = ATTR_ID.replace(&heading, "").trim().to_owned();
    }
    if heading.is_empty() {
        heading = "section".to_owned();
    }
    Some((level, heading, attr_id))
}

fn xml_start(line: &str, start_line: usize) -> Option<XmlStart> {
    let trimmed = line.trim();
    if trimmed.is_empty()
        || trimmed.starts_with("</")
        || trimmed.starts_with("<!")
        || trimmed.starts_with("<?")
    {
        return None;
    }
    let captures = OPEN_TAG.captures(line)?;
    let attrs = TAG_ATTR
        .captures_iter(&captures[2])
        .map(|m| {
            (
                m[1].to_ascii_lowercase(),
                m.get(3).or_else(|| m.get(4)).unwrap().as_str().to_owned(),
            )
        })
        .collect();
    Some(XmlStart {
        tag_name: captures[1].to_owned(),
        attrs,
        start_line,
        open_end_col: captures.get(0).unwrap().end(),
        self_closing: captures[2].trim().ends_with('/'),
    })
}

fn closing_tag(line: &str, tag: &str, from: usize) -> Option<Range<usize>> {
    let suffix = line.get(from..)?;
    let matched = CLOSE_TAG
        .captures_iter(suffix)
        .find(|captures| captures.get(1).is_some_and(|name| name.as_str() == tag))?;
    let found = matched.get(0)?;
    Some(from + found.start()..from + found.end())
}

fn explicit_anchor(attrs: &IndexMap<String, String>) -> Option<String> {
    ["id", "name"]
        .into_iter()
        .filter_map(|key| attrs.get(key))
        .map(|value| value.trim())
        .find(|value| !value.is_empty())
        .map(normalize_anchor_id)
}

fn standalone_anchor(line: &str) -> Option<String> {
    let token = xml_start(line, 1)?;
    if !token.tag_name.eq_ignore_ascii_case("a") {
        return None;
    }
    let id = explicit_anchor(&token.attrs)?;
    if token.self_closing {
        return line[token.open_end_col..].trim().is_empty().then_some(id);
    }
    let close = closing_tag(line, &token.tag_name, token.open_end_col)?;
    (line[token.open_end_col..close.start].trim().is_empty() && line[close.end..].trim().is_empty())
        .then_some(id)
}

fn comment_anchor(line: &str) -> Option<String> {
    XML_COMMENT
        .captures(line)
        .map(|m| normalize_anchor_id(&m[1]))
}

fn collect_xml_blocks(
    lines: &Lines<'_>,
    body_start: usize,
) -> (Vec<XmlBlock>, IndexMap<usize, XmlStart>) {
    let mut blocks = Vec::new();
    let mut stack: Vec<XmlStart> = Vec::new();
    let mut fence = Fence::default();
    for line_num in body_start..=lines.len() {
        let line = lines.line(line_num);
        if fence.update(line) || fence.active() {
            continue;
        }
        if standalone_anchor(line).is_some() || comment_anchor(line).is_some() {
            continue;
        }
        let mut search_from = 0;
        while let Some(mut token) = xml_start(&line[search_from..], line_num) {
            search_from += token.open_end_col;
            token.open_end_col = search_from;
            if !token.tag_name.eq_ignore_ascii_case("a") && !token.self_closing {
                stack.push(token);
            }
        }
        while let Some(top) = stack.last() {
            let Some(close) = closing_tag(line, &top.tag_name, search_from) else {
                break;
            };
            let top = stack.pop().unwrap();
            blocks.push(XmlBlock {
                token: top,
                end_line: line_num,
                close_start_col: close.start,
            });
            search_from = close.start + 1;
        }
    }
    blocks.sort_by_key(|block| {
        (
            block.token.start_line,
            std::cmp::Reverse(block.end_line),
            block.token.open_end_col,
        )
    });
    let matched_lines: HashSet<_> = blocks.iter().map(|block| block.token.start_line).collect();
    let mut unclosed = IndexMap::new();
    for token in stack {
        if !matched_lines.contains(&token.start_line) {
            unclosed.entry(token.start_line).or_insert(token);
        }
    }
    (blocks, unclosed)
}

fn derive_xml_heading(tag: &str, attrs: &IndexMap<String, String>) -> String {
    for key in ["heading", "title", "label", "name"] {
        if let Some(value) = attrs.get(key).map(|s| s.trim()).filter(|s| !s.is_empty()) {
            return value.to_owned();
        }
    }
    let value = attrs
        .get("id")
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .unwrap_or(tag)
        .trim();
    let parts: Vec<_> = IDENTIFIER_PARTS
        .split(value)
        .filter(|p| !p.is_empty())
        .map(|part| {
            let lowered = part.to_lowercase();
            let mut chars = lowered.chars();
            chars
                .next()
                .map(|ch| ch.to_uppercase().collect::<String>() + chars.as_str())
                .unwrap_or_default()
        })
        .collect();
    if parts.is_empty() {
        "Section".to_owned()
    } else {
        parts.join(" ")
    }
}

fn resolve_anchor(
    heading: &str,
    pending: Option<&PendingAnchor>,
    explicit: Option<&str>,
    used: &HashSet<String>,
) -> (String, bool) {
    if let Some(pending) = pending {
        return (pending.id.clone(), true);
    }
    if let Some(explicit) = explicit {
        return (explicit.to_owned(), true);
    }
    let base = generate_slug(heading);
    let mut candidate = base.clone();
    let mut suffix = 2;
    while used.contains(&candidate) {
        candidate = format!("{base}_{suffix}");
        suffix += 1;
    }
    (candidate, false)
}

fn register_anchor(
    result: &mut SectionDocument<'_>,
    used: &mut HashSet<String>,
    id: String,
    idx: usize,
    explicit: bool,
) {
    if !explicit || !used.contains(&id) {
        used.insert(id.clone());
        result.anchors.insert(id, idx);
    } else {
        result
            .duplicate_anchors
            .entry(id.clone())
            .or_insert_with(|| vec![result.anchors[&id]])
            .push(idx);
    }
}

fn append_section(result: &mut SectionDocument<'_>, section: Section) -> usize {
    let idx = result.sections.len();
    if let Some(parent) = section.parent_idx {
        result.sections[parent].children.push(idx);
    }
    result.sections.push(section);
    idx
}

fn append_preamble(
    result: &mut SectionDocument<'_>,
    lines: &Lines<'_>,
    start: usize,
    end: usize,
    skip: &HashSet<usize>,
) -> usize {
    let start = start.max(1);
    if end < start {
        return start;
    }
    if !(start..=end).any(|num| !skip.contains(&num) && !lines.line(num).trim().is_empty()) {
        return end + 1;
    }
    let window = Window {
        start_line: start,
        start_col: 0,
        end_line: end,
        end_col: lines.end_col(end),
    };
    let (char_count, links) = window_stats(lines, window, Some(skip));
    append_section(
        result,
        Section {
            kind: SectionKind::Preamble,
            tag_name: String::new(),
            heading: String::new(),
            anchor_id: String::new(),
            level: 0,
            start_line: start,
            end_line: end,
            char_count,
            parent_idx: None,
            children: Vec::new(),
            links,
            content_range: lines.range(window),
            source_range: lines.range(window),
            content_window: window,
        },
    );
    end + 1
}

fn finalize_section(
    result: &mut SectionDocument<'_>,
    lines: &Lines<'_>,
    state: &SectionState,
    end_line: usize,
    end_col: usize,
) {
    let section = &mut result.sections[state.idx];
    section.end_line = end_line;
    let window = Window {
        start_line: state.content_start_line,
        start_col: state.content_start_col,
        end_line,
        end_col,
    };
    (section.char_count, section.links) = window_stats(lines, window, None);
    section.content_window = window;
    section.content_range = lines.range(window);
    section.source_range = lines.range(Window {
        start_line: section.start_line,
        start_col: 0,
        end_line,
        end_col: lines.end_col(end_line),
    });
}

fn window_segments<'a>(
    lines: &Lines<'a>,
    window: Window,
    skip: Option<&HashSet<usize>>,
) -> Vec<(usize, &'a str)> {
    if window.start_line == 0
        || window.start_line > lines.len()
        || window.end_line < window.start_line
    {
        return Vec::new();
    }
    (window.start_line..=window.end_line)
        .filter(|num| !skip.is_some_and(|skip| skip.contains(num)))
        .map(|num| {
            let line = lines.line(num);
            let from = if num == window.start_line {
                window.start_col.min(line.len())
            } else {
                0
            };
            let to = if num == window.end_line {
                window.end_col.min(line.len()).max(from)
            } else {
                line.len()
            };
            // All columns originate from regex matches or line boundaries, so they are UTF-8 boundaries.
            (num, &line[from..to])
        })
        .collect()
}

fn window_stats(
    lines: &Lines<'_>,
    window: Window,
    skip: Option<&HashSet<usize>>,
) -> (usize, Vec<Link>) {
    let segments = window_segments(lines, window, skip);
    let count = segments.iter().map(|(_, line)| line.len()).sum::<usize>()
        + segments.len().saturating_sub(1);
    let mut links = Vec::new();
    for (line_num, line) in segments {
        for captures in MARKDOWN_LINK.captures_iter(line) {
            let target = captures[2].to_owned();
            let fragment = target
                .split_once('#')
                .map_or("", |(_, fragment)| fragment)
                .to_owned();
            links.push(Link {
                target,
                fragment,
                label: captures[1].to_owned(),
                line: line_num,
            });
        }
    }
    (count, links)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sections_accessors_keep_structure_bound_to_source() {
        let doc = parse_sections("# Root\n## Child\nBody.");
        let mut detached_section = doc.sections()[0].clone();
        detached_section.parent_idx = Some(0);
        detached_section.children.clear();
        let mut detached_anchors = doc.anchors().clone();
        detached_anchors.insert("root".to_owned(), usize::MAX);

        assert_eq!(doc.sections()[0].parent_idx, None);
        assert_eq!(doc.sections()[0].children, [1]);
        assert_eq!(doc.anchors()["root"], 0);
        assert!(doc.duplicate_anchors().is_empty());
        assert!(doc.frontmatter().is_none());
        assert_eq!(doc.total_chars(), doc.source().len());
        assert_eq!(doc.get_section_text("child").as_deref(), Some("Body."));
        assert!(render_toc(&doc, "prompt.md").contains("\n  ## Child"));
    }

    #[test]
    fn sections_closing_tags_preserve_literal_names_and_byte_offsets() {
        let line = "pré </other> 中 </ \tsection:part \t> tail </section:part>";
        let expected_start = line.find("</ \tsection:part").unwrap();
        let expected_end = expected_start + "</ \tsection:part \t>".len();
        assert_eq!(
            closing_tag(line, "section:part", 0),
            Some(expected_start..expected_end)
        );
        let last = line.rfind("</section:part>").unwrap();
        assert_eq!(
            closing_tag(line, "section:part", expected_end),
            Some(last..line.len())
        );
        assert_eq!(closing_tag(line, "section", 0), None);
        assert_eq!(closing_tag(line, "Section:part", 0), None);
        assert_eq!(closing_tag(line, "section:part", 3), None);
        assert_eq!(closing_tag(line, "section:part", usize::MAX), None);

        // User-supplied names never become regex source or hit regex compilation limits.
        let long_tag = "x".repeat(250_000);
        let line = format!("é</{long_tag}>");
        assert_eq!(closing_tag(&line, &long_tag, 0), Some(2..line.len()));

        let doc = parse_sections("<section:part>\n  é </other> 😀  \n</ \tsection:part \t>");
        assert_eq!(
            doc.get_section_text("section-part").as_deref(),
            Some("  é </other> 😀  ")
        );
    }

    #[test]
    fn sections_slug_and_normalization() {
        for (heading, expected) in [
            ("**Bold** and *italic*", "bold_and_italic"),
            ("[Link Text](https://example.com)", "link_text"),
            ("<em>Inline HTML</em>", "inline_html"),
            ("`code` blocks", "code_blocks"),
            ("---dashes---", "dashes"),
            ("", "section"),
            ("café 中文", "caf"),
        ] {
            assert_eq!(generate_slug(heading), expected);
        }
        assert_eq!(normalize_anchor_id("  My--Anchor.ID  "), "my_anchor_id");
        assert_eq!(normalize_anchor_id("İ"), "i");
    }

    #[test]
    fn sections_duplicate_lookup_and_generated_collision() {
        let text = "<a id=\"dup-id\"></a>\n# First\n  one  \n<a name='DUP ID'></a>\n# Second\ntwo\n# Dup Id\nthree";
        let doc = parse_sections(text);
        assert_eq!(doc.anchors()["dup_id"], 0);
        assert_eq!(doc.duplicate_anchors()["dup_id"], [0, 1]);
        assert_eq!(doc.sections()[2].anchor_id, "dup_id_2");
        assert_eq!(doc.get_section_text("DUP-ID"), doc.slice_section_content(0));
        assert_eq!(doc.get_section_text("dup id 2").as_deref(), Some("three"));
        assert_eq!(doc.get_section_text("missing"), None);
        assert_eq!(doc.slice_section_raw(usize::MAX), None);
    }

    #[test]
    fn sections_unicode_crlf_ranges_counts_links_and_blank_trimming() {
        let text = "<section id=\"Ü My ID\">\r\n \t\r\n  café 😀  \r\n\r\n[文](#frag)  \r\n \t\r\n</section>\r\n";
        let doc = parse_sections(text);
        let content = doc.get_section_text("ü MY-ID").unwrap();
        assert_eq!(content, "  café 😀  \n\n[文](#frag)  ");
        assert_eq!(doc.source(), text);
        let section = &doc.sections()[0];
        assert_eq!(
            &text[section.content_range()],
            doc.slice_section_raw(0).unwrap()
        );
        assert_eq!(
            section.char_count,
            doc.slice_section_raw(0)
                .unwrap()
                .replace("\r\n", "\n")
                .len()
        );
        assert_eq!(
            section.links[0],
            Link {
                target: "#frag".to_owned(),
                fragment: "frag".to_owned(),
                label: "文".to_owned(),
                line: 5
            }
        );
        assert_eq!(doc.total_chars(), text.replace("\r\n", "\n").len());
        assert_eq!(doc.slice_section_content(99), None);
    }

    #[test]
    fn sections_inline_xml_and_empty_markdown_extraction() {
        let doc = parse_sections("<system title='Écho'>  你好 😀  </system>\n# Empty\n## Child");
        assert_eq!(
            doc.get_section_text("system").as_deref(),
            Some("  你好 😀  ")
        );
        assert_eq!(doc.get_section_text("child").as_deref(), Some(""));
        assert_eq!(doc.get_section_text("empty").as_deref(), Some("## Child"));
        assert_eq!(doc.sections()[2].parent_idx, Some(1));
        assert_eq!(doc.sections()[1].children, [2]);
    }

    #[test]
    fn sections_sibling_boundaries_exclude_next_pending_anchor() {
        for anchor in ["<a id='two'></a>", "<!-- @id:two -->", "<section id='two'>"] {
            let source = format!("# One\r\nfirst\r\n{anchor}\r\n# Two\r\nsecond");
            let doc = parse_sections(&source);
            assert_eq!(doc.sections()[0].end_line, 2);
            assert_eq!(doc.sections()[0].char_count, "first".len());
            assert_eq!(doc.sections()[1].start_line, 3);
            assert_eq!(doc.get_section_text("one").as_deref(), Some("first"));
            assert_eq!(doc.slice_section_raw(0), Some("first"));
        }
        let injected = inject_anchors("# One\nfirst\n# Two\nsecond");
        assert_eq!(injected.get_section_text("one").as_deref(), Some("first"));
        assert_eq!(injected.sections()[0].end_line, 3);
        assert_eq!(injected.sections()[1].start_line, 4);

        let child = parse_sections("# One\nfirst\n<a id='two'></a>\n## Two\nsecond");
        assert_eq!(child.sections()[0].end_line, 5);
        assert_eq!(child.sections()[1].parent_idx, Some(0));
        assert!(
            child
                .get_section_text("one")
                .unwrap()
                .contains("<a id='two'></a>")
        );
    }

    #[test]
    fn sections_injection_owns_reparsed_text_and_is_idempotent() {
        let source = "<instructions>\nBody.\n</instructions>\n\n## First Section\n\nContent.\n\n## Existing {#custom-id}\n\nMore.\n<!-- @id:comment-id -->\n# Comment\n```\n# Hidden\n```";
        let injected = inject_anchors(source);
        assert!(
            injected
                .source()
                .contains("<a id=\"first_section\"></a>\n## First Section")
        );
        assert!(!injected.source().contains("id=\"instructions\""));
        assert!(!injected.source().contains("id=\"comment_id\""));
        assert!(!injected.source().contains("id=\"hidden\""));
        let reparsed = parse_sections(injected.source());
        assert_eq!(
            serde_json::to_value(&injected).unwrap(),
            serde_json::to_value(&reparsed).unwrap()
        );
        assert_eq!(injected.sections()[1].start_line, 5);
        assert_eq!(
            injected.get_section_text("first-section").as_deref(),
            Some("Content.")
        );
        assert_eq!(
            inject_anchors(injected.source()).source(),
            injected.source()
        );
    }

    #[test]
    fn sections_toc_uses_actual_mixed_hierarchy() {
        let doc = parse_sections("<instructions>\n# Root\n## Child\n</instructions>");
        let toc = render_toc(&doc, "prompt.xml");
        assert!(toc.starts_with("prompt.xml ("));
        assert!(toc.contains("<instructions> Instructions [#instructions]"));
        assert!(toc.contains("\n  # Root [#root]"));
        assert!(toc.contains("\n    ## Child [#child]"));
        assert!(toc.ends_with('\n'));
        assert_eq!(render_toc(&parse_sections(""), "empty"), "");
    }

    #[test]
    fn sections_fence_suffixes_and_lengths() {
        for marker in ["```", "~~~"] {
            for suffix in ["python", "x"] {
                let source = format!(
                    "# Start\n{marker}\n{marker}{suffix}\n# Hidden\n{marker} \t\n# Actual\nBody"
                );
                let doc = parse_sections(&source);
                assert_eq!(
                    doc.sections()
                        .iter()
                        .map(|s| s.heading.as_str())
                        .collect::<Vec<_>>(),
                    ["Start", "Actual"]
                );
            }
        }
        let doc = parse_sections("# Start\n````\n```\n# Hidden\n`````\n# Actual");
        assert_eq!(doc.sections().len(), 2);
    }

    #[test]
    fn sections_frontmatter_detects_payload_under_dash_delimiters() {
        for (raw, expected_format, expected_title) in [
            ("title = \"Example\"", "toml", "Example"),
            ("name='Named'\n[settings]\nenabled=true", "toml", "Named"),
            ("title: Example", "yaml", "Example"),
            ("title: \"Example = value\"", "yaml", "Example = value"),
            ("title = \"broken", "yaml", ""),
            (
                "# comment\n\"title\" = \"Public\" # trailing",
                "toml",
                "Public",
            ),
            (
                "name='Public'\n[settings]\ntitle='Internal'",
                "toml",
                "Public",
            ),
            ("[settings]\ntitle='Internal'", "toml", ""),
            ("title: >-\n  Public\n  record", "yaml", "Public record"),
            ("name: Fallback\ntitle: Public", "yaml", "Public"),
            ("settings:\n  title: Internal", "yaml", ""),
            ("", "toml", ""),
        ] {
            let source = format!("---\n{raw}\n---\n# Body\nText");
            let doc = parse_sections(&source);
            let fm = doc.frontmatter().unwrap();
            assert_eq!(fm.raw, raw);
            assert_eq!(fm.format, expected_format, "payload {raw:?}");
            assert_eq!(fm.title, expected_title, "payload {raw:?}");
            assert_eq!(doc.total_chars(), "# Body\nText".len());
            assert_eq!(doc.get_section_text("body").as_deref(), Some("Text"));
        }
        let source = "---\r\ntitle='Café'\r\n---\r\n# Body\r\nText";
        let doc = parse_sections(source);
        assert_eq!(doc.frontmatter().unwrap().format, "toml");
        assert_eq!(doc.frontmatter().unwrap().raw, "title='Café'\r");
        assert_eq!(doc.frontmatter().unwrap().title, "Café");
    }

    #[test]
    fn section_title_retains_plus_delimiter_and_malformed_fallback() {
        for (source, expected) in [
            (
                "+++\r\n\"name\" = 'Public' # comment\r\n+++\r\n# Body",
                "Public",
            ),
            ("+++\ntitle = 'Public'\nbroken = [\n+++\n# Body", "Public"),
        ] {
            let doc = parse_sections(source);
            let metadata = doc.frontmatter().unwrap();
            assert_eq!(metadata.format, "toml");
            assert_eq!(metadata.title, expected);
            assert!(doc.anchors().contains_key("body"));
        }
    }

    #[test]
    fn quoted_xml_attribute_delimiters_stay_inside_the_opener() {
        let body = "café\nlast";
        for attrs in [
            r#"title="b > a" id="note_id""#,
            r#"id="note_id" title="b > a""#,
            "title='b > a' id='note_id'",
            r#"title="b > a </note>" id="note_id""#,
        ] {
            let source = format!("<note {attrs}>{body}</note>");
            let doc = parse_sections(&source);
            assert_eq!(doc.sections()[0].char_count, body.len());
            assert_eq!(doc.get_section_text("note_id").as_deref(), Some(body));
        }
    }

    #[test]
    fn compact_nested_sections_keep_both_bodies_and_anchors() {
        let leaf = "<section id='leaf'>café</section>";
        let inner = format!("<section id='inner'>{leaf}</section>");
        let outer = format!("{inner} keep");
        let source = format!("<section id='outer'>{outer}</section>");
        let doc = parse_sections(&source);
        assert_eq!(doc.anchors().len(), 3);
        assert_eq!(
            doc.get_section_text("outer").as_deref(),
            Some(outer.as_str())
        );
        assert_eq!(doc.get_section_text("inner").as_deref(), Some(leaf));
        assert_eq!(doc.get_section_text("leaf").as_deref(), Some("café"));
        assert_eq!(doc.sections()[0].children, [1]);
        assert_eq!(doc.sections()[1].children, [2]);
        assert_eq!(doc.sections()[2].char_count, "café".len());
    }

    #[test]
    fn sections_nested_inline_xml_consumes_each_close_once() {
        for tag in ["section", "note"] {
            let source = format!(
                "<section id='outer'>\r\n<{tag} id='inner'>café 😀</{tag}>\r\nKeep this final instruction.\r\n</section>"
            );
            let doc = parse_sections(&source);
            assert_eq!(doc.sections().len(), 2);
            assert_eq!(doc.sections()[0].end_line, 4);
            assert_eq!(doc.sections()[0].children, [1]);
            assert_eq!(doc.sections()[1].parent_idx, Some(0));
            assert_eq!(doc.sections()[1].end_line, 2);
            assert_eq!(doc.sections()[1].char_count, "café 😀".len());
            assert_eq!(doc.get_section_text("inner").as_deref(), Some("café 😀"));
            assert!(
                doc.get_section_text("outer")
                    .unwrap()
                    .ends_with("Keep this final instruction.")
            );
            assert_eq!(doc.slice_section_raw(1), Some("café 😀"));
            assert_eq!(&source[doc.sections()[1].content_range()], "café 😀");
        }
        // A distinct second closing tag on the same line can still close the outer.
        let doc =
            parse_sections("<section id='outer'>\n<section id='inner'>Body</section></section>");
        assert_eq!(doc.sections().len(), 2);
        assert_eq!(doc.sections()[0].end_line, 2);
        assert_eq!(doc.sections()[1].parent_idx, Some(0));
        assert_eq!(doc.get_section_text("inner").as_deref(), Some("Body"));
    }

    #[test]
    fn sections_frontmatter_and_serialization_projection() {
        let doc = parse_sections("+++\r\nname = 'Doc'\r\n+++\r\n\r\n# Heading\r\nBody.");
        let fm = doc.frontmatter().unwrap();
        assert_eq!(fm.format, "toml");
        assert_eq!(fm.raw, "name = 'Doc'\r");
        assert_eq!(fm.title, "Doc");
        assert_eq!(doc.total_chars(), "\n# Heading\nBody.".len());
        let value = serde_json::to_value(&doc).unwrap();
        assert_eq!(value["sections"][0]["parentIdx"], -1);
        assert!(value.get("source").is_none());
        assert!(value["sections"][0].get("contentRange").is_none());
        assert!(value["sections"][0].get("sourceRange").is_none());
    }
}
