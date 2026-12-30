//! Changes to the tab's pages as their translation streams in.

use crate::{
    page::{Activity, PageError, Section, check_page_at},
    screen::Translation,
};
use gpui_kit::{Context, Window};

impl Translation {
    pub fn set_activity(&mut self, page: usize, activity: Activity, cx: &mut Context<Self>) {
        if let Some(page) = self.pages.get_mut(page) {
            page.activity = activity;
            cx.notify();
        }
    }

    pub fn append_content(&mut self, page: usize, part: usize, text: &str, cx: &mut Context<Self>) {
        if let Some(section) = self.section_mut(page, part) {
            section.content.push_str(text);
            self.remeasure_section(page, part);
            cx.notify();
        }
    }

    /// Whether a section's translation has grown so long that it should be cut off.
    pub fn is_runaway(&self, page: usize, part: usize) -> bool {
        self.pages
            .get(page)
            .and_then(|page| page.sections.get(part))
            .is_some_and(Section::is_runaway)
    }

    pub fn clean_section(&mut self, page: usize, part: usize, cx: &mut Context<Self>) {
        if let Some(section) = self.section_mut(page, part) {
            section.clean();
            self.remeasure_section(page, part);
            cx.notify();
        }
    }

    /// Clears one translation without disturbing its Japanese source or the other sections.
    pub fn clear_part(
        &mut self,
        page: usize,
        part: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.is_running() {
            return;
        }
        let Some(section) = self.section_mut(page, part) else {
            return;
        };
        if section.content.is_empty() {
            return;
        }
        section.content.clear();
        self.pages[page].errors.retain(|e| !e.depends_on(part));
        self.history = None;
        check_page_at(&mut self.pages, page);
        self.remeasure_section(page, part);
        self.backup(window, cx);
        cx.notify();
    }

    pub fn reasoning_error(&mut self, page: usize, part: usize, cx: &mut Context<Self>) {
        if let Some(page) = self.pages.get_mut(page) {
            page.errors.push(PageError::reasoning(part));
            cx.notify();
        };
    }

    fn section_mut(&mut self, page: usize, part: usize) -> Option<&mut Section> {
        self.pages.get_mut(page)?.sections.get_mut(part)
    }
}
