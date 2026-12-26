//! Steps that wait for a window's menus, and pick from them.

use app_windows_protocol::{ActivateMenu, Menu, MenuEntry, Message, WindowRef};

use crate::record::arguments::trailing_seconds;
use crate::record::world::World;
use crate::record::Run;

impl Run {
    pub(super) fn expect_menus(&mut self, rest: &str) -> Result<(), String> {
        let window = self.current()?.window;
        let (title, wait) = trailing_seconds(rest);
        self.world.menus.remove(&window);
        self.link.send(Message::Focus(WindowRef { window }));
        let has = |w: &World| {
            w.menus
                .get(&window)
                .is_some_and(|m| m.iter().any(|m| m.title == title))
        };
        if !self.pump(wait, has) {
            let titles: Vec<String> = self
                .world
                .menus
                .get(&window)
                .into_iter()
                .flatten()
                .map(|m| m.title.clone())
                .collect();
            return Err(format!("no {title} menu; menus: {titles:?}"));
        }
        let menus = &self.world.menus[&window];
        let json = serde_json::to_string_pretty(menus).unwrap();
        std::fs::write(self.out.join("menus.json"), json).map_err(|e| e.to_string())?;
        eprintln!(
            "          menus: {}",
            menus
                .iter()
                .map(|m| m.title.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        );
        Ok(())
    }

    pub(super) fn pick(&self, rest: &str) -> Result<(), String> {
        let window = self.current()?.window;
        let path: Vec<&str> = rest.split('>').map(str::trim).collect();
        let menus = self
            .world
            .menus
            .get(&window)
            .ok_or("no menus yet: `expect-menus` first")?;
        let item = find_item(menus, &path).ok_or_else(|| format!("no item {rest}"))?;
        self.link
            .send(Message::ActivateMenu(ActivateMenu { window, item }));
        Ok(())
    }
}

fn find_item(menus: &[Menu], path: &[&str]) -> Option<String> {
    let (first, rest) = path.split_first()?;
    let menu = menus.iter().find(|m| m.title == *first)?;
    let mut entries = &menu.entries;
    for (i, label) in rest.iter().enumerate() {
        let last = i + 1 == rest.len();
        let found = entries.iter().find(|e| match e {
            MenuEntry::Item { label: l, .. } | MenuEntry::Submenu { label: l, .. } => l == label,
            MenuEntry::Separator => false,
        })?;
        match found {
            MenuEntry::Item { id, .. } if last => return Some(id.clone()),
            MenuEntry::Submenu { entries: inner, .. } if !last => entries = inner,
            _ => return None,
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_items_by_label() {
        let menus = vec![Menu {
            title: "Format".into(),
            entries: vec![
                MenuEntry::Submenu {
                    label: "Font".into(),
                    entries: vec![MenuEntry::Item {
                        id: "2/0/1".into(),
                        label: "Bold".into(),
                        shortcut: None,
                        enabled: true,
                    }],
                },
                MenuEntry::Separator,
            ],
        }];
        assert_eq!(
            find_item(&menus, &["Format", "Font", "Bold"]),
            Some("2/0/1".into())
        );
        assert_eq!(find_item(&menus, &["Format", "Font"]), None);
        assert_eq!(find_item(&menus, &["Edit", "Copy"]), None);
    }
}
