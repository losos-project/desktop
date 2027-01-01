//! Drawing the window.

use gpui::{
    div, px, ClickEvent, Context, FocusHandle, InteractiveElement, IntoElement, KeyDownEvent,
    KeyUpEvent, ModifiersChangedEvent, ParentElement, Render, Styled, Window,
};
use losos_words::t;
use mcsapi_components_gpui::{
    Alert, Button, HanFonts, Measure, Progress, ScrollArea, Toaster, Tokens,
};

use super::page::Draw;
use super::BrowserWindow;
use danube_shared::{Command, Tab};

impl BrowserWindow {
    /// The page area: the page, an extension's popup over its top right
    /// corner, a crashed page's notice, and the link under the pointer.
    fn page_area(&self, tab: Option<&Tab>, t: &Tokens, cx: &mut Context<Self>) -> impl IntoElement {
        let image = tab.and_then(|tab| self.state.frames.get(&tab.id).cloned());
        let link = self
            .state
            .hovered_link
            .clone()
            .filter(|_| self.input.borrow().is_over());
        let input = self.input.clone();
        let mut area = div()
            .id("page")
            .relative()
            .flex_1()
            .min_h_0()
            .bg(t.background)
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, e: &KeyDownEvent, _, cx| {
                this.input.borrow_mut().key_down(&e.keystroke, cx);
            }))
            .on_key_up(cx.listener(|this, e: &KeyUpEvent, _, _| {
                this.input.borrow_mut().key_up(&e.keystroke);
            }))
            .on_modifiers_changed(cx.listener(|this, e: &ModifiersChangedEvent, _, _| {
                this.input.borrow_mut().modifiers_changed(e.modifiers);
            }));
        let Some(tab) = tab else { return area };
        if tab.crashed {
            return area.child(Self::crashed(tab, t, cx));
        }
        area = area.child(Draw::page(&input, image, link.is_some(), &self.focus));
        if let Some((_, width, height)) = &self.state.popup {
            area = area.child(
                div()
                    .absolute()
                    .top_0()
                    .right_0()
                    .w(Self::extent(*width))
                    .h(Self::extent(*height))
                    .max_w_full()
                    .max_h_full()
                    .child(Draw::popup(
                        &input,
                        self.state.popup_frame.clone(),
                        t.border,
                    )),
            );
        }
        match link {
            Some(link) => area.child(
                div()
                    .absolute()
                    .left(px(6.0))
                    .bottom(px(2.0))
                    .max_w(gpui::relative(0.6))
                    .px(Measure::space(6.0))
                    .py(Measure::space(2.0))
                    .bg(t.card)
                    .rounded(t.radius)
                    .text_color(t.foreground)
                    .text_size(Measure::text(12.0))
                    .truncate()
                    .child(link),
            ),
            None => area,
        }
    }

    /// A popup's side in logical pixels.
    fn extent(side: i32) -> gpui::Pixels {
        px(f32::from(u16::try_from(side).unwrap_or(u16::MAX)))
    }

    fn crashed(tab: &Tab, t: &Tokens, cx: &mut Context<Self>) -> impl IntoElement {
        let id = tab.id;
        let notice = ScrollArea::down("crashed")
            .p(Measure::space(32.0))
            .gap(Measure::space(8.0))
            .child(Alert::new(t!("This page stopped working")).description(t!(
                "Its web process ended, so nothing on it runs. Reload to start it again."
            )))
            .child(
                div()
                    .flex()
                    .child(Button::new(t!("Reload")).id("reload").on_click(cx.listener(
                        move |this, _: &ClickEvent, _, _| this.send(Command::Reload(id)),
                    ))),
            );
        div()
            .absolute()
            .size_full()
            .flex()
            .bg(t.background)
            .child(notice)
    }
}

impl Render for BrowserWindow {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = Tokens::get(cx);
        let tab = self
            .state
            .active
            .and_then(|id| self.state.tabs.iter().find(|t| t.id == id))
            .cloned();
        self.input
            .borrow_mut()
            .show(tab.as_ref().map(|t| t.id), self.state.popup.is_some());
        let mut root = HanFonts::apply(div(), cx)
            .id("danube")
            .size_full()
            .flex()
            .flex_col()
            .bg(t.background)
            .text_color(t.foreground);
        // A loading page's only sign, a line along the top edge: the window
        // has no toolbar to put a spinner in.
        if let Some(loading) = tab.as_ref().filter(|t| t.loading) {
            let progress = gpui::Pixels::from(loading.progress).as_f32();
            root = root.child(div().flex_none().child(Progress::new(progress)));
        }
        if let Some(ask) = self.state.permissions.front() {
            root = root.child(self.permission_bar(ask, &t, cx));
        }
        if let Some(ask) = self.state.keys.front() {
            root = root.child(self.security_key_bar(ask, &t, cx));
        }
        root = root.child(self.page_area(tab.as_ref(), &t, cx));
        if let (Some(tab), Some(bar)) = (&tab, &self.find) {
            root = root.child(self.find_bar(bar, tab, &t, cx));
        }
        root.child(Toaster)
    }
}

impl gpui::Focusable for BrowserWindow {
    fn focus_handle(&self, _: &gpui::App) -> FocusHandle {
        self.focus.clone()
    }
}
