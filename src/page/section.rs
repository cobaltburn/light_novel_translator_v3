use crate::text::clean_invisible_chars;
use gpui_kit::SharedString;
use rig::message::Message;
use serde::{Deserialize, Serialize};

const SECTION_CAPACITY: usize = 8 * 1024;
const END_LINES: usize = 10;
/// A translation this many times the size of its Japanese is a model gone wrong.
/// Kept far above the Size check, which correct translations sometimes fail.
const RUNAWAY_RATIO: usize = 2;
/// Extra bytes allowed on top, so that short sections aren't cut off.
const RUNAWAY_ALLOWANCE: usize = 1000;

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Section {
    pub japanese: SharedString,
    pub content: String,
}

impl Section {
    pub fn new(japanese: String) -> Self {
        Self {
            japanese: japanese.into(),
            content: String::with_capacity(SECTION_CAPACITY),
        }
    }

    pub fn history_message(&self) -> [Message; 2] {
        [
            Message::user(self.japanese.to_string()),
            Message::assistant(&self.content),
        ]
    }

    /// Whether the translation is so long that the model must have gone wrong, so
    /// its stream should be cut off.
    pub fn is_runaway(&self) -> bool {
        self.content.len() > self.japanese.len() * RUNAWAY_RATIO + RUNAWAY_ALLOWANCE
    }

    pub fn clean(&mut self) {
        self.content = clean_invisible_chars(self.content.as_str());
        self.content = self.content.replace(['“', '”'], "\"");
        self.split_lines();
    }

    fn split_lines(&mut self) {
        let lines: Vec<_> = self.content.lines().collect();
        let mut text = Vec::new();
        for [l1, l2] in lines.array_windows() {
            text.push(*l1);
            if !l1.is_empty() && !l2.is_empty() {
                text.push("");
            }
        }

        if let Some(last) = lines.last() {
            text.push(last);
        };

        self.content = text.join("\n")
    }

    pub fn end_lines(&self) -> String {
        let lines: Vec<_> = self.content.lines().collect();
        lines
            .get(lines.len().saturating_sub(END_LINES)..)
            .unwrap_or_default()
            .join("\n")
    }
}

#[cfg(test)]
mod tests {
    use super::{RUNAWAY_ALLOWANCE, RUNAWAY_RATIO, Section};

    fn section(japanese: &str, content: String) -> Section {
        Section {
            japanese: japanese.to_string().into(),
            content,
        }
    }

    #[test]
    fn only_text_past_the_limit_is_runaway() {
        let japanese = "あ".repeat(2700);
        let limit = japanese.len() * RUNAWAY_RATIO + RUNAWAY_ALLOWANCE;

        // Over the Size check, but still a plausible translation.
        assert!(!section(&japanese, "a".repeat(japanese.len() * 3 / 2)).is_runaway());
        assert!(!section(&japanese, "a".repeat(limit)).is_runaway());
        assert!(section(&japanese, "a".repeat(limit + 1)).is_runaway());
    }

    #[test]
    fn a_short_section_has_room_for_a_long_translation() {
        assert!(!section("第一章", "a".repeat(300)).is_runaway());
    }
}
