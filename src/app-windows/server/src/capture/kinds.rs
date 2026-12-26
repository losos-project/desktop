//! Which windows are an app's own, which pop up over them, and which are
//! sheets.

use app_windows_protocol::WindowKind;

use super::list::Listed;

/// The smallest window that is an app's own, in points. macOS 15 puts a
/// small window of the app's over the corner of every window being
/// captured, and apps keep tiny helper windows of their own; neither is
/// anything a person would open.
pub(super) const SMALLEST: (f64, f64) = (60.0, 30.0);

/// The window a sheet hangs from, if `w` is one: an untitled window of the
/// same app wholly inside the frontmost of that app's windows behind it, and
/// centred across it. macOS centres every sheet on its window this way; a
/// document window that happens to lie inside another has a title, and one
/// without is rarely centred to the point.
pub(super) fn sheet_of(w: &Listed, behind: &[Listed]) -> Option<u32> {
    if !w.title.is_empty() {
        return None;
    }
    let under = behind.iter().find(|o| {
        o.pid == w.pid
            && kind_for_layer(o.layer) == Some(WindowKind::Normal)
            && o.width >= SMALLEST.0
            && o.height >= SMALLEST.1
    })?;
    let inside = w.x >= under.x
        && w.y >= under.y
        && w.x + w.width <= under.x + under.width
        && w.y + w.height <= under.y + under.height;
    let centred = ((w.x + w.width / 2.0) - (under.x + under.width / 2.0)).abs() <= 1.0;
    (inside && centred && (w.width, w.height) != (under.width, under.height)).then_some(under.id)
}

/// Whether the window server's layer is one of an app's own windows
/// (normal, floating, panels, utility windows) or what pops up over them
/// (menus, tooltips), as opposed to the Dock, menu bar and screen savers.
pub(super) fn kind_for_layer(layer: i64) -> Option<WindowKind> {
    match layer {
        0 => Some(WindowKind::Normal),
        1..=19 | 101 | 102 | 200 => Some(WindowKind::Popup),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn window(
        id: u32,
        pid: i32,
        (x, y, width, height): (f64, f64, f64, f64),
        title: &str,
    ) -> Listed {
        Listed {
            id,
            pid,
            layer: 0,
            x,
            y,
            width,
            height,
            title: title.into(),
        }
    }

    #[test]
    fn a_sheet_hangs_from_the_window_behind_it() {
        // Chess's Game Center sheet over its board, as macOS 15 lists them.
        let chess = window(40, 7, (0.0, 25.0, 872.0, 682.0), "Game 1");
        let sheet = window(51, 7, (187.0, 225.0, 498.0, 220.0), "");
        assert_eq!(sheet_of(&sheet, &[chess]), Some(40));
    }

    #[test]
    fn other_windows_are_not_sheets() {
        let big = || window(1, 7, (0.0, 0.0, 800.0, 600.0), "Untitled");
        // A titled document window inside another.
        let titled = window(2, 7, (250.0, 100.0, 300.0, 200.0), "Untitled 2");
        assert_eq!(sheet_of(&titled, &[big()]), None);
        // One off centre.
        let aside = window(3, 7, (10.0, 100.0, 300.0, 200.0), "");
        assert_eq!(sheet_of(&aside, &[big()]), None);
        // Another app's window behind.
        let other = window(4, 8, (250.0, 100.0, 300.0, 200.0), "");
        assert_eq!(sheet_of(&other, &[big()]), None);
        // Sticking out of the window behind.
        let wide = window(5, 7, (-100.0, 100.0, 1000.0, 200.0), "");
        assert_eq!(sheet_of(&wide, &[big()]), None);
    }
}
