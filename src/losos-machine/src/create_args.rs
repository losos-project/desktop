//! `losos-machine create`'s options, and the machine they describe.

use std::path::{Path, PathBuf};

use miette::{IntoDiagnostic, WrapErr, miette};

use crate::{Command, CreateArgs, Host, Media, Name, Source, Spec, System, Template};

impl CreateArgs {
    /// Read `create`'s arguments: the name, then options.
    pub(crate) fn parse(args: &[&str]) -> miette::Result<Self> {
        let Some((name, options)) = args.split_first() else {
            return Err(miette!("{}", Command::USAGE));
        };
        let mut me = Self {
            name: (*name).to_owned(),
            ..Self::default()
        };
        let mut options = options.iter().copied();
        while let Some(option) = options.next() {
            let (flag, inline) = match option.split_once('=') {
                Some((flag, value)) if flag.starts_with("--") => (flag, Some(value)),
                _ => (option, None),
            };
            let value = inline
                .or_else(|| options.next())
                .ok_or_else(|| miette!("{flag} needs a value"))?;
            me.set(flag, value)?;
        }
        me.check()?;
        Ok(me)
    }

    fn set(&mut self, flag: &str, value: &str) -> miette::Result<()> {
        let number = |what: &str| {
            value
                .parse::<u64>()
                .into_diagnostic()
                .wrap_err_with(|| format!("{what} takes a number, not `{value}`"))
        };
        match flag {
            "--image" => self.image = Some(value.into()),
            "--template-name" => self.template_name = Some(value.to_owned()),
            "--firmware" => self.firmware = Some(value.parse().map_err(|e: String| miette!(e))?),
            "--installer" => self.installer.push(value.into()),
            "--system" => self.system = Some(value.parse().map_err(|e: String| miette!(e))?),
            "--tools" => self.tools = Some(value.into()),
            "--label" => self.label = value.parse().map_err(|e: String| miette!(e))?,
            "--memory" => self.memory = Some(number("--memory")?),
            "--cpus" => self.cpus = Some(u32::try_from(number("--cpus")?).into_diagnostic()?),
            "--disk" => self.disk = Some(number("--disk")?),
            _ => {
                return Err(miette!(
                    "`{flag}` is not an option of create\n\n{}",
                    Command::USAGE
                ));
            }
        }
        Ok(())
    }

    /// The options that need or forbid each other.
    fn check(&self) -> miette::Result<()> {
        let installs = !self.installer.is_empty();
        match (&self.image, installs) {
            (None, false) => Err(miette!("give --image, or --installer to install from CDs")),
            (Some(_), true) => Err(miette!("--image and --installer cannot go together")),
            _ if self.template_name.is_some() && self.image.is_none() => {
                Err(miette!("--template-name goes with --image"))
            }
            _ if self.firmware.is_some() && installs => Err(miette!(
                "a machine that installs from CDs boots UEFI; --firmware goes with --image"
            )),
            _ if (self.system.is_some() || self.tools.is_some()) && !installs => {
                Err(miette!("--system and --tools go with --installer"))
            }
            _ => Ok(()),
        }
    }

    /// The machine described, with its image or CDs read and the host looked at.
    ///
    /// # Errors
    /// The name or an image is not usable, or Windows has no CD of drivers.
    pub fn into_spec(self) -> miette::Result<Spec> {
        Name::check_machine(&self.name)?;
        let system = self.system.unwrap_or_default();
        let windows = !self.installer.is_empty() && system == System::Windows;
        let memory_mib = self.memory.unwrap_or(if windows { 4096 } else { 2048 });
        let cpus = self.cpus.unwrap_or(2);
        let disk = self.disk.unwrap_or(if windows { 64 } else { 32 });
        if memory_mib == 0 || cpus == 0 {
            return Err(miette!("a machine needs some memory and at least one CPU"));
        }
        let disk_size = disk
            .checked_mul(1 << 30)
            .ok_or_else(|| miette!("{disk} GiB is more disk than there is"))?;
        let (source, disk_size) = if let Some(image) = &self.image {
            let firmware = self.firmware.unwrap_or_default();
            let template = Template::from_image(image, self.template_name.as_deref(), firmware)?;
            let disk_size = disk_size.max(template.disk_size);
            (Source::Template(template), disk_size)
        } else {
            (self.installer_source(system, windows)?, disk_size)
        };
        Ok(Spec {
            name: self.name,
            label: self.label,
            source,
            disk_size,
            memory_mib,
            cpus,
            kvm: Host::has_kvm(),
            arch: Host::arch(),
            render_node: Host::first_render_node(Path::new("/dev/dri")),
        })
    }

    /// The CDs: the given ones, then the host's tools for the system.
    fn installer_source(&self, system: System, windows: bool) -> miette::Result<Source> {
        let tools: Option<PathBuf> = self.tools.clone().or_else(|| Host::tools(system));
        if windows && tools.is_none() {
            return Err(miette!(
                help = "pass the CD with --tools, or install the package that puts one there",
                "Windows Setup needs a CD of virtio drivers, and there is none at {} under \\
                 $XDG_DATA_DIRS",
                Host::tools_path(system)
            ));
        }
        let media = self
            .installer
            .iter()
            .chain(&tools)
            .map(|cd| Media::from_image(cd))
            .collect::<miette::Result<Vec<_>>>()?;
        Ok(Source::Installer { system, media })
    }
}
