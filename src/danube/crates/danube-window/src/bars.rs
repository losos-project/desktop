//! The bars over the page: a site's permission request, and a security
//! key's touch or PIN.

use gpui::{ClickEvent, Context, IntoElement, ParentElement, Styled};
use losos_words::t;
use mcsapi_components_gpui::{
    Alert, Button, ButtonSize, ButtonVariant, Input, Measure, ScrollArea, Switch, Tokens,
};

use super::BrowserWindow;
use danube_shared::{Command, KeyAsk, PermissionAsk, Pin};
use danube_webauthn::Status;

/// A button's click handler.
type Click = Box<dyn Fn(&ClickEvent, &mut gpui::Window, &mut gpui::App)>;

/// The parts of a request's bar. What the window is too small for scrolls.
struct Bar;

impl Bar {
    fn frame(id: &'static str, t: &Tokens) -> ScrollArea {
        ScrollArea::down(id)
            .hug()
            .gap(Measure::space(8.0))
            .px(Measure::space(8.0))
            .py(Measure::space(6.0))
            .bg(t.background)
    }

    fn row(id: &'static str) -> ScrollArea {
        ScrollArea::across(id)
            .bar_outside(10.0)
            .items_center()
            .gap(Measure::space(8.0))
    }

    /// The asking host, or "This page" for one that has none.
    fn host(host: &str) -> &str {
        if host.is_empty() {
            t!("This page")
        } else {
            host
        }
    }
}

impl BrowserWindow {
    /// The prompt for the oldest pending permission request.
    pub fn permission_bar(
        &self,
        ask: &PermissionAsk,
        t: &Tokens,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let host = Bar::host(&ask.host);
        let alert = Alert::new(ask.kind.asked_by(host)).description(t!(
            "Nothing is shared unless you allow it. A remembered answer is kept in ~/.config/danube/permissions."
        ));
        let id = ask.id;
        let remember = cx.entity().downgrade();
        Bar::frame("permission", t).child(alert).child(
            Bar::row("permission-answers")
                .text_size(Measure::text(14.0))
                .child(
                    Button::new(t!("Allow"))
                        .id("allow")
                        .size(ButtonSize::Sm)
                        .on_click(Self::answer(id, true, cx)),
                )
                .child(
                    Button::new(t!("Deny"))
                        .id("deny")
                        .variant(ButtonVariant::Outline)
                        .size(ButtonSize::Sm)
                        .on_click(Self::answer(id, false, cx)),
                )
                .child(
                    Switch::new("remember", self.remember)
                        .label(t!("Remember for this site"))
                        .on_change(move |on, _, cx| {
                            let _ = remember.update(cx, |this, cx| {
                                this.remember = *on;
                                cx.notify();
                            });
                        }),
                ),
        )
    }

    /// What a click on Allow (`allow`) or Deny does to request `id`.
    fn answer(id: u64, allow: bool, cx: &Context<Self>) -> Click {
        Box::new(cx.listener(move |this, _: &ClickEvent, _, _| {
            this.send(Command::Permission {
                id,
                allow,
                remember: this.remember,
            });
        }))
    }

    /// The bar for the oldest security key request: touch the key, or type
    /// its PIN when it asks for one.
    pub fn security_key_bar(
        &self,
        ask: &KeyAsk,
        t: &Tokens,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let title = ask.op.asked_by(Bar::host(&ask.host));
        let (alert, pin) = match ask.status {
            Status::Touch => (
                Alert::new(title).description(
                    t!("Touch your security key. With more than one plugged in, touch the one you mean."),
                ),
                false,
            ),
            Status::Pin { retries, wrong } => {
                let mut said = if wrong {
                    t!("That PIN was wrong.").to_owned()
                } else {
                    t!("Type your security key's PIN.").to_owned()
                };
                let left = match retries {
                    Some(1) => t!("One try is left before the key locks.").to_owned(),
                    Some(count) => t!("%{count} tries are left.", count),
                    None => String::new(),
                };
                if !left.is_empty() {
                    said = format!("{said} {left}");
                }
                (Alert::new(title).description(said), true)
            }
        };
        let id = ask.id;
        let mut row = Bar::row("security-key-answers");
        if pin {
            row = row.child(Input::new(&self.key_pin).width(160.0)).child(
                Button::new(t!("Unlock"))
                    .id("unlock")
                    .size(ButtonSize::Sm)
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.submit_pin(cx))),
            );
        }
        let cancel = Button::new(t!("Cancel"))
            .id("cancel")
            .variant(ButtonVariant::Outline)
            .size(ButtonSize::Sm)
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.key_pin.update(cx, |pin, cx| pin.set_text("", cx));
                this.send(Command::KeyCancel(id));
            }));
        Bar::frame("security-key", t)
            .child(alert)
            .child(row.child(cancel))
    }

    /// Sends the PIN typed so far to the key asking, and forgets it.
    pub fn submit_pin(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.state.keys.front().map(|ask| ask.id) else {
            return;
        };
        let typed = self.key_pin.read(cx).text().to_owned();
        if typed.is_empty() {
            return;
        }
        self.key_pin.update(cx, |pin, cx| pin.set_text("", cx));
        self.send(Command::KeyPin(id, Pin(typed)));
    }
}
