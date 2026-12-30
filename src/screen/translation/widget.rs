use crate::{
    screen::{ClearSection, ScrollTo, SetDisplay, Translate, Translation},
    widget::{
        LabelButton, PrimaryBorder as _, action_menu, entry_sidebar, numbered_bool_items,
        numbered_items, page::DisplayType, primary_button,
    },
};
use gpui_kit::{
    Anchor, AnyElement, Context, Empty, ExternalPaths, InteractiveElement as _, IntoElement,
    ParentElement as _, Styled as _, Window,
    base::{Disableable, StyledExt as _, h_flex},
    component::{
        ActiveTheme,
        button::{ButtonVariants as _, DropdownButton},
        menu::{ContextMenuExt, PopupMenu},
        popover::Popover,
        scroll::ScrollableElement,
    },
    div, list, px,
};

impl Translation {
    pub fn menu_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        h_flex()
            .gap_2()
            .child(self.epub_popover(cx))
            .child(self.server.server_popover(cx))
            .child(self.translate_button(cx))
            .child(self.server.model_select(cx))
    }

    pub fn epub_popover(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let running = self.is_running();
        let epub = self.epub_stem().unwrap_or_default();
        Popover::new("epub-popover")
            .gap_3()
            .w(px(500.0))
            .anchor(Anchor::TopLeft)
            .trigger(primary_button("epub-trigger", "epub"))
            .child(
                LabelButton::new("epub-button", "epub", epub, cx.listener(Self::select_epub))
                    .disable(running),
            )
            .child(
                LabelButton::new(
                    "glossary-button",
                    "glossary",
                    self.glossary_name().unwrap_or_default(),
                    cx.listener(Self::select_glossary),
                )
                .disable(running || self.file_path.is_none()),
            )
            .child(
                h_flex().justify_center().items_center().gap_2().children([
                    primary_button("save-button", "save")
                        .disabled(running)
                        .on_click(cx.listener(Self::save)),
                    primary_button("recover-button", "recover")
                        .disabled(running)
                        .on_click(cx.listener(Self::recover)),
                ]),
            )
    }

    /// Translates from the current page, with a menu for retrying every failed
    /// section of the book or translating every empty one. While running, it
    /// cancels the run instead.
    pub fn translate_button(&self, cx: &mut Context<Self>) -> AnyElement {
        if self.is_running() {
            return primary_button("cancel-button", "cancel")
                .on_click(cx.listener(|this, _, _, cx| {
                    this.stop();
                    cx.notify();
                }))
                .into_any_element();
        }
        let focus_handle = self.focus_handle.clone();
        let errors = self.error_jobs().count();
        let empty: usize = self.pages.iter().map(|p| p.empty_indexes().count()).sum();
        DropdownButton::new("translate-dropdown")
            .primary()
            .outline()
            .disabled(!self.can_run())
            .button(
                primary_button("translate-button", "translate")
                    .on_click(cx.listener(Self::translate)),
            )
            .dropdown_menu_with_anchor(Anchor::TopCenter, move |menu, _, _| {
                action_menu(menu, focus_handle.clone())
                    .menu_with_disabled(
                        format!("retry all errors ({errors})"),
                        Box::new(Translate::Errors),
                        errors == 0,
                    )
                    .menu_with_disabled(
                        format!("empty ({empty})"),
                        Box::new(Translate::Empty),
                        empty == 0,
                    )
            })
            .into_any_element()
    }

    pub fn page_side_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let running = self.is_running();
        let items = self
            .pages
            .iter()
            .enumerate()
            .map(|(i, p)| p.sidebar_menu_item(i, self.current_page == i, running, self, cx));
        entry_sidebar("page-sidebar", items, cx)
    }

    pub fn text_box(&self, cx: &Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex_auto()
            .min_size_0()
            .rounded_md()
            .primary_border(cx)
            .drag_over::<ExternalPaths>(|style, _, _, cx| {
                let theme = cx.theme();
                style.border_color(theme.accent).bg(theme.drop_target)
            })
            .on_drop(cx.listener(Self::on_drop_epub))
            .children(self.current_page_text(cx))
            .context_menu(self.text_menu())
    }

    /// The scrolling text of the current page, with its error cards floating over it.
    /// Only the sections in view are laid out.
    fn current_page_text(&self, cx: &Context<Self>) -> Option<impl IntoElement> {
        let page = self.current_page()?;
        let running = self.is_running();
        let text = list(self.list_state.clone(), cx.processor(Self::section_view)).size_full();
        Some(
            div()
                .relative()
                .size_full()
                .paddings(px(5.0))
                .child(text)
                .vertical_scrollbar(&self.list_state)
                .children(page.error_cards(self.current_page, running, cx)),
        )
    }

    /// Section `part` of the current page, as an item of the text's list.
    fn section_view(&mut self, part: usize, _: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let running = self.is_running();
        self.current_page()
            .and_then(|p| p.section_text(part, self.display, self.current_page, running, cx))
            .unwrap_or_else(|| Empty.into_any_element())
    }

    /// The text box's context menu: display and scrolling commands, plus a
    /// submenu for clearing individual translations.
    fn text_menu(
        &self,
    ) -> impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static {
        let focus_handle = self.focus_handle.clone();
        let display = self.display;
        let running = self.is_running();
        let page = self.current_page;
        let empty: Vec<_> = self
            .current_page()
            .map_or_default(|p| p.sections.iter().map(|s| s.content.is_empty()).collect());
        move |menu, window, cx| {
            let menu = DisplayType::ALL.into_iter().fold(
                action_menu(menu, focus_handle.clone()).separator(),
                |menu, item| {
                    menu.menu_with_check(item.label(), display == item, Box::new(SetDisplay(item)))
                },
            );
            let count = empty.len();
            let menu = menu
                .separator()
                .submenu("jump section", window, cx, move |menu, _, _| {
                    numbered_items(menu.separator(), count, "section", false, |part| {
                        Box::new(ScrollTo { part })
                    })
                });
            if empty.is_empty() {
                return menu;
            }
            let empty = empty.clone();
            menu.separator()
                .submenu("clear section", window, cx, move |menu, _, _| {
                    numbered_bool_items(menu, empty.clone(), "section", running, |part| {
                        Box::new(ClearSection { page, part })
                    })
                })
        }
    }
}
