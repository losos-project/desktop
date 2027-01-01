//! What is put into pages from outside them: scripts and style sheets, and
//! the manager that holds them with the content filters.

use crate::ffi::{
    g_object_ref, g_object_unref, webkit_user_content_manager_add_filter,
    webkit_user_content_manager_add_script, webkit_user_content_manager_add_style_sheet,
    webkit_user_content_manager_new, webkit_user_content_manager_remove_all_filters,
    webkit_user_content_manager_remove_script, webkit_user_content_manager_remove_style_sheet,
    webkit_user_script_new, webkit_user_script_new_for_world, webkit_user_script_ref,
    webkit_user_script_unref, webkit_user_style_sheet_new, webkit_user_style_sheet_new_for_world,
    webkit_user_style_sheet_ref, webkit_user_style_sheet_unref, WebKitUserContentInjectedFrames,
    WebKitUserContentManager, WebKitUserScript, WebKitUserStyleSheet,
    WEBKIT_USER_CONTENT_INJECT_ALL_FRAMES, WEBKIT_USER_CONTENT_INJECT_TOP_FRAME,
    WEBKIT_USER_SCRIPT_INJECT_AT_DOCUMENT_END, WEBKIT_USER_SCRIPT_INJECT_AT_DOCUMENT_START,
    WEBKIT_USER_STYLE_LEVEL_AUTHOR,
};

use super::cstrings::{world, StringList};
use super::object::{connect, counted, never_null, object, ManuallyDrop, NonNull, PhantomData};
use super::{cstring, Filter, WebKitThread};

object!(
    /// The scripts, style sheets and content filters injected into every
    /// view that shares it.
    UserContentManager(WebKitUserContentManager)
);

impl Default for UserContentManager {
    fn default() -> Self {
        Self::new()
    }
}

impl UserContentManager {
    #[must_use]
    pub fn new() -> Self {
        WebKitThread::check();
        never_null(unsafe { Self::owned(webkit_user_content_manager_new()) })
    }

    pub fn add_filter(&self, filter: &Filter) {
        unsafe { webkit_user_content_manager_add_filter(self.as_ptr(), filter.as_ptr()) }
    }

    pub fn remove_all_filters(&self) {
        unsafe { webkit_user_content_manager_remove_all_filters(self.as_ptr()) }
    }

    pub fn add_script(&self, script: &UserScript) {
        unsafe { webkit_user_content_manager_add_script(self.as_ptr(), script.as_ptr()) }
    }

    pub fn remove_script(&self, script: &UserScript) {
        unsafe { webkit_user_content_manager_remove_script(self.as_ptr(), script.as_ptr()) }
    }

    pub fn add_style_sheet(&self, sheet: &UserStyleSheet) {
        unsafe { webkit_user_content_manager_add_style_sheet(self.as_ptr(), sheet.as_ptr()) }
    }

    pub fn remove_style_sheet(&self, sheet: &UserStyleSheet) {
        unsafe { webkit_user_content_manager_remove_style_sheet(self.as_ptr(), sheet.as_ptr()) }
    }
}

/// Where a user script or style sheet goes: every frame or the top one.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Frames {
    All,
    Top,
}

impl Frames {
    fn raw(self) -> WebKitUserContentInjectedFrames {
        match self {
            Frames::All => WEBKIT_USER_CONTENT_INJECT_ALL_FRAMES,
            Frames::Top => WEBKIT_USER_CONTENT_INJECT_TOP_FRAME,
        }
    }
}

counted!(
    /// A script run in every page whose URL the lists allow.
    UserScript(
        WebKitUserScript,
        webkit_user_script_ref,
        webkit_user_script_unref
    )
);

impl UserScript {
    /// `source` run in `world` (the page's own when `None`) at document
    /// start or end, in the frames `frames` says, on the pages `allow`
    /// matches and `block` does not.
    #[must_use]
    pub fn new(
        source: &str,
        frames: Frames,
        at_start: bool,
        world_name: Option<&str>,
        allow: &[String],
        block: &[String],
    ) -> Self {
        WebKitThread::check();
        let source = cstring(source);
        let time = if at_start {
            WEBKIT_USER_SCRIPT_INJECT_AT_DOCUMENT_START
        } else {
            WEBKIT_USER_SCRIPT_INJECT_AT_DOCUMENT_END
        };
        let (allow, block) = (StringList::new(allow), StringList::new(block));
        // The `_for_world` constructor refuses NULL for the page's own
        // world; the plain one is that world.
        let script = match world(world_name) {
            Some(name) => unsafe {
                webkit_user_script_new_for_world(
                    source.as_ptr(),
                    frames.raw(),
                    time,
                    name.as_ptr(),
                    allow.as_ptr(),
                    block.as_ptr(),
                )
            },
            None => unsafe {
                webkit_user_script_new(
                    source.as_ptr(),
                    frames.raw(),
                    time,
                    allow.as_ptr(),
                    block.as_ptr(),
                )
            },
        };
        never_null(unsafe { Self::owned(script) })
    }
}

counted!(
    /// A style sheet applied to every page the lists allow.
    UserStyleSheet(
        WebKitUserStyleSheet,
        webkit_user_style_sheet_ref,
        webkit_user_style_sheet_unref
    )
);

impl UserStyleSheet {
    #[must_use]
    pub fn new(
        source: &str,
        frames: Frames,
        world_name: Option<&str>,
        allow: &[String],
        block: &[String],
    ) -> Self {
        WebKitThread::check();
        let source = cstring(source);
        let (allow, block) = (StringList::new(allow), StringList::new(block));
        // As the page's own styles, which an extension's are meant to
        // override and be overridden by.
        let level = WEBKIT_USER_STYLE_LEVEL_AUTHOR;
        let sheet = match world(world_name) {
            Some(name) => unsafe {
                webkit_user_style_sheet_new_for_world(
                    source.as_ptr(),
                    frames.raw(),
                    level,
                    name.as_ptr(),
                    allow.as_ptr(),
                    block.as_ptr(),
                )
            },
            None => unsafe {
                webkit_user_style_sheet_new(
                    source.as_ptr(),
                    frames.raw(),
                    level,
                    allow.as_ptr(),
                    block.as_ptr(),
                )
            },
        };
        never_null(unsafe { Self::owned(sheet) })
    }
}
