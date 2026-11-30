//! A page's translation is stored as text split up by `<part>` tags.

use regex::Regex;
use std::sync::LazyLock;

const PARTITION_SIZE: usize = 8000;
/// The longest quote kept together as one sentence; longer ones split at 。 as usual.
const MAX_QUOTE: usize = PARTITION_SIZE / 4;

static PART_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<part>.*?</part>").unwrap());

pub fn part_tag(n: usize) -> String {
    format!("\n<part>{}</part>\n", n)
}

pub fn partition_text(text: &str) -> Vec<String> {
    text.lines()
        .fold(Vec::new(), |mut sections: Vec<String>, line| {
            for sentence in split_line(line) {
                if let Some(section) = sections.last_mut()
                    && section.len() < PARTITION_SIZE
                {
                    section.push_str(&sentence);
                } else {
                    sections.push(sentence);
                }
            }

            if let Some(msg) = sections.last_mut() {
                msg.push('\n');
            }

            sections
        })
}

pub fn split_line(line: &str) -> Vec<String> {
    let mut sentences = Vec::new();
    let mut quote: Vec<&str> = Vec::new();
    let mut depth = 0usize;
    for chunk in line.split_inclusive('。') {
        let was_open = depth > 0;
        for c in chunk.chars() {
            match c {
                '「' => depth += 1,
                '」' => depth = depth.saturating_sub(1),
                _ => {}
            }
        }
        if !was_open && depth == 0 {
            sentences.push(chunk.to_string());
            continue;
        }
        quote.push(chunk);
        if depth == 0 {
            if quote.iter().map(|c| c.len()).sum::<usize>() <= MAX_QUOTE {
                sentences.push(quote.concat());
            } else {
                sentences.extend(quote.iter().map(|c| c.to_string()));
            }
            quote.clear();
        }
    }
    sentences.extend(quote.into_iter().map(String::from));

    sentences
}

pub fn markdown_sections(markdown: &str) -> Vec<String> {
    partition_text(markdown)
        .into_iter()
        .filter(|e| !is_empty_section(e))
        .collect()
}

pub fn is_empty_section(section: &str) -> bool {
    section.trim().trim_matches('#').is_empty()
}

/// The translated sections of a page, indexed the same way as `AnchorPosition::section`.
pub fn content_sections(content: &str) -> impl Iterator<Item = &str> {
    PART_RE.split(content).filter(|e| !e.trim().is_empty())
}

#[cfg(test)]
mod tests {
    use super::{MAX_QUOTE, split_line};

    #[test]
    fn quote_followed_by_text_closes_quote() {
        assert_eq!(
            split_line("「こんにちは。」と言った。次の文。最後の文。"),
            ["「こんにちは。」と言った。", "次の文。", "最後の文。"]
        );
    }

    #[test]
    fn quote_without_period_does_not_open_quote() {
        assert_eq!(
            split_line("「はい」と言った。次の文。"),
            ["「はい」と言った。", "次の文。"]
        );
    }

    #[test]
    fn sentences_inside_quote_stay_together() {
        assert_eq!(
            split_line("「行こう。早く。」次の文。"),
            ["「行こう。早く。」次の文。"]
        );
    }

    #[test]
    fn unclosed_quote_splits_as_usual() {
        assert_eq!(
            split_line("前の文。「行こう。早く。次の文。"),
            ["前の文。", "「行こう。", "早く。", "次の文。"]
        );
    }

    #[test]
    fn stray_closing_bracket_is_ignored() {
        assert_eq!(split_line("」あ。い。"), ["」あ。", "い。"]);
    }

    #[test]
    fn quote_over_max_splits_as_usual() {
        let line = format!("「{}」", "あいうえお。".repeat(200));
        assert!(line.len() > MAX_QUOTE);
        assert_eq!(split_line(&line).len(), 201);
    }
}
