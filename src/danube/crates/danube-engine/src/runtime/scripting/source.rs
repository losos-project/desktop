//! The code an injection runs, read from what the extension asked for.

use serde_json::Value;

use super::Loaded;
use danube_extensions::store;

impl Loaded {
    /// One of the extension's files, as text.
    pub(super) fn text(&self, file: &str) -> Result<String, String> {
        let path = store::contained(&self.dir, file);
        path.and_then(|path| std::fs::read_to_string(path).ok())
            .ok_or_else(|| format!("Could not load file: '{file}'."))
    }

    /// The code `injection` runs: its files, its function or its own text.
    pub(super) fn source(&self, injection: &Value) -> Result<String, String> {
        if let Some(files) = injection["files"].as_array() {
            let mut source = String::new();
            for file in files.iter().filter_map(Value::as_str) {
                let name = format!("\n//# sourceURL=chrome-extension://{}/{file}\n", self.id);
                source.extend([self.text(file)?, name]);
            }
            return Ok(source);
        }
        if let Some(func) = injection["func"].as_str() {
            let args: Vec<String> = injection["args"]
                .as_array()
                .into_iter()
                .flatten()
                .map(Value::to_string)
                .collect();
            return Ok(format!("({func})({})", args.join(",")));
        }
        Ok(injection["code"].as_str().unwrap_or_default().to_owned())
    }
}
