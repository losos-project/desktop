//! The window-wide mouse listeners that feed a [`PageInput`].

use std::cell::RefCell;
use std::rc::Rc;

use gpui::{
    DispatchPhase, FocusHandle, Hitbox, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    ScrollWheelEvent, Window,
};

use super::PageInput;

/// Registers the listeners while the page area paints.
pub struct Listeners;

impl Listeners {
    pub fn register(
        window: &mut Window,
        input: &Rc<RefCell<PageInput>>,
        hitbox: &Hitbox,
        focus: &FocusHandle,
    ) {
        let (moves, scrolls) = (input.clone(), input.clone());
        window.on_mouse_event(move |e: &MouseMoveEvent, phase, window, _| {
            if phase == DispatchPhase::Bubble && moves.borrow_mut().moved(e.position) {
                window.refresh();
            }
        });
        window.on_mouse_event({
            let (input, hitbox, focus) = (input.clone(), hitbox.clone(), focus.clone());
            move |e: &MouseDownEvent, phase, window, cx| {
                if phase != DispatchPhase::Bubble {
                    return;
                }
                let hovered = hitbox.is_hovered(window);
                let args = (e.button, true, e.position, e.modifiers);
                if input.borrow_mut().button(args, hovered) {
                    window.focus(&focus, cx);
                }
            }
        });
        window.on_mouse_event({
            let input = input.clone();
            move |e: &MouseUpEvent, phase, _, _| {
                if phase == DispatchPhase::Bubble {
                    let args = (e.button, false, e.position, e.modifiers);
                    input.borrow_mut().button(args, true);
                }
            }
        });
        window.on_mouse_event(move |e: &ScrollWheelEvent, phase, _, _| {
            if phase == DispatchPhase::Bubble {
                scrolls.borrow_mut().scrolled(e);
            }
        });
    }
}
