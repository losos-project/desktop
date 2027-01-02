//! The application this process is to GLib, whose name WebKit gives each of
//! its web processes.

use crate::ffi::{
    g_application_new, g_application_set_default, g_object_ref, g_object_unref, GApplication,
    G_APPLICATION_NON_UNIQUE,
};

use super::object::{connect, never_null, object, ManuallyDrop, NonNull, PhantomData};
use super::{cstring, WebKitThread};

object!(
    /// An application, GLib's default one for as long as it is held.
    Application(GApplication)
);

impl Application {
    /// Names this process `id` before the first web process starts. Without
    /// a name WebKit makes one up, which Flatpak refuses: a sandbox inside
    /// an app's may only take names that begin with the app's.
    #[must_use]
    pub fn named(id: &str) -> Self {
        WebKitThread::check();
        let id = cstring(id);
        let application = never_null(unsafe {
            Self::owned(g_application_new(id.as_ptr(), G_APPLICATION_NON_UNIQUE))
        });
        unsafe { g_application_set_default(application.as_ptr()) };
        application
    }
}
