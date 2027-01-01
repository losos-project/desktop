//! The find bar along the bottom: the text to find, how many matches there
//! are, the next and previous, and closing it, which Escape also does.
//! Enter goes to the next match, Shift+Enter the previous.

use gpui::{
    div, AppContext as _, ClickEvent, Context, Entity, IntoElement, ParentElement, Styled,
    Subscription, Window,
};
use losos_words::t;
use mcsapi_components_gpui::{
    Button, ButtonSize, ButtonVariant, Input, Measure, ScrollArea, TextInput, Tokens,
};

use super::BrowserWindow;
use danube_shared::{Command, Tab, TabId};

/// What the find bar holds.
pub struct FindBar {
    pub input: Entity<TextInput>,
    /// What was last searched for, and in which tab.
    pub searched: Option<(TabId, String)>,
    /// That tab started loading a new document since: the search is run
    /// again once it has loaded.
    pub reloaded: bool,
    _edits: Subscription,
}

impl BrowserWindow {
    /// Opens the find bar, or puts the keyboard back in its field.
    pub fn open_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.find.is_none() {
            let input = cx.new(|cx| TextInput::new(cx).placeholder(t!("Find in page")));
            let edits = cx.observe(&input, |this, _, cx| this.sync_find(cx));
            self.find = Some(FindBar {
                input,
                searched: None,
                reloaded: false,
                _edits: edits,
            });
        }
        if let Some(bar) = &self.find {
            bar.input.update(cx, |input, cx| input.focus(window, cx));
        }
    }

    /// Closes the find bar, ending its search in the page.
    pub fn close_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some((id, _)) = self.find.take().and_then(|bar| bar.searched) {
            self.send(Command::Find(id, String::new()));
        }
        self.state.found = None;
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// A load began in `id`: if it is the searched tab, the search is run
    /// again once the page has loaded.
    pub fn find_reloaded(&mut self, id: TabId) {
        if let Some(bar) = &mut self.find {
            bar.reloaded |= bar.searched.as_ref().is_some_and(|(t, _)| *t == id);
        }
    }

    /// Searches for what the bar holds in the front tab: when the text or
    /// the tab changed, and again after a new document in the searched tab
    /// has loaded.
    pub fn sync_find(&mut self, cx: &mut Context<Self>) {
        let Some(tab) = self
            .state
            .active
            .and_then(|id| self.state.tabs.iter().find(|t| t.id == id))
        else {
            return;
        };
        let Some(bar) = &mut self.find else { return };
        let text = bar.input.read(cx).text().to_owned();
        let searched = (tab.id, text.clone());
        let held = bar.reloaded
            && tab.loading
            && bar.searched.as_ref().is_some_and(|(id, _)| *id == tab.id);
        if held || (!bar.reloaded && bar.searched.as_ref() == Some(&searched)) {
            return;
        }
        bar.reloaded = false;
        // A search left in another tab is ended there.
        let old = bar.searched.as_ref().filter(|(old, _)| *old != tab.id);
        let ended = old.map(|(old, _)| Command::Find(*old, String::new()));
        bar.searched = Some(searched);
        let id = tab.id;
        if let Some(ended) = ended {
            self.send(ended);
        }
        self.send(Command::Find(id, text));
    }

    /// The next match (`true`) or the one before, when the bar has text.
    pub fn find_again(&self, forward: bool, cx: &gpui::App) {
        let (Some(bar), Some(id)) = (&self.find, self.state.active) else {
            return;
        };
        if !bar.input.read(cx).text().is_empty() {
            self.send(Command::FindAgain(id, forward));
        }
    }

    /// How the last search went, for the bar's label.
    fn found_label(&self, tab: &Tab, empty: bool) -> String {
        match self.state.found {
            _ if empty => String::new(),
            Some((id, Some(1))) if id == tab.id => t!("1 match").into(),
            Some((id, Some(n))) if id == tab.id => t!("%{count} matches", count = n),
            Some((id, None)) if id == tab.id => t!("No matches").into(),
            _ => String::new(),
        }
    }

    /// `bar` drawn for `tab`.
    pub fn find_bar(
        &self,
        bar: &FindBar,
        tab: &Tab,
        t: &Tokens,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let empty = bar.input.read(cx).text().is_empty();
        let small = |id: &'static str, label: &'static str| {
            Button::new(label)
                .id(id)
                .variant(ButtonVariant::Outline)
                .size(ButtonSize::Sm)
        };
        let id = tab.id;
        ScrollArea::across("find-bar")
            .bar_outside(4.0)
            .items_center()
            .gap(Measure::space(8.0))
            .px(Measure::space(8.0))
            .py(Measure::space(6.0))
            .bg(t.background)
            .child(Input::new(&bar.input).width(240.0))
            .child(
                div()
                    .text_size(Measure::text(14.0))
                    .child(self.found_label(tab, empty)),
            )
            .child(small("find-previous", t!("Previous")).on_click(cx.listener(
                move |this, _: &ClickEvent, _, _| this.send(Command::FindAgain(id, false)),
            )))
            .child(small("find-next", t!("Next")).on_click(cx.listener(
                move |this, _: &ClickEvent, _, _| this.send(Command::FindAgain(id, true)),
            )))
            .child(
                Button::new(t!("Close"))
                    .id("find-close")
                    .variant(ButtonVariant::Ghost)
                    .size(ButtonSize::Sm)
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.close_find(window, cx);
                    })),
            )
    }
}
