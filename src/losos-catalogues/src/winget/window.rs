//! Whether a package has a window. winget's index has no field for it, so
//! this is told by what the index does have: the name, the tags, and
//! whether Windows lists the program among its installed apps afterwards.

use std::collections::HashSet;

use crate::part::Part;

pub struct Window<'a> {
    name: &'a str,
    tags: HashSet<String>,
    listed: bool,
    commands: bool,
}

impl<'a> Window<'a> {
    /// `listed` says whether Windows lists it, `commands` whether it adds
    /// commands for a terminal.
    pub fn new(name: &'a str, tags: HashSet<String>, listed: bool, commands: bool) -> Self {
        Self {
            name,
            tags,
            listed,
            commands,
        }
    }

    pub fn is_app(&self) -> bool {
        let part = Part::of(self.name);
        if part.is_part() || part.is_for_terminals() {
            return false;
        }
        if self.says(Self::has_window) {
            return true;
        }
        let is_language = self.tags.contains("programming") && self.tags.contains("language");
        if is_language || self.says(Self::is_runtime) {
            return false;
        }
        let terminal = self.name.to_lowercase().ends_with(" terminal");
        if self.listed {
            let command = self.says(Self::is_command) || self.is_lower_case();
            return terminal || !(self.commands && command);
        }
        // A file that is only copied: an app is seldom written in small
        // letters, or in one word when it adds a command.
        let one_word = !self.name.trim().contains(' ');
        !(self.says(Self::is_command)
            || self.says(Self::is_for_developers)
            || self.is_lower_case()
            || (self.commands && one_word))
    }

    fn says(&self, what: fn(&str) -> bool) -> bool {
        self.tags.iter().any(|tag| what(tag))
    }

    fn is_lower_case(&self) -> bool {
        let mut letters = self.name.chars().filter(|c| c.is_alphabetic()).peekable();
        letters.peek().is_some() && letters.all(|c| c.is_ascii_lowercase())
    }

    fn has_window(tag: &str) -> bool {
        matches!(
            tag,
            "gui"
                | "git-gui"
                | "desktop"
                | "desktop-app"
                | "desktop-application"
                | "wpf"
                | "winui"
                | "winui3"
                | "winforms"
                | "qt"
                | "qt5"
                | "qt6"
                | "tauri"
                | "electron"
                | "avalonia"
                | "flutter"
                | "wails"
                | "imgui"
                | "game"
                | "games"
                | "gaming"
                | "tray"
                | "tray-icon"
                | "system-tray"
                | "browser"
                | "web-browser"
                | "editor"
                | "text-editor"
                | "ide"
                | "launcher"
                | "emulator"
                | "terminal-emulator"
        )
    }

    fn is_runtime(tag: &str) -> bool {
        matches!(
            tag,
            "jdk"
                | "jre"
                | "runtime"
                | "programming-language"
                | "scripting-language"
                | "language-server"
                | "interpreter"
                | "compiler"
                | "linter"
                | "distro"
        )
    }

    fn is_command(tag: &str) -> bool {
        matches!(
            tag,
            "cli"
                | "cli-tool"
                | "command-line"
                | "commandline"
                | "command-line-tool"
                | "command-line-interface"
                | "tui"
                | "requirescmd"
        )
    }

    fn is_for_developers(tag: &str) -> bool {
        matches!(
            tag,
            "console"
                | "terminal"
                | "shell"
                | "go"
                | "golang"
                | "golang-library"
                | "rust"
                | "kubernetes"
                | "k8s"
                | "docker"
                | "devops"
                | "terraform"
                | "iac"
                | "formatter"
                | "library"
                | "codec"
                | "package-manager"
        )
    }
}
