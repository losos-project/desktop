//! The `.desktop` files that offer a box as an application.

use crate::{LososBox, ENTRY_PREFIX};

impl LososBox {
    /// The file its entry is written to: the prefix and the host.
    #[must_use]
    pub fn file_name(&self) -> String {
        format!("{ENTRY_PREFIX}{}.desktop", self.host)
    }

    /// The `.desktop` file that offers the box in the palette and the app
    /// list. Opening it does what `opens` says, and its one action does the
    /// other: the admin pages in the default browser, or the box in `losos`,
    /// in a terminal.
    #[must_use]
    pub fn desktop_entry(&self, opens: Opens) -> String {
        let url = self.url();
        let comment = match &self.version {
            Some(version) => format!("LosOS {version} box at {}", self.host),
            None => format!("LosOS box at {}", self.host),
        };
        let name = escape(self.name());
        let pages = format!("xdg-open {url}/");
        let terminal = format!(
            "derisk-terminal --app-id=org.losos.Boxes --title={name} losos-boxes terminal {url}"
        );
        let (exec, action, action_name, action_exec) = match opens {
            Opens::AdminPages => (pages, "terminal", "Manage in the terminal", terminal),
            Opens::Terminal => (terminal, "pages", "Open the admin pages", pages),
        };
        format!(
            "[Desktop Entry]\n\
             Type=Application\n\
             Name={name}\n\
             GenericName=LosOS box\n\
             Comment={comment}\n\
             Keywords=LosOS;box;server;home;{host};\n\
             Icon=network-server\n\
             Exec={exec}\n\
             Actions={action};\n\
             \n\
             [Desktop Action {action}]\n\
             Name={action_name}\n\
             Exec={action_exec}\n",
            comment = escape(&comment),
            host = escape(&self.host),
        )
    }

    /// The entry for a box `losos` remembers while it is not on this
    /// network: it opens the box in `losos`, which goes through the box's
    /// edge at `edge` when the box's own address leads nowhere. LosOS Cloud
    /// has its own entry, which the machine launcher can expose. The file is
    /// the same as the box's entry on the network, which replaces it once the
    /// box is found there.
    #[must_use]
    pub fn away_entry(&self, url: &str, edge: &str) -> String {
        let name = escape(self.name());
        format!(
            "[Desktop Entry]\n\
             Type=Application\n\
             Name={name}\n\
             GenericName=LosOS box\n\
             Comment={comment}\n\
             Keywords=LosOS;box;server;home;away;{host};\n\
             Icon=network-server\n\
             Exec=derisk-terminal --app-id=org.losos.Boxes --title={name} losos-boxes terminal {url}\n",
            comment = escape(&format!(
                "LosOS box {}, away from home, through {}",
                self.host,
                edge.trim_start_matches("https://")
            )),
            host = escape(&self.host),
        )
    }

    /// A separate application entry, since the machine launcher opens an
    /// app's `Exec` but does not expose desktop actions.
    #[must_use]
    pub fn away_cloud_entry(&self, edge: &str) -> String {
        let name = escape(&format!("LosOS Cloud — {}", self.name()));
        format!(
            "[Desktop Entry]\n\
             Type=Application\n\
             Name={name}\n\
             GenericName=LosOS Cloud\n\
             Comment={comment}\n\
             Keywords=LosOS;Cloud;box;away;{host};\n\
             Icon=network-server\n\
             Exec=xdg-open {edge}/cloud/\n",
            comment = escape(&format!("LosOS Cloud for {} through {edge}", self.host)),
            host = escape(&self.host),
        )
    }

    /// The separate application entry for this box's LosOS Cloud. `@` is
    /// not in any host [`LososBox::new`] takes, so no other box's entry can
    /// have this name: `box-cloud`'s is `losos-box-box-cloud.desktop`.
    #[must_use]
    pub fn away_cloud_file_name(&self) -> String {
        format!("{ENTRY_PREFIX}{}@cloud.desktop", self.host)
    }
}

/// What opening a box's entry does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Opens {
    /// Its admin pages, in the default browser. The action opens `losos`.
    AdminPages,
    /// `losos`, in a terminal, as the LosOS boxes machine's entries do: that
    /// machine is where boxes are managed. The action opens the pages.
    Terminal,
}

/// A string value for a `.desktop` file: its escapes, and `;` kept literal
/// where a list would split it.
fn escape(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace('\n', "\\n")
        .replace('\t', "\\t")
        .replace(';', "\\;")
}
