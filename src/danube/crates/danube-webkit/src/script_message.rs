//! Messages from the scripts in a page, and the answers to them.

use crate::ffi::{
    g_free, g_object_ref, g_object_unref, gboolean, gpointer, jsc_value_get_context,
    jsc_value_new_string, jsc_value_to_string, webkit_script_message_reply_ref,
    webkit_script_message_reply_return_error_message, webkit_script_message_reply_return_value,
    webkit_script_message_reply_unref,
    webkit_user_content_manager_register_script_message_handler_with_reply, JSCContext, JSCValue,
    WebKitScriptMessageReply, WebKitUserContentManager,
};

use super::cstrings::{world, world_ptr};
use super::object::{NonNull, PhantomData};
use super::{cstring, string, UserContentManager, FALSE};

/// The answer to a script message, kept until there is one.
pub struct Reply {
    /// WebKit's side of the promise `postMessage` returned.
    promise: NonNull<WebKitScriptMessageReply>,
    context: NonNull<JSCContext>,
    _thread: PhantomData<*mut ()>,
}

impl Reply {
    /// Resolves the page's promise with `json` (a string the page parses).
    pub fn value(self, json: &str) {
        let json = cstring(json);
        unsafe {
            let value = jsc_value_new_string(self.context.as_ptr(), json.as_ptr());
            webkit_script_message_reply_return_value(self.promise.as_ptr(), value);
            g_object_unref(value.cast());
        }
    }

    /// Rejects it with `message`.
    pub fn error(self, message: &str) {
        let message = cstring(message);
        unsafe {
            webkit_script_message_reply_return_error_message(
                self.promise.as_ptr(),
                message.as_ptr(),
            );
        }
    }
}

impl Drop for Reply {
    fn drop(&mut self) {
        unsafe {
            webkit_script_message_reply_unref(self.promise.as_ptr());
            g_object_unref(self.context.as_ptr().cast());
        }
    }
}

impl UserContentManager {
    /// `window.webkit.messageHandlers.<name>.postMessage(text)` in `world`
    /// (the page's own when `None`) calls `f` with the text and a
    /// [`Reply`] that settles the promise `postMessage` returned; `false`
    /// when the name is taken.
    pub fn register_message_handler<F: Fn(String, Reply) + 'static>(
        &self,
        name: &str,
        world_name: Option<&str>,
        f: F,
    ) -> bool {
        unsafe extern "C" fn trampoline<F: Fn(String, Reply)>(
            _: *mut WebKitUserContentManager,
            value: *mut JSCValue,
            reply: *mut WebKitScriptMessageReply,
            data: gpointer,
        ) -> gboolean {
            let text = unsafe {
                let s = jsc_value_to_string(value);
                let text = string(s).unwrap_or_default();
                g_free(s.cast());
                text
            };
            let context = unsafe { jsc_value_get_context(value) };
            let (Some(promise), Some(context)) = (NonNull::new(reply), NonNull::new(context))
            else {
                return FALSE;
            };
            unsafe {
                webkit_script_message_reply_ref(promise.as_ptr());
                g_object_ref(context.as_ptr().cast());
            }
            let reply = Reply {
                promise,
                context,
                _thread: PhantomData,
            };
            unsafe { (*(data as *const F))(text, reply) };
            1
        }
        // Connected before registering, as WebKit's documentation asks,
        // so no message can arrive unheard.
        self.connect(
            &format!("script-message-with-reply-received::{name}"),
            trampoline::<F> as *const (),
            f,
        );
        let name = cstring(name);
        let world_name = world(world_name);
        unsafe {
            webkit_user_content_manager_register_script_message_handler_with_reply(
                self.as_ptr(),
                name.as_ptr(),
                world_ptr(world_name.as_deref()),
            ) != FALSE
        }
    }
}
