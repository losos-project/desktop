//! chrome.storage: reading and changing an area's items.

use serde_json::{json, Value};

use super::{done, fail, unavailable, value, Answer};
use crate::runtime::{Context, Reply, Runtime};

impl Runtime {
    /// chrome.storage. Each call names its area, then the keys or items.
    pub(super) fn storage_call(
        &mut self,
        ctx: &Context,
        method: &str,
        args: &Value,
        reply: Reply,
    ) -> Answer {
        let (ext, area) = (ctx.ext.as_str(), args[0].as_str().unwrap_or("local"));
        let changes = match method {
            "storage.get" => {
                let items = self.area(ext, area).read(&args[1]);
                return value(reply, Value::Object(items));
            }
            "storage.getBytesInUse" => {
                let size = self.area(ext, area).bytes(&args[1]);
                return value(reply, json!(size));
            }
            "storage.set" => {
                let Value::Object(items) = &args[1] else {
                    return fail(reply, "storage.set takes an object");
                };
                self.area(ext, area).set(items)
            }
            "storage.remove" => self.area(ext, area).remove(&args[1]),
            "storage.clear" => self.area(ext, area).clear(),
            _ => return unavailable(reply, method),
        };
        self.storage_changed(ext, area, changes);
        done(reply)
    }
}
