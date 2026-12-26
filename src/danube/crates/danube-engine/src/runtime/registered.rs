//! The content scripts an extension registers while it runs
//! (chrome.scripting.registerContentScripts), which go into every page they
//! match from then on, as the manifest's do.

use serde_json::{json, Value};

use super::{manifest, Access, Loaded, Runtime};

impl Runtime {
    /// chrome.scripting.registerContentScripts, or with `update` its
    /// updateContentScripts, which changes only what `list` names of a script.
    /// All of them, or none when one is for a page the extension may not reach.
    pub(super) fn register_content_scripts(
        &mut self,
        ext: &str,
        list: &[Value],
        update: bool,
    ) -> Result<(), String> {
        let loaded = self.loaded(ext).ok_or("no such extension")?;
        let access = self.access(ext).ok_or("no such extension")?;
        let specs: Vec<Value> = list
            .iter()
            .map(|spec| {
                if update {
                    loaded.updated(spec)
                } else {
                    spec.clone()
                }
            })
            .collect();
        if !specs
            .iter()
            .all(|spec| access.covers(&manifest::strings(&spec["matches"])))
        {
            return Err(Access::REFUSED.into());
        }
        for spec in specs {
            self.register_content_script(ext, spec);
        }
        Ok(())
    }

    fn register_content_script(&mut self, ext: &str, spec: Value) {
        let Some(id) = spec["id"].as_str().map(str::to_owned) else {
            return;
        };
        self.unregister_content_script(ext, &id);
        let cs = manifest::ContentScript {
            matches: manifest::strings(&spec["matches"]),
            exclude_matches: manifest::strings(&spec["excludeMatches"]),
            js: manifest::strings(&spec["js"]),
            css: manifest::strings(&spec["css"]),
            at_start: spec["runAt"].as_str() == Some("document_start"),
            all_frames: spec["allFrames"].as_bool().unwrap_or(false),
        };
        let main_world = spec["world"].as_str() == Some("MAIN");
        let Some(loaded) = self.loaded(ext) else {
            return;
        };
        let (scripts, sheets) = Self::content_script(loaded, &cs, Some(main_world));
        self.add_everywhere(&scripts, &sheets);
        if let Some(loaded) = self.loaded_mut(ext) {
            loaded.registered.insert(id, (spec, scripts, sheets));
        }
    }

    pub(super) fn unregister_content_script(&mut self, ext: &str, id: &str) {
        let Some(loaded) = self.loaded_mut(ext) else {
            return;
        };
        if let Some((_, scripts, sheets)) = loaded.registered.remove(id) {
            self.remove_everywhere(&scripts, &sheets);
        }
    }
}

impl Loaded {
    /// `spec` over the registered script of its id.
    fn updated(&self, spec: &Value) -> Value {
        let old = spec["id"].as_str().and_then(|id| self.registered.get(id));
        let mut merged = old.map_or_else(|| json!({}), |(old, _, _)| old.clone());
        if let (Value::Object(merged), Value::Object(new)) = (&mut merged, spec) {
            merged.extend(new.clone());
        }
        merged
    }
}
