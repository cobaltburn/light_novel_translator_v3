use crate::app::{Screen, Translator};
use gpui_kit::{
    Context, IntoElement, ParentElement as _, Render, Styled as _, Window,
    base::{h_flex, v_flex},
    component::sidebar::{Sidebar, SidebarMenu, SidebarMenuItem},
    px,
};

impl Render for Translator {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let screens = [Screen::Translation, Screen::Glossary, Screen::Build];
        h_flex()
            .size_full()
            .child(
                Sidebar::new("navigation-sidebar").w(px(150.0)).child(
                    SidebarMenu::new()
                        .gap_2()
                        .children(screens.into_iter().map(|screen| {
                            SidebarMenuItem::new(screen.to_string())
                                .text_base()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.set_screen(screen, cx);
                                }))
                        })),
                ),
            )
            .child(match self.screen {
                Screen::Translation => self.translation_view(window, cx).into_any_element(),
                Screen::Build => self.format.clone().into_any_element(),
                Screen::Glossary => self.glossary.clone().into_any_element(),
            })
    }
}

impl Translator {
    pub fn translation_view(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .size_full()
            .min_size_0()
            .child(self.tab_bar(cx))
            .child(self.active_tab().clone())
    }
}
