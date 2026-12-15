//! Drawing the window.

use gpui::{
    div, px, ClickEvent, Context, FocusHandle, InteractiveElement, IntoElement, KeyDownEvent,
    KeyUpEvent, ModifiersChangedEvent, ParentElement, Render, Styled, Window,
};
use mcsapi_components_gpui::{Alert, Button, Progress, Toaster, Tokens};

use super::page::Draw;
use super::{BrowserWindow, PHONE};
use crate::shared::{Command, Tab};

impl BrowserWindow {
    /// A phone window is one whose short side is under 600 logical
    /// pixels; `WebKit` is told when that changes.
    fn sync_phone(&mut self, window: &Window) {
        let view = window.viewport_size();
        let phone = view.width.as_f32().min(view.height.as_f32()) < PHONE;
        if self.phone != Some(phone) {
            self.phone = Some(phone);
            self.send(Command::Phone(phone));
        }
    }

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
                    .px(px(6.0))
                    .py(px(2.0))
                    .bg(t.card)
                    .rounded(t.radius)
                    .text_color(t.foreground)
                    .text_size(px(12.0))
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
        div()
            .absolute()
            .size_full()
            .p(px(32.0))
            .flex()
            .flex_col()
            .gap(px(8.0))
            .bg(t.background)
            .child(Alert::new("This page stopped working").description(
                "Its web process ended, so nothing on it runs. Reload to start it again.",
            ))
            .child(
                div()
                    .flex()
                    .child(Button::new("Reload").id("reload").on_click(cx.listener(
                        move |this, _: &ClickEvent, _, _| this.send(Command::Reload(id)),
                    ))),
            )
    }
}

impl Render for BrowserWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = Tokens::get(cx);
        self.sync_phone(window);
        let tab = self
            .state
            .active
            .and_then(|id| self.state.tabs.iter().find(|t| t.id == id))
            .cloned();
        self.input
            .borrow_mut()
            .show(tab.as_ref().map(|t| t.id), self.state.popup.is_some());
        let mut root = div()
            .id("danube")
            .size_full()
            .flex()
            .flex_col()
            .bg(t.background)
            .text_color(t.foreground);
        // A loading page's only sign, a line along the top edge: the window
        // has no toolbar to put a spinner in.
        if let Some(loading) = tab.as_ref().filter(|t| t.loading) {
            root = root.child(
                div()
                    .flex_none()
                    .child(Progress::new(loading.progress as f32)),
            );
        }
        if let Some(ask) = self.state.permissions.front() {
            root = root.child(self.permission_bar(ask, &t, cx));
        }
        if let Some(ask) = self.state.keys.front() {
            root = root.child(self.security_key_bar(ask, &t, cx));
        }
        root = root.child(self.page_area(tab.as_ref(), &t, cx));
        if let (Some(tab), true) = (&tab, self.find.is_some()) {
            root = root.child(self.find_bar(tab, &t, cx));
        }
        root.child(Toaster)
    }
}

impl gpui::Focusable for BrowserWindow {
    fn focus_handle(&self, _: &gpui::App) -> FocusHandle {
        self.focus.clone()
    }
}
