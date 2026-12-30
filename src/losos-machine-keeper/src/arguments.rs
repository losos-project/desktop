//! QEMU's command line for a machine, and the files QEMU is handed open: it
//! runs as an account that may open none of them itself.

mod board;
mod devices;
mod disks;
mod given;
mod passed;
mod picture;

pub use given::{Access, Given, Handed};

use serde_json::{Value, json};

use crate::{
    Result,
    definition::{Address, Definition},
};

/// QEMU's command line for a machine.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Arguments {
    /// The arguments. [`Arguments::MARK`] stands around the name of a file
    /// whose number only the machine's unit knows.
    pub words: Vec<String>,
    /// The files QEMU is handed open.
    pub files: Vec<Handed>,
    express: bool,
}

impl Arguments {
    /// What stands around a file's name: a character that is in no
    /// definition, since one that has it is refused.
    pub const MARK: char = '\u{e000}';

    /// The command line of `machine`, with what it is given to run on.
    ///
    /// # Errors
    /// Two of its parts do not go together.
    pub fn of(machine: &Definition, given: &Given) -> Result<Arguments> {
        let mut arguments = Arguments {
            words: Vec::new(),
            files: Vec::new(),
            express: machine.board.is_express(),
        };
        arguments.board(machine, given)?;
        arguments.channels(machine, given);
        arguments.disks(machine);
        arguments.cards(machine, given)?;
        arguments.picture(machine, given);
        arguments.passed(machine, given);
        Ok(arguments)
    }

    fn say(&mut self, words: &[&str]) {
        self.words.extend(words.iter().map(|&word| word.to_owned()));
    }

    /// An option that takes JSON, where nothing a name holds can end it.
    fn json(&mut self, option: &str, value: &Value) {
        self.say(&[option, &value.to_string()]);
    }

    /// A device, at `address` on the machine's bus when it has a place there.
    fn device(&mut self, mut device: Value, address: Option<Address>) {
        if let Some(address) = address {
            device["bus"] = json!(self.bus(address.bus));
            device["addr"] = json!(format!("{:02x}.{:x}", address.slot, address.function));
            if address.multifunction {
                device["multifunction"] = json!(true);
            }
        }
        self.json("-device", &device);
    }

    fn bus(&self, index: u8) -> String {
        match (index, self.express) {
            (0, true) => "pcie.0".to_owned(),
            (index, _) => format!("pci.{index}"),
        }
    }

    /// Hands over the file at `path`, and gives what stands for its number.
    fn number(&mut self, path: &str, access: Access) -> String {
        let name = format!("file{}", self.files.len());
        let mark = Arguments::MARK;
        let number = format!("{mark}{name}{mark}");
        self.files.push(Handed {
            name,
            path: path.to_owned(),
            access,
        });
        number
    }

    /// Hands over the file at `path`, and gives the name under which QEMU
    /// opens it as it opens any other.
    fn file(&mut self, path: &str, access: Access) -> String {
        let set = self.files.len() + 1;
        let number = self.number(path, access);
        self.say(&["-add-fd", &format!("fd={number},set={set}")]);
        format!("/dev/fdset/{set}")
    }

    /// `text` where a comma would end it.
    fn quoted(text: &str) -> String {
        text.replace(',', ",,")
    }
}
