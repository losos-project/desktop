//! What a machine is given to run on, beside its definition.

/// What a file is handed over for.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Access {
    /// To be read.
    Read,
    /// To be read and written.
    Write,
    /// The same, around the computer's page cache.
    Direct,
    /// A key, copied to a file that is only in memory.
    Secret,
    /// A socket something listens at, already connected.
    Socket,
    /// A folder, and what is in it.
    Folder,
}

/// A file that QEMU is handed open.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Handed {
    /// What it is called on the way.
    pub name: String,
    /// Where it is.
    pub path: String,
    /// What for.
    pub access: Access,
}

/// What a machine is given to run on, found out as it starts.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Given {
    /// Whether the computer can run machines on its own processor.
    pub kvm: bool,
    /// The folder for the machine's sockets.
    pub folder: String,
    /// The folder a viewer finds its screen in.
    pub screen: String,
    /// The firmware's code and this machine's variables, with UEFI.
    pub firmware: Option<(String, String)>,
    /// Its vsock address, when it has one.
    pub cid: Option<u32>,
    /// The computer's ends of its network cards, in their order.
    pub ports: Vec<String>,
    /// The nodes of the USB devices it gets that are plugged in.
    pub usb: Vec<String>,
    /// Its TPM's socket, when it has one.
    pub tpm: Option<String>,
    /// The key of its encrypted disks.
    pub key: Option<String>,
    /// What the computer's own firmware says of it, as QEMU takes it.
    pub identity: Vec<String>,
}
