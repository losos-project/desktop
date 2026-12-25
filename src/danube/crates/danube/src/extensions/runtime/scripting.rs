//! chrome.scripting, and Manifest V2's tabs.executeScript and insertCSS:
//! running an extension's code in a page that is open.

use std::cell::RefCell;
use std::rc::Rc;

use serde_json::{json, Value};
use tracing::debug;

use super::frames::Frames;
use super::{Access, Context, Engine, Kind, Loaded, Reply, Runtime, WebView};
use crate::extensions::store;

/// A script ready to run.
struct Injection {
    page: WebView,
    source: String,
    /// The extension's world and the api.js it starts with; `None` for the
    /// page's own world.
    world: Option<(String, String)>,
    frames: Frames,
}

impl Runtime {
    pub(super) fn execute_script(&mut self, e: &Engine, ctx: &Context, injection: &Value, reply: Reply) {
        match self.injection(e, ctx, injection) {
            Ok(injection) => self.inject(injection, reply),
            Err(error) => reply.error(&error),
        }
    }

    pub(super) fn insert_css(&mut self, e: &Engine, ctx: &Context, injection: &Value, reply: Reply) {
        let mut css = injection["css"].as_str().unwrap_or_default().to_owned();
        let Some(loaded) = self.loaded(&ctx.ext) else { return reply.error("no such extension") };
        for file in injection["files"].as_array().into_iter().flatten().filter_map(Value::as_str) {
            match loaded.text(file) {
                Ok(text) => css.extend([text.as_str(), "\n"]),
                Err(error) => return reply.error(&error),
            }
        }
        let script = format!(
            "(function(){{var s=document.createElement('style');s.textContent={};(document.head||document.documentElement).appendChild(s);}})()",
            json!(css)
        );
        self.execute_script(e, ctx, &json!({"target": injection["target"], "code": script}), reply);
    }

    /// What `injection` asks for, once the extension may have it.
    fn injection(&self, e: &Engine, ctx: &Context, injection: &Value) -> Result<Injection, String> {
        let target = &injection["target"];
        let tab = target["tabId"].as_u64().or(ctx.tab).ok_or("executeScript needs a tab id")?;
        let entry = e.tabs.iter().find(|t| t.id == tab).ok_or_else(|| format!("No tab with id: {tab}."))?;
        let loaded = self.loaded(&ctx.ext).ok_or("no such extension")?;
        let access = self.access(&ctx.ext).ok_or("no such extension")?;
        // The page that runs, which the tab may be about to leave.
        let address = entry.committed.address(&entry.page.uri());
        if !address.is_some_and(|url| access.reaches(tab, &url)) {
            return Err(Access::REFUSED.into());
        }
        let main_world = injection["world"].as_str() == Some("MAIN");
        let scripts = self.contexts.values().filter(|c| c.ext == ctx.ext && c.tab == Some(tab) && c.kind == Kind::Content);
        let frames = Frames::named(target, scripts, |url| access.reaches(tab, url)).ok_or(Access::REFUSED)?;
        Ok(Injection {
            page: entry.page.clone(),
            source: loaded.source(injection)?,
            world: (!main_world).then(|| (loaded.world.clone(), self.api_source(loaded, Kind::Content))),
            frames: frames.in_world(main_world),
        })
    }

    fn inject(&mut self, injection: Injection, reply: Reply) {
        let Injection { page, source, world, frames: Frames(frames) } = injection;
        let gather = Rc::new(RefCell::new(Gather { results: Vec::new(), left: frames.len(), reply: Some(reply) }));
        for (frame_id, token) in frames {
            let gather = gather.clone();
            let finish = move |result: Result<Value, String>| {
                let value = result.unwrap_or_else(|error| {
                    debug!(error, frame_id, "executeScript failed in a frame");
                    Value::Null
                });
                gather.borrow_mut().add(json!({"frameId": frame_id, "result": value, "documentId": ""}));
            };
            match token {
                // The extension's world is already in that frame: it runs
                // the code itself, and awaits what it returns.
                Some(token) => self.deliver(
                    &token,
                    json!({"t": "exec", "code": source}),
                    Some(Box::new(move |_, _, result| finish(result.map(|v| v["value"].clone())))),
                ),
                // The main frame through WebKit, with chrome.* first where
                // the extension's world has not run yet.
                None if frame_id == 0 => page.evaluate(
                    &world.as_ref().map_or_else(|| source.clone(), |(_, api)| format!("{api}\n{source}")),
                    world.as_ref().map(|(name, _)| name.as_str()),
                    Some(Box::new(move |result| finish(result.map(|json| serde_json::from_str(&json).unwrap_or(Value::Null))))),
                ),
                None => finish(Err("the extension's world has not reached that frame".into())),
            }
        }
    }
}

impl Loaded {
    /// One of the extension's files, as text.
    fn text(&self, file: &str) -> Result<String, String> {
        let path = store::contained(&self.dir, file);
        path.and_then(|path| std::fs::read_to_string(path).ok()).ok_or_else(|| format!("Could not load file: '{file}'."))
    }

    /// The code `injection` runs: its files, its function or its own text.
    fn source(&self, injection: &Value) -> Result<String, String> {
        if let Some(files) = injection["files"].as_array() {
            let mut source = String::new();
            for file in files.iter().filter_map(Value::as_str) {
                let name = format!("\n//# sourceURL=chrome-extension://{}/{file}\n", self.id);
                source.extend([self.text(file)?, name]);
            }
            return Ok(source);
        }
        if let Some(func) = injection["func"].as_str() {
            let args: Vec<String> = injection["args"].as_array().into_iter().flatten().map(Value::to_string).collect();
            return Ok(format!("({func})({})", args.join(",")));
        }
        Ok(injection["code"].as_str().unwrap_or_default().to_owned())
    }
}

/// executeScript's results, one per frame, answered once all are in.
struct Gather {
    results: Vec<Value>,
    left: usize,
    reply: Option<Reply>,
}

impl Gather {
    fn add(&mut self, result: Value) {
        self.results.push(result);
        self.left = self.left.saturating_sub(1);
        if self.left == 0 {
            if let Some(reply) = self.reply.take() {
                reply.value(&Value::Array(std::mem::take(&mut self.results)).to_string());
            }
        }
    }
}
