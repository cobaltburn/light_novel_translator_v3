use gpui_kit::{
    AnyElement, App, ClickEvent, HighlightStyle, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _, StyledText,
    Window, div, px, text,
};
use std::ops::Range;

/// A label naming a section and the length of its shown text. It is
/// clickable only when given an `on_click`.
pub fn section_label(
    name: &str,
    part: usize,
    count: usize,
    on_click: Option<impl Fn(&ClickEvent, &mut Window, &mut App) + 'static>,
) -> impl IntoElement {
    let label = div()
        .id(format!("{name}-{part}"))
        .min_size_0()
        .max_w(px(120.0))
        .py_3()
        .text_color(Hsla::red())
        .child(format!("Section: {}\nCount: {}", part + 1, count));
    match on_click {
        Some(on_click) => label.hover(|s| s.underline()).on_click(on_click),
        None => label,
    }
}

/// A section's text, with the `highlights` byte ranges of it shown in red.
pub fn section_body(text: SharedString, highlights: Vec<Range<usize>>) -> AnyElement {
    if highlights.is_empty() {
        text!(text).into_any_element()
    } else {
        let red = HighlightStyle {
            color: Some(Hsla::red()),
            ..Default::default()
        };
        StyledText::new(text)
            .with_highlights(highlights.into_iter().map(|range| (range, red)))
            .into_any_element()
    }
}
