//! The container a machine runs in.

use std::io::IsTerminal;
use std::process::Command;

use crate::machine::Machine;
use crate::owned::Owned;
use crate::port::Port;
use crate::size::Size;
use crate::tool::Tool;
use crate::walls::Walls;

impl Machine<'_> {
    /// `podman run` with all but the files and the program.
    pub(crate) fn podman(&self, walls: Walls, ports: &[Port]) -> Command {
        let Size { cpus, mebibytes } = Size::for_an_app();
        let mut podman = self.tools().companion(Tool::Podman);
        podman
            .arg("--runtime")
            .arg(self.tools().path(Tool::Krun))
            .args(["run", "--rm", "--interactive", "--cgroups=disabled"])
            .args(["--log-driver", "none"])
            .args(walls.options())
            .args(["--annotation", &format!("krun.cpus={cpus}")])
            .args(["--annotation", &format!("krun.ram_mib={mebibytes}")])
            .args([
                "--annotation",
                &format!("krun.vsock_ports={}", Self::sockets(ports)),
            ])
            .arg("--env")
            .arg(format!(
                "LOSOS_APP_MACHINE_TOOLS={}",
                self.tools().folder().display()
            ))
            .args(["--env", &format!("LOSOS_APP_MACHINE_APP={}", self.app())])
            .args(["--env", &format!("HOME={}", self.person().home.display())])
            .arg("--env")
            .arg(format!(
                "XDG_RUNTIME_DIR={}",
                self.person().runtime.display()
            ));
        if !self.downloaded().keeps_data() {
            let names = Owned::of(self.app(), self.permissions()).list();
            podman.args(["--env", &format!("{}={names}", Owned::variable())]);
        }
        if std::io::stdin().is_terminal() && std::io::stdout().is_terminal() {
            podman.arg("--tty");
        }
        for (name, _) in std::env::vars_os() {
            let name = name.to_string_lossy();
            if name == "LANG" || name == "LANGUAGE" || name == "TERM" || name.starts_with("LC_") {
                podman.args(["--env", &name]);
            }
        }
        podman
    }
}
