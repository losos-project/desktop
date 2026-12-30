//! `AppKit`: an app's icon as a PNG, and the clipboard's text.

use objc2::AllocAnyThread;
use objc2_app_kit::{
    NSBitmapImageFileType, NSBitmapImageRep, NSPasteboard, NSPasteboardTypeString, NSWorkspace,
};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_foundation::{NSDictionary, NSString};

/// The icons the Finder shows.
pub struct Icon;

impl Icon {
    /// The icon of the file at `path`, as a PNG that is
    /// `side` pixels wide and high.
    #[must_use]
    pub fn png(path: &str, side: f64) -> Option<Vec<u8>> {
        let image = NSWorkspace::sharedWorkspace().iconForFile(&NSString::from_str(path));
        let mut rect = CGRect {
            origin: CGPoint { x: 0.0, y: 0.0 },
            size: CGSize {
                width: side,
                height: side,
            },
        };
        // SAFETY: the rectangle is valid during the call, and there are neither
        // a context nor hints.
        let image =
            unsafe { image.CGImageForProposedRect_context_hints(&raw mut rect, None, None) }?;
        let image = NSBitmapImageRep::initWithCGImage(NSBitmapImageRep::alloc(), &image);
        // SAFETY: an empty dictionary has no value of a wrong type.
        let png = unsafe {
            image.representationUsingType_properties(
                NSBitmapImageFileType::PNG,
                &NSDictionary::new(),
            )
        }?;
        Some(png.to_vec())
    }
}

/// The clipboard every app shares.
pub struct Clipboard;

impl Clipboard {
    /// The clipboard's text and its change count, which goes up with every
    /// change anyone makes.
    #[must_use]
    pub fn read() -> (isize, Option<String>) {
        let board = NSPasteboard::generalPasteboard();
        // SAFETY: AppKit sets the type's name before anything can run.
        let text = board.stringForType(unsafe { NSPasteboardTypeString });
        (board.changeCount(), text.map(|text| text.to_string()))
    }

    /// Puts `text` on the clipboard, instead of what was there.
    pub fn write(text: &str) {
        let board = NSPasteboard::generalPasteboard();
        board.clearContents();
        // SAFETY: as above.
        board.setString_forType(&NSString::from_str(text), unsafe { NSPasteboardTypeString });
    }
}
