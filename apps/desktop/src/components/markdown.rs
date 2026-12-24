//! Embedded Markdown documents and a small GPUI renderer for them.
//!
//! Supported syntax: headings (`#`–`####`), paragraphs, bullet/ordered lists,
//! blockquotes, fenced code blocks, horizontal rules, `**bold**` and `` `code` ``.

#![allow(clippy::collapsible_if)]

use std::ops::Range;

use gpui::{FontWeight, HighlightStyle, StyledText, div, prelude::*, px};

use super::theme::Theme;

pub const TERMS_MD: &str = include_str!("../../docs/TERMS.md");
pub const SECURITY_MD: &str = include_str!("../../docs/SECURITY.md");

#[derive(Debug, Clone, PartialEq, Eq)]
enum Block {
    Heading(usize, String),
    Paragraph(String),
    Bullets(Vec<String>),
    Ordered(Vec<String>),
    Quote(String),
    Code(String),
    Rule,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Inline {
    Text(String),
    Strong(String),
    Code(String),
}

fn heading(line: &str) -> Option<(usize, &str)> {
    let level = line.chars().take_while(|ch| *ch == '#').count();
    if level == 0 || level > 4 {
        return None;
    }
    let rest = &line[level..];
    if !rest.starts_with(' ') {
        return None;
    }
    Some((level, rest.trim()))
}

fn bullet_item(line: &str) -> Option<&str> {
    line.strip_prefix("- ").or_else(|| line.strip_prefix("* "))
}

fn ordered_item(line: &str) -> Option<&str> {
    let digits = line.chars().take_while(|ch| ch.is_ascii_digit()).count();
    if digits == 0 {
        return None;
    }
    line[digits..].strip_prefix(". ").map(str::trim)
}

fn flush_paragraph(paragraph: &mut Vec<&str>, blocks: &mut Vec<Block>) {
    if !paragraph.is_empty() {
        blocks.push(Block::Paragraph(paragraph.join(" ")));
        paragraph.clear();
    }
}

fn flush_bullets(bullets: &mut Vec<String>, blocks: &mut Vec<Block>) {
    if !bullets.is_empty() {
        blocks.push(Block::Bullets(std::mem::take(bullets)));
    }
}

fn flush_ordered(ordered: &mut Vec<String>, blocks: &mut Vec<Block>) {
    if !ordered.is_empty() {
        blocks.push(Block::Ordered(std::mem::take(ordered)));
    }
}

fn flush_all(
    paragraph: &mut Vec<&str>,
    bullets: &mut Vec<String>,
    ordered: &mut Vec<String>,
    blocks: &mut Vec<Block>,
) {
    flush_paragraph(paragraph, blocks);
    flush_bullets(bullets, blocks);
    flush_ordered(ordered, blocks);
}

fn parse_blocks(source: &str) -> Vec<Block> {
    let mut blocks = Vec::new();
    let mut paragraph: Vec<&str> = Vec::new();
    let mut bullets: Vec<String> = Vec::new();
    let mut ordered: Vec<String> = Vec::new();
    let mut code: Option<Vec<&str>> = None;

    for raw in source.lines() {
        let trimmed = raw.trim();
        if let Some(buffer) = code.as_mut() {
            if trimmed.starts_with("```") {
                blocks.push(Block::Code(buffer.join("\n")));
                code = None;
            } else {
                buffer.push(raw.trim_end());
            }
            continue;
        }
        if trimmed.starts_with("```") {
            flush_all(&mut paragraph, &mut bullets, &mut ordered, &mut blocks);
            code = Some(Vec::new());
            continue;
        }
        if trimmed.is_empty() {
            flush_all(&mut paragraph, &mut bullets, &mut ordered, &mut blocks);
            continue;
        }
        if let Some((level, text)) = heading(trimmed) {
            flush_all(&mut paragraph, &mut bullets, &mut ordered, &mut blocks);
            blocks.push(Block::Heading(level, text.to_string()));
            continue;
        }
        if trimmed == "---" || trimmed == "***" {
            flush_all(&mut paragraph, &mut bullets, &mut ordered, &mut blocks);
            blocks.push(Block::Rule);
            continue;
        }
        if let Some(text) = trimmed.strip_prefix("> ") {
            flush_all(&mut paragraph, &mut bullets, &mut ordered, &mut blocks);
            blocks.push(Block::Quote(text.to_string()));
            continue;
        }
        if let Some(item) = bullet_item(trimmed) {
            flush_paragraph(&mut paragraph, &mut blocks);
            flush_ordered(&mut ordered, &mut blocks);
            bullets.push(item.to_string());
            continue;
        }
        if let Some(item) = ordered_item(trimmed) {
            flush_paragraph(&mut paragraph, &mut blocks);
            flush_bullets(&mut bullets, &mut blocks);
            ordered.push(item.to_string());
            continue;
        }
        flush_bullets(&mut bullets, &mut blocks);
        flush_ordered(&mut ordered, &mut blocks);
        paragraph.push(trimmed);
    }

    if let Some(buffer) = code {
        blocks.push(Block::Code(buffer.join("\n")));
    }
    flush_all(&mut paragraph, &mut bullets, &mut ordered, &mut blocks);
    blocks
}

fn parse_inline(text: &str) -> Vec<Inline> {
    let mut parts = Vec::new();
    let mut plain = String::new();
    let mut rest = text;

    while !rest.is_empty() {
        if let Some(after) = rest.strip_prefix("**") {
            if let Some(end) = after.find("**") {
                if !plain.is_empty() {
                    parts.push(Inline::Text(std::mem::take(&mut plain)));
                }
                parts.push(Inline::Strong(after[..end].to_string()));
                rest = &after[end + 2..];
                continue;
            }
        }
        if let Some(after) = rest.strip_prefix('`') {
            if let Some(end) = after.find('`') {
                if !plain.is_empty() {
                    parts.push(Inline::Text(std::mem::take(&mut plain)));
                }
                parts.push(Inline::Code(after[..end].to_string()));
                rest = &after[end + 1..];
                continue;
            }
        }
        let Some(ch) = rest.chars().next() else {
            break;
        };
        plain.push(ch);
        rest = &rest[ch.len_utf8()..];
    }
    if !plain.is_empty() {
        parts.push(Inline::Text(plain));
    }
    parts
}

fn inline_text(text: &str, theme: &Theme) -> StyledText {
    let parts = parse_inline(text);
    let mut out = String::new();
    let mut highlights: Vec<(Range<usize>, HighlightStyle)> = Vec::new();
    for part in parts {
        match part {
            Inline::Text(value) => out.push_str(&value),
            Inline::Strong(value) => {
                let start = out.len();
                out.push_str(&value);
                highlights.push((
                    start..out.len(),
                    HighlightStyle {
                        color: Some(theme.text),
                        font_weight: Some(FontWeight::SEMIBOLD),
                        ..Default::default()
                    },
                ));
            }
            Inline::Code(value) => {
                let start = out.len();
                out.push_str(&value);
                highlights.push((
                    start..out.len(),
                    HighlightStyle {
                        color: Some(theme.text),
                        background_color: Some(theme.surface_hover),
                        ..Default::default()
                    },
                ));
            }
        }
    }
    StyledText::new(out).with_highlights(highlights)
}

fn render_block(block: Block, theme: &Theme) -> gpui::AnyElement {
    match block {
        Block::Heading(1, text) => div()
            .text_size(px(16.))
            .line_height(px(22.))
            .font_weight(FontWeight::BOLD)
            .text_color(theme.text)
            .child(inline_text(&text, theme))
            .into_any_element(),
        Block::Heading(2, text) => div()
            .mt(px(8.))
            .text_size(px(13.))
            .line_height(px(19.))
            .font_weight(FontWeight::BOLD)
            .text_color(theme.text)
            .child(inline_text(&text, theme))
            .into_any_element(),
        Block::Heading(_, text) => div()
            .mt(px(4.))
            .text_size(px(12.))
            .line_height(px(18.))
            .font_weight(FontWeight::BOLD)
            .text_color(theme.text)
            .child(inline_text(&text, theme))
            .into_any_element(),
        Block::Paragraph(text) => div()
            .text_size(px(13.))
            .line_height(px(21.))
            .text_color(theme.muted)
            .child(inline_text(&text, theme))
            .into_any_element(),
        Block::Bullets(items) => div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .pl(px(8.))
            .children(items.into_iter().map(|item| {
                div()
                    .flex()
                    .items_start()
                    .gap(px(8.))
                    .text_size(px(13.))
                    .line_height(px(21.))
                    .text_color(theme.muted)
                    .child(
                        div()
                            .flex_none()
                            .w(px(10.))
                            .text_color(theme.muted)
                            .child("•"),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .child(inline_text(&item, theme)),
                    )
            }))
            .into_any_element(),
        Block::Ordered(items) => div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .pl(px(8.))
            .children(items.into_iter().enumerate().map(|(index, item)| {
                div()
                    .flex()
                    .items_start()
                    .gap(px(8.))
                    .text_size(px(13.))
                    .line_height(px(21.))
                    .text_color(theme.muted)
                    .child(
                        div()
                            .flex_none()
                            .min_w(px(16.))
                            .text_color(theme.muted)
                            .child(format!("{}.", index + 1)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .child(inline_text(&item, theme)),
                    )
            }))
            .into_any_element(),
        Block::Quote(text) => div()
            .pl(px(12.))
            .py(px(2.))
            .border_l_2()
            .border_color(theme.accent)
            .text_size(px(13.))
            .line_height(px(20.))
            .italic()
            .text_color(theme.muted)
            .child(inline_text(&text, theme))
            .into_any_element(),
        Block::Code(code) => div()
            .w_full()
            .p(px(10.))
            .rounded(theme.r(8.))
            .border_1()
            .border_color(theme.border)
            .bg(theme.bg_alt)
            .text_size(px(12.))
            .line_height(px(18.))
            .text_color(theme.text)
            .child(code)
            .into_any_element(),
        Block::Rule => div()
            .my(px(4.))
            .w_full()
            .h(px(1.))
            .bg(theme.border)
            .into_any_element(),
    }
}

pub fn render(source: &str, theme: &Theme) -> impl IntoElement {
    let blocks = parse_blocks(source);
    div()
        .w_full()
        .min_w(px(0.))
        .flex()
        .flex_col()
        .gap(px(8.))
        .children(blocks.into_iter().map(|block| render_block(block, theme)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_headings_lists_quotes_and_code() {
        let doc = "\
# Title

Paragraph with **bold** and `code`.

- First
- Second

1. One
2. Two

> Note

---

```
let x = 1;
```
";
        let blocks = parse_blocks(doc);
        assert_eq!(blocks.len(), 7);
        assert_eq!(blocks[0], Block::Heading(1, "Title".into()));
        assert_eq!(
            blocks[1],
            Block::Paragraph("Paragraph with **bold** and `code`.".into())
        );
        assert_eq!(
            blocks[2],
            Block::Bullets(vec!["First".into(), "Second".into()])
        );
        assert_eq!(blocks[3], Block::Ordered(vec!["One".into(), "Two".into()]));
        assert_eq!(blocks[4], Block::Quote("Note".into()));
        assert_eq!(blocks[5], Block::Rule);
        assert_eq!(blocks[6], Block::Code("let x = 1;".into()));
    }

    #[test]
    fn parses_inline_bold_and_code() {
        let parts = parse_inline("Use **HTTPS** and `settings.json` only.");
        assert_eq!(
            parts,
            vec![
                Inline::Text("Use ".into()),
                Inline::Strong("HTTPS".into()),
                Inline::Text(" and ".into()),
                Inline::Code("settings.json".into()),
                Inline::Text(" only.".into()),
            ]
        );
    }

    #[test]
    fn embedded_docs_parse_non_empty() {
        assert!(parse_blocks(TERMS_MD).len() > 5);
        assert!(parse_blocks(SECURITY_MD).len() > 5);
    }
}
