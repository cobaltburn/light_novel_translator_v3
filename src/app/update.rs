use crate::{
    app::{Screen, Translator},
    screen::Translation,
    server::ServerUpdate as _,
};
use gpui_kit::{AppContext, ClickEvent, Context, Window};

impl Translator {
    pub fn close_tab(&mut self, index: usize, cx: &mut Context<Self>) {
        if self.translations.len() > 1 {
            self.translations.remove(index);
            if self.active_tab > index {
                self.active_tab -= 1;
            }
            self.active_tab = self.active_tab.min(self.translations.len() - 1);
            cx.notify();
        }
    }

    pub fn new_tab(&mut self, _: &ClickEvent, window: &mut Window, cx: &mut Context<Self>) {
        let server_builder = { self.active_tab().read(cx).server.builder(cx) };
        let tab = cx.new(|cx| {
            let mut tab = Translation::from_server(server_builder.build(window, cx), cx);
            tab.load_models(window, cx);
            tab
        });
        self.translations.push(tab);
        self.active_tab = self.translations.len() - 1;
        self.tab_scroll_handle.scroll_to_item(self.active_tab);
        cx.notify();
    }

    pub fn set_tab(&mut self, i: &usize, _: &mut Window, cx: &mut Context<Self>) {
        self.active_tab = *i;
        cx.notify();
    }

    pub fn set_screen(&mut self, screen: Screen, cx: &mut Context<Self>) {
        self.screen = screen;
        cx.notify();
    }
}
