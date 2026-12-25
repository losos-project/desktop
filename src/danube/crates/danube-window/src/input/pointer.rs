//! The pointer over a page: its position, its buttons and its wheel, in the
//! page's own coordinates.

use gpui::{Bounds, Modifiers, MouseButton, Pixels, Point, ScrollDelta};

use super::{Input, Keys};

/// Where the pointer is relative to one view, and whether a button pressed
/// on it is still held, which keeps the view's input coming from outside it.
#[derive(Default)]
pub struct Pointer {
    inside: bool,
    dragging: bool,
}

impl Pointer {
    /// `at` in the view's `bounds`, in logical pixels from its top left.
    fn relative(bounds: Bounds<Pixels>, at: Point<Pixels>) -> (f64, f64) {
        (
            f64::from((at.x - bounds.origin.x).as_f32()),
            f64::from((at.y - bounds.origin.y).as_f32()),
        )
    }

    /// What the pointer moving to `at` means for a view drawn at `bounds`:
    /// its position while over it or dragging, one `Leave` as it goes.
    pub fn moved(&mut self, bounds: Bounds<Pixels>, at: Point<Pixels>) -> Vec<Input> {
        let over = bounds.contains(&at);
        if over || self.dragging {
            self.inside = true;
            let (x, y) = Self::relative(bounds, at);
            return vec![Input::Move { x, y }];
        }
        if std::mem::take(&mut self.inside) {
            return vec![Input::Leave];
        }
        Vec::new()
    }

    /// A button going down or up at `at`; `None` for one `WebKit` has no
    /// number for (the window handles the back and forward buttons) or a
    /// press that is not over the view.
    pub fn button(
        &mut self,
        bounds: Bounds<Pixels>,
        button: MouseButton,
        pressed: bool,
        at: Point<Pixels>,
        modifiers: Modifiers,
    ) -> Option<Vec<Input>> {
        let number = match button {
            MouseButton::Left => 1,
            MouseButton::Middle => 2,
            MouseButton::Right => 3,
            MouseButton::Navigate(_) => return None,
        };
        if pressed && !bounds.contains(&at) {
            return None;
        }
        if pressed {
            self.dragging = true;
        } else if !self.dragging {
            return None;
        } else {
            self.dragging = false;
        }
        let (x, y) = Self::relative(bounds, at);
        Some(vec![
            Keys::modifiers(modifiers),
            Input::Button {
                x,
                y,
                button: number,
                pressed,
            },
        ])
    }

    /// GPUI reports three lines for each click of a wheel; `WebKit` counts
    /// the clicks.
    const LINES_PER_CLICK: f64 = 3.0;

    /// The wheel turning by `delta`: smooth (a touchpad's pixels) or by
    /// lines.
    pub fn scrolled(delta: &ScrollDelta) -> Input {
        match delta {
            ScrollDelta::Pixels(p) => Input::Scroll {
                dx: f64::from(p.x.as_f32()),
                dy: f64::from(p.y.as_f32()),
                precise: true,
            },
            ScrollDelta::Lines(p) => Input::Scroll {
                dx: f64::from(p.x) / Self::LINES_PER_CLICK,
                dy: f64::from(p.y) / Self::LINES_PER_CLICK,
                precise: false,
            },
        }
    }

    /// A button pressed on the view is still held.
    pub fn is_dragging(&self) -> bool {
        self.dragging
    }
}

#[cfg(test)]
mod tests {
    use gpui::{point, px, size};

    use super::*;

    fn page() -> Bounds<Pixels> {
        Bounds::new(point(px(0.0), px(40.0)), size(px(800.0), px(600.0)))
    }

    #[test]
    fn positions_are_relative_to_the_page() {
        let mut pointer = Pointer::default();
        let click = pointer.button(
            page(),
            MouseButton::Left,
            true,
            point(px(10.0), px(50.0)),
            Modifiers::default(),
        );
        assert_eq!(
            click,
            Some(vec![
                Input::Modifiers(0),
                Input::Button {
                    x: 10.0,
                    y: 10.0,
                    button: 1,
                    pressed: true
                }
            ])
        );
    }

    #[test]
    fn a_press_outside_goes_nowhere_and_a_drag_leaves_the_page() {
        let mut pointer = Pointer::default();
        let outside = point(px(10.0), px(10.0));
        let none = Modifiers::default();
        assert!(pointer
            .button(page(), MouseButton::Left, true, outside, none)
            .is_none());
        assert!(pointer.moved(page(), outside).is_empty());
        pointer.button(
            page(),
            MouseButton::Left,
            true,
            point(px(10.0), px(50.0)),
            none,
        );
        assert!(pointer.is_dragging());
        // Held, the pointer is followed out of the page.
        assert_eq!(
            pointer.moved(page(), outside),
            vec![Input::Move { x: 10.0, y: -30.0 }]
        );
        pointer.button(page(), MouseButton::Left, false, outside, none);
        assert_eq!(pointer.moved(page(), outside), vec![Input::Leave]);
    }
}
