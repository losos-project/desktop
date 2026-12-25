//! The palette's Tabs and Extensions headings: the data derisk's browser
//! plugin shows, and what is picked there.

use serde_json::{json, Value};

use danube_shared::{Command, ExtCommand, ExtensionInfo, Tab, TabId};

/// What the palette's browser plugin gets: the tabs and the extensions
/// as derisk's `register_palette` schema has them.
pub fn palette_data(tabs: &[Tab], active: Option<TabId>, extensions: &[ExtensionInfo]) -> Value {
    let tabs: Vec<Value> = tabs
        .iter()
        .map(|t| {
            json!({
                "id": t.id.to_string(),
                "title": t.title,
                "url": t.uri,
                "active": Some(t.id) == active,
            })
        })
        .collect();
    let extensions: Vec<Value> = extensions
        .iter()
        .map(|x| json!({"id": x.id, "name": x.name, "enabled": x.enabled, "options": x.options}))
        .collect();
    json!({"tabs": tabs, "extensions": extensions})
}

/// The command for what was picked under the palette's Tabs and
/// Extensions headings; `None` for one Danube does not know.
pub fn palette_command(command: &Value) -> Option<Command> {
    let id = || command["id"].as_str()?.parse::<TabId>().ok();
    let ext = || command["id"].as_str().map(str::to_owned);
    Some(match command["op"].as_str()? {
        "activate_tab" => Command::Activate(id()?),
        "close_tab" => Command::Close(id()?),
        "enable_extension" => Command::Extensions(ExtCommand::Enable(ext()?, true)),
        "disable_extension" => Command::Extensions(ExtCommand::Enable(ext()?, false)),
        "extension_options" => Command::Extensions(ExtCommand::Options(ext()?)),
        "new_tab" => Command::NewTab {
            uri: None,
            activate: true,
        },
        // derisk has already made an http(s) URL of the typed text (https://
        // for a bare host, http:// for localhost); a search is derisk's own.
        "open" => Command::NewTab {
            uri: Some(command["url"].as_str()?.to_owned()),
            activate: true,
        },
        _ => return None,
    })
}

/// The request that shows derisk's command palette.
pub(super) fn show_palette() -> Value {
    json!({"method": "dispatch", "actions": [{"action": "palette", "visible": true}]})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn palette_data_and_commands() {
        let tabs = vec![
            Tab {
                id: 4,
                title: "Example".into(),
                uri: "https://example.com/".into(),
                ..Tab::default()
            },
            Tab {
                id: 7,
                ..Tab::default()
            },
        ];
        let data = palette_data(&tabs, Some(7), &[]);
        assert_eq!(
            data,
            json!({
                "tabs": [
                    {"id": "4", "title": "Example", "url": "https://example.com/", "active": false},
                    {"id": "7", "title": "", "url": "", "active": true},
                ],
                "extensions": [],
            })
        );
        assert!(matches!(
            palette_command(&json!({"op": "activate_tab", "id": "4"})),
            Some(Command::Activate(4))
        ));
        assert!(matches!(
            palette_command(&json!({"op": "close_tab", "id": "7"})),
            Some(Command::Close(7))
        ));
        assert!(matches!(
            palette_command(&json!({"op": "new_tab"})),
            Some(Command::NewTab {
                uri: None,
                activate: true
            })
        ));
        assert!(matches!(
            palette_command(&json!({"op": "open", "url": "https://example.org/"})),
            Some(Command::NewTab { uri: Some(url), activate: true }) if url == "https://example.org/"
        ));
        assert!(palette_command(&json!({"op": "activate_tab", "id": "x"})).is_none());
        assert!(palette_command(&json!({"op": "open"})).is_none());
        assert!(matches!(
            palette_command(&json!({"op": "enable_extension", "id": "bitwarden"})),
            Some(Command::Extensions(ExtCommand::Enable(id, true))) if id == "bitwarden"
        ));
        assert!(matches!(
            palette_command(&json!({"op": "extension_options", "id": "bitwarden"})),
            Some(Command::Extensions(ExtCommand::Options(id))) if id == "bitwarden"
        ));
    }
}
