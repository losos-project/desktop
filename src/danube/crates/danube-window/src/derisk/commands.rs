//! What a picked menu item asks WebKit to do.

use super::PREFIX;
use danube_shared::{Command, ExtCommand, ExtensionInfo, Tab, TabId};

/// The tab after (or before) `tab` in the strip's order, wrapping round;
/// `None` when it is the only one or unknown.
#[must_use]
pub fn neighbour(tabs: &[Tab], tab: TabId, forward: bool) -> Option<TabId> {
    let at = tabs.iter().position(|t| t.id == tab)?;
    if tabs.len() < 2 {
        return None;
    }
    let next = if forward {
        (at + 1) % tabs.len()
    } else {
        (at + tabs.len() - 1) % tabs.len()
    };
    Some(tabs[next].id)
}

/// The item that opens derisk's palette, handled here rather than by
/// WebKit: the palette is the address bar.
pub(super) const ADDRESS: &str = "danube.address";

/// The command for a picked item; `None` for one Danube did not register,
/// and for [`ADDRESS`] and the Page menu's information lines.
pub fn command(
    item: &str,
    tabs: &[Tab],
    active: Option<TabId>,
    extensions: &[ExtensionInfo],
) -> Option<Command> {
    let rest = item.strip_prefix(PREFIX)?;
    let id = |s: &str| s.parse::<TabId>().ok();
    Some(match rest.split_once('.') {
        Some(("tab", n)) => Command::Activate(id(n)?),
        Some(("close", n)) => Command::Close(id(n)?),
        Some(("ext", x)) => Command::Extensions(ExtCommand::Action(x.to_owned())),
        Some(("extoptions", x)) => Command::Extensions(ExtCommand::Options(x.to_owned())),
        Some(("exttoggle", x)) => {
            let enabled = extensions.iter().find(|e| e.id == x)?.enabled;
            Command::Extensions(ExtCommand::Enable(x.to_owned(), !enabled))
        }
        None => match rest {
            "new" => Command::NewTab {
                uri: None,
                activate: true,
            },
            "next" => Command::Activate(neighbour(tabs, active?, true)?),
            "previous" => Command::Activate(neighbour(tabs, active?, false)?),
            "back" => Command::Back(active?),
            "forward" => Command::Forward(active?),
            "reload" => Command::Reload(active?),
            "stop" => Command::Stop(active?),
            "copy" => Command::CopyAddress(active?),
            "find" => Command::ShowFind,
            _ => return None,
        },
        _ => return None,
    })
}
