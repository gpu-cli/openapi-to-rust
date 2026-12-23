//! Keeps OpenAPI descriptions from turning into Rust doctests.
//!
//! rustdoc compiles every indented code block, and every fenced block it does
//! not recognize as another language, as Rust. A spec description is never a
//! Rust example, so those blocks are relabelled as text. Blocks are located
//! with the same Markdown parser rustdoc uses, so nested lists and continuation
//! lines that merely look indented are left alone.

use pulldown_cmark::{CodeBlockKind, Event, Options, Parser, Tag, TagEnd};
use std::borrow::Cow;
use std::ops::Range;

/// Return `text` with every block rustdoc would compile marked as text.
pub(crate) fn doc_safe(text: &str) -> Cow<'_, str> {
    // Every code block needs one of these, so most descriptions stop here.
    if !["```", "~~~", "    ", "\t"]
        .iter()
        .any(|s| text.contains(s))
    {
        return Cow::Borrowed(text);
    }
    let blocks = doctest_blocks(text);
    if blocks.is_empty() {
        return Cow::Borrowed(text);
    }

    let mut out = text.to_string();
    // Back to front, so earlier byte ranges stay valid.
    for block in blocks.iter().rev() {
        match block {
            DoctestBlock::Fenced { range, info } => {
                relabel_fence(&mut out, range.clone(), info);
            }
            DoctestBlock::Indented { content } => fence_indented(&mut out, content.clone()),
        }
    }
    if doctest_blocks(&out).is_empty() {
        Cow::Owned(out)
    } else {
        // Unusual nesting the edits above did not neutralize.
        let fence = fence_for(text);
        Cow::Owned(format!("{fence}text\n{text}\n{fence}"))
    }
}

enum DoctestBlock {
    Fenced { range: Range<usize>, info: String },
    Indented { content: Range<usize> },
}

fn doctest_blocks(text: &str) -> Vec<DoctestBlock> {
    // The extensions rustdoc enables that can change block structure.
    let options = Options::ENABLE_TABLES
        | Options::ENABLE_FOOTNOTES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS;
    let mut blocks = Vec::new();
    let mut indented: Option<Range<usize>> = None;
    let mut in_indented = false;
    for (event, range) in Parser::new_ext(text, options).into_offset_iter() {
        match event {
            Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(info))) if is_rust(&info) => {
                blocks.push(DoctestBlock::Fenced {
                    range,
                    info: info.to_string(),
                });
            }
            Event::Start(Tag::CodeBlock(CodeBlockKind::Indented)) => in_indented = true,
            Event::Text(_) if in_indented => {
                indented = Some(match indented {
                    Some(content) => content.start..range.end,
                    None => range,
                });
            }
            Event::End(TagEnd::CodeBlock) if in_indented => {
                in_indented = false;
                if let Some(content) = indented.take() {
                    blocks.push(DoctestBlock::Indented { content });
                }
            }
            _ => {}
        }
    }
    blocks
}

/// Whether rustdoc would compile a fence with this info string. Blocks marked
/// `ignore` are never compiled, so they stay as they are.
fn is_rust(info: &str) -> bool {
    let mut rust = false;
    let mut other_language = false;
    let info = without_comments(info);
    for token in info
        .split([',', ' ', '\t'])
        .filter(|token| !token.is_empty())
    {
        match token {
            "ignore" => return false,
            "rust" => rust = true,
            // Ahead of any other language, these make rustdoc assume Rust.
            "should_panic" | "no_run" | "test_harness" | "compile_fail" => {
                rust |= !other_language;
            }
            _ if ["ignore-", "edition", "standalone", "{", "."]
                .iter()
                .any(|prefix| token.starts_with(prefix)) => {}
            _ if token.len() == 5
                && token.starts_with('E')
                && token[1..].bytes().all(|byte| byte.is_ascii_digit()) => {}
            _ => other_language = true,
        }
    }
    rust || !other_language
}

/// Drop the `(...)` comments rustdoc allows in an info string.
fn without_comments(info: &str) -> String {
    let mut out = String::with_capacity(info.len());
    let mut in_comment = false;
    for c in info.chars() {
        match c {
            '(' => in_comment = true,
            ')' if in_comment => {
                in_comment = false;
                out.push(' ');
            }
            _ if !in_comment => out.push(c),
            _ => {}
        }
    }
    out
}

fn relabel_fence(out: &mut String, range: Range<usize>, info: &str) {
    let line_end = out[range.clone()]
        .find('\n')
        .map_or(range.end, |offset| range.start + offset);
    let marker = out[range.start..line_end]
        .find(['`', '~'])
        .map_or(range.start, |offset| range.start + offset);
    let marker_char = if out[marker..].starts_with('~') {
        '~'
    } else {
        '`'
    };
    let info_start = marker
        + out[marker..line_end]
            .find(|c| c != marker_char)
            .unwrap_or(line_end - marker);
    // Keep highlighting for a block that really is Rust.
    let label = if info.split([',', ' ', '\t']).any(|token| token == "rust") {
        "rust,ignore"
    } else {
        "text"
    };
    out.replace_range(info_start..line_end, label);
}

/// Surround an indented block with a text fence, repeating the container prefix
/// (list indentation, `>` markers) on the lines that are added.
fn fence_indented(out: &mut String, content: Range<usize>) {
    let line_start = out[..content.start].rfind('\n').map_or(0, |at| at + 1);
    let before = &out[line_start..content.start];
    // The four columns that made this a code block are spaces or one tab.
    let container = before
        .strip_suffix("    ")
        .or_else(|| before.strip_suffix('\t'))
        .unwrap_or(before)
        .len();
    let prefix: String = before[..container]
        .chars()
        .map(|c| if c == '>' || c == '\t' { c } else { ' ' })
        .collect();
    let body_end = content.start + out[content.clone()].trim_end_matches(['\r', '\n']).len();
    let fence = fence_for(&out[content.start..body_end]);
    out.insert_str(body_end, &format!("\n{prefix}{fence}"));
    out.insert_str(line_start + container, &format!("{fence}text\n{prefix}"));
}

/// A backtick fence longer than any run inside `body`.
fn fence_for(body: &str) -> String {
    let longest = body
        .split(|c| c != '`')
        .map(str::len)
        .max()
        .unwrap_or_default();
    "`".repeat(longest.max(2) + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_safe(text: &str) -> String {
        let safe = doc_safe(text).into_owned();
        assert!(doctest_blocks(&safe).is_empty(), "still a doctest:\n{safe}");
        assert_eq!(doc_safe(&safe), safe, "not idempotent");
        safe
    }

    #[test]
    fn indented_block_becomes_a_text_fence() {
        assert_eq!(
            assert_safe("Status.\n\nValues:\n\n    * RFC 7231\n    * RFC 6585"),
            "Status.\n\nValues:\n\n```text\n    * RFC 7231\n    * RFC 6585\n```"
        );
    }

    #[test]
    fn text_after_an_indented_block_stays_outside_it() {
        assert_eq!(
            assert_safe("A:\n\n    x\n\n    y\n\nB"),
            "A:\n\n```text\n    x\n\n    y\n```\n\nB"
        );
    }

    #[test]
    fn trailing_whitespace_does_not_break_the_closing_fence() {
        for tail in ["\t", "\u{a0}", "  "] {
            assert_eq!(
                assert_safe(&format!("A:\n\n    x{tail}\n\nB")),
                format!("A:\n\n```text\n    x{tail}\n```\n\nB")
            );
        }
    }

    #[test]
    fn info_strings_rustdoc_still_reads_as_rust_are_relabelled() {
        for info in ["(json)", "no_run,json", "compile_fail text"] {
            assert_eq!(
                assert_safe(&format!("```{info}\nx\n```")),
                "```text\nx\n```"
            );
        }
    }

    #[test]
    fn unlabelled_and_rust_fences_are_relabelled_once() {
        assert_eq!(assert_safe("```\n{}\n```\nend"), "```text\n{}\n```\nend");
        assert_eq!(
            assert_safe("~~~ rust\nfn a() {}\n~~~"),
            "~~~rust,ignore\nfn a() {}\n~~~"
        );
    }

    #[test]
    fn other_languages_and_prose_are_untouched() {
        for text in [
            "```json\n{\"a\": 1}\n```",
            "- a\n    - nested\n    - list\n\n    continued",
            "para\n    lazy continuation",
            "Template {name}\nHuman: hi",
        ] {
            assert!(matches!(doc_safe(text), Cow::Borrowed(_)), "{text}");
        }
    }

    #[test]
    fn nested_and_odd_blocks_are_neutralized() {
        for text in [
            "> quote\n>\n>     code\n>     more",
            "- item\n\n      code in item\n\n- next",
            "\tcode\n\tmore",
            "    leading",
            "    a ``` b",
            "1. x\n\n   ```\n   y\n   ```",
            "-     code",
            "> ```\n> unclosed",
            "é\n\n    ünï\r\n    x\r\n",
            "```",
        ] {
            assert_safe(text);
        }
    }
}
