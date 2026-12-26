//! Which listed windows the host should not see: this process, its console,
//! and Windows' own screen.

/// This process, as the window list should treat it.
#[derive(Clone, Copy, Debug)]
pub struct Server {
    pub pid: u32,
    pub console: Option<u32>,
}

impl Server {
    /// Windows the host should never see: ours, empty, or Windows' furniture.
    #[must_use]
    pub fn hides(
        self,
        id: u32,
        pid: u32,
        class: &str,
        title: &str,
        width: i32,
        height: i32,
    ) -> bool {
        width < 1 || height < 1 || self.owns(id, pid, class, title) || is_furniture_class(class)
    }

    /// This process's window, or the console it is attached to.
    #[must_use]
    pub fn owns(self, id: u32, pid: u32, class: &str, title: &str) -> bool {
        pid == self.pid || self.console == Some(id) || is_server_console(class, title)
    }
}

/// A console window of this program: classic conhost, titled as the exe or
/// the folder it is installed in.
#[must_use]
pub fn is_server_console(class: &str, title: &str) -> bool {
    class == "ConsoleWindowClass" && is_server_title(title)
}

fn is_server_title(title: &str) -> bool {
    let title = title.to_ascii_lowercase();
    title.contains("windows-app-server") || title.contains("losos app server")
}

/// Window classes that are part of Windows' own screen, not apps.
#[must_use]
pub fn is_furniture_class(class: &str) -> bool {
    matches!(
        class,
        "Progman"
            | "WorkerW"
            | "Shell_TrayWnd"
            | "Shell_SecondaryTrayWnd"
            | "NotifyIconOverflowWindow"
            | "TopLevelWindowForOverflowXamlIsland"
            | "XamlExplorerHostIslandWindow"
            | "Windows.UI.Core.CoreWindow"
    )
}

/// Whether a program (lower case name) is part of Windows' own screen.
#[must_use]
pub fn is_furniture_program(program: &str) -> bool {
    matches!(
        program,
        "startmenuexperiencehost.exe"
            | "searchhost.exe"
            | "shellexperiencehost.exe"
            | "lockapp.exe"
            | "textinputhost.exe"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn server() -> Server {
        Server {
            pid: 42,
            console: Some(7),
        }
    }

    #[test]
    fn own_pid_is_hidden() {
        let s = server();
        assert!(s.hides(10, 42, "Chrome_WidgetWin_1", "Notepad", 800, 600));
        assert!(s.owns(10, 42, "Chrome_WidgetWin_1", "Notepad"));
    }

    #[test]
    fn own_console_hwnd_is_hidden() {
        // conhost owns the HWND; GetConsoleWindow still names it.
        let s = server();
        assert!(s.hides(
            7,
            99,
            "ConsoleWindowClass",
            r"C:\Windows\system32\cmd.exe",
            800,
            600
        ));
        assert!(s.owns(7, 99, "ConsoleWindowClass", r"C:\Windows\system32\cmd.exe"));
    }

    #[test]
    fn server_console_by_title_is_hidden() {
        let s = Server {
            pid: 42,
            console: None,
        };
        assert!(s.hides(
            8,
            100,
            "ConsoleWindowClass",
            r"C:\ProgramData\LosOS App Server\windows-app-server.exe",
            800,
            600,
        ));
        assert!(is_server_console(
            "ConsoleWindowClass",
            "windows-app-server"
        ));
        assert!(is_server_console(
            "ConsoleWindowClass",
            r"C:\ProgramData\LosOS App Server"
        ));
    }

    #[test]
    fn someone_elses_console_is_shown() {
        let s = server();
        assert!(!s.owns(9, 100, "ConsoleWindowClass", r"C:\Windows\system32\cmd.exe"));
        assert!(!s.hides(
            9,
            100,
            "ConsoleWindowClass",
            r"C:\Windows\system32\cmd.exe",
            800,
            600
        ));
    }

    #[test]
    fn furniture_and_empty_are_hidden() {
        let s = server();
        assert!(s.hides(1, 4, "Shell_TrayWnd", "Taskbar", 1920, 48));
        assert!(s.hides(2, 5, "Chrome_WidgetWin_1", "x", 0, 600));
        assert!(is_furniture_program("searchhost.exe"));
        assert!(!is_furniture_program("notepad.exe"));
        assert!(!s.hides(3, 8, "Chrome_WidgetWin_1", "Notepad", 800, 600));
    }
}
