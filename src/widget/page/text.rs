use crate::{
    page::{ErrorType, Page},
    text::japanese_ranges,
    widget::page::{DisplayType, section_body, section_label},
};
use gpui_kit::{
    AnyElement, App, ClickEvent, Context, IntoElement as _, ParentElement as _, Styled as _,
    Window, div,
};

/// What clicking a section's label or error card does.
pub trait PageAction: Sized + 'static {
    fn start_section(
        &mut self,
        page: usize,
        part: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    );

    /// Re-runs every failed section of page `page`.
    fn start_errors(&mut self, page: usize, window: &mut Window, cx: &mut Context<Self>);
}

/// A click handler that calls [`PageAction::start_section`] for section `part` of page `page`.
/// This does what `cx.listener` does, but builds the closure itself: the type
/// `cx.listener` returns keeps `cx` borrowed, and this one doesn't.
pub fn start_section_listener<T: PageAction>(
    cx: &Context<T>,
    page: usize,
    part: usize,
) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static + use<T> {
    let view = cx.entity().downgrade();
    move |_, window, cx| {
        view.update(cx, |this, cx| this.start_section(page, part, window, cx))
            .ok();
    }
}

impl Page {
    /// Section `part` of the page at index `page`, as `display` shows it. When the
    /// translation is shown, a section that failed the Japanese check has its
    /// Japanese characters highlighted. The section label can't be clicked while
    /// `running`, since starting a section cancels the current run.
    pub fn section_text<T: PageAction>(
        &self,
        part: usize,
        display: DisplayType,
        page: usize,
        running: bool,
        cx: &Context<T>,
    ) -> Option<AnyElement> {
        let text = display.section_text(self.sections.get(part)?);
        let name = self
            .path
            .file_name()
            .map_or_default(|e| e.to_string_lossy());

        let shows_translation = matches!(display, DisplayType::Full | DisplayType::End);
        let japanese_error = || {
            self.errors
                .iter()
                .any(|e| e.index == part && matches!(e.error, ErrorType::Japanese))
        };
        let highlights = if shows_translation && japanese_error() {
            japanese_ranges(&text)
        } else {
            Vec::new()
        };
        let on_click = (!running).then(|| start_section_listener(cx, page, part));

        Some(
            div()
                .w_full()
                .child(section_label(&name, part, text.len(), on_click))
                .child(section_body(text, highlights))
                .into_any_element(),
        )
    }
}
