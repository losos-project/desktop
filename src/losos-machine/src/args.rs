//! The command line: `losos-machine create|list|start|stop|kill|screen|remove|service`.

use std::path::PathBuf;

use miette::miette;

use crate::{Firmware, Label, System};

/// What the person asked for.
#[derive(Debug, Eq, PartialEq)]
pub enum Command {
    Create(Box<CreateArgs>),
    List,
    Start(String),
    Stop(String),
    Kill(String),
    Screen(String),
    Remove(String),
    Service(String),
}

/// `losos-machine create`'s arguments, as given.
#[derive(Debug, Default, Eq, PartialEq)]
pub struct CreateArgs {
    pub name: String,
    pub image: Option<PathBuf>,
    pub template_name: Option<String>,
    pub firmware: Option<Firmware>,
    pub installer: Vec<PathBuf>,
    pub system: Option<System>,
    pub tools: Option<PathBuf>,
    pub label: Label,
    pub memory: Option<u64>,
    pub cpus: Option<u32>,
    pub disk: Option<u64>,
}

impl Command {
    /// What `--help` and a mistake print.
    pub const USAGE: &'static str = "\
usage: losos-machine create NAME (--image PATH | --installer PATH...) [options]
       losos-machine list
       losos-machine start|stop|kill|screen|remove NAME
       losos-machine service NAME   (root: mark it as the system's own)

create options:
  --image PATH           the template's disk image, raw or qcow2
  --template-name NAME   what to call the template (default: the image's file name)
  --firmware uefi|bios   what the template boots with (default: uefi)
  --installer PATH       a CD to install from instead; give it more than once for more
  --system linux|windows what the CDs install (default: linux)
  --tools PATH           the CD of tools for the system, instead of the host's
  --label COLOUR         red, orange, yellow, green, gray, blue, purple or black
  --memory MIB           default 2048, or 4096 for Windows
  --cpus N               default 2
  --disk GIB             default 32, or 64 for Windows";

    /// Read the arguments after the program's name.
    ///
    /// # Errors
    /// An unknown command or option, a missing value or name, or options that
    /// cannot go together.
    pub fn parse(args: impl IntoIterator<Item = String>) -> miette::Result<Self> {
        let args: Vec<String> = args.into_iter().collect();
        match args
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>()
            .as_slice()
        {
            ["create", rest @ ..] => {
                CreateArgs::parse(rest).map(|args| Self::Create(Box::new(args)))
            }
            ["list"] => Ok(Self::List),
            ["start", name] => Ok(Self::Start((*name).to_owned())),
            ["stop", name] => Ok(Self::Stop((*name).to_owned())),
            ["kill", name] => Ok(Self::Kill((*name).to_owned())),
            ["screen", name] => Ok(Self::Screen((*name).to_owned())),
            ["remove", name] => Ok(Self::Remove((*name).to_owned())),
            ["service", name] => Ok(Self::Service((*name).to_owned())),
            _ => Err(miette!("{}", Self::USAGE)),
        }
    }
}
