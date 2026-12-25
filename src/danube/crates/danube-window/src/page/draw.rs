//! The elements that draw a frame: the page area, and the popup over it.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use gpui::{
    canvas, fill, Bounds, Corners, CursorStyle, FocusHandle, Hitbox, HitboxBehavior, Hsla,
    IntoElement, Pixels, RenderImage, Styled, Window,
};

use super::listeners::Listeners;
use super::PageInput;

/// The elements that draw a frame and take the input over it.
pub struct Draw;

impl Draw {
    /// Paints `image` over `bounds` on white, as a page is before it has
    /// drawn anything.
    fn picture(window: &mut Window, bounds: Bounds<Pixels>, image: Option<&Arc<RenderImage>>) {
        window.paint_quad(fill(bounds, gpui::white()));
        if let Some(image) = image {
            // A frame that cannot be drawn leaves the white page; the next
            // one is as good.
            let _ = window.paint_image(bounds, bounds, Corners::default(), image.clone(), 0, false);
        }
    }

    /// The page area drawing `image`, with the pointer listened for on the
    /// whole window so that a drag that leaves the page is followed. A
    /// `link` under the pointer makes it a pointing hand.
    pub fn page(
        input: &Rc<RefCell<PageInput>>,
        image: Option<Arc<RenderImage>>,
        link: bool,
        focus: &FocusHandle,
    ) -> impl IntoElement {
        let (layout, input, focus) = (input.clone(), input.clone(), focus.clone());
        canvas(
            move |bounds, window, _| {
                layout.borrow_mut().layout(bounds, window.scale_factor());
                window.insert_hitbox(bounds, HitboxBehavior::Normal)
            },
            move |bounds, hitbox: Hitbox, window, _| {
                Self::picture(window, bounds, image.as_ref());
                if link {
                    window.set_cursor_style(CursorStyle::PointingHand, &hitbox);
                }
                Listeners::register(window, &input, &hitbox, &focus);
            },
        )
        .absolute()
        .size_full()
    }

    /// The popup's frame, edged with `border`; its place is told to `input`.
    pub fn popup(
        input: &Rc<RefCell<PageInput>>,
        image: Option<Arc<RenderImage>>,
        border: Hsla,
    ) -> impl IntoElement {
        let input = input.clone();
        canvas(
            move |bounds, _, _| input.borrow_mut().layout_popup(bounds),
            move |bounds, (), window, _| {
                Self::picture(window, bounds, image.as_ref());
                window.paint_quad(gpui::outline(bounds, border, gpui::BorderStyle::Solid));
            },
        )
        .absolute()
        .size_full()
    }
}
