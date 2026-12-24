//! The two systems app support runs in a container, and their names in it.

/// A system in a dockur container whose apps open here.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Guest {
    Windows,
    Macos,
}

impl Guest {
    pub fn named(name: &str) -> Option<Self> {
        match name {
            "windows" => Some(Self::Windows),
            "macos" => Some(Self::Macos),
            _ => None,
        }
    }

    /// Its name to people, which is also its container's.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Windows => "Windows",
            Self::Macos => "macOS",
        }
    }

    /// What its apps' desktop entries and its token's folder start with.
    pub const fn prefix(self) -> &'static str {
        match self {
            Self::Windows => "windows",
            Self::Macos => "macos",
        }
    }

    /// The program that runs it, and its folders' name.
    pub const fn command(self) -> &'static str {
        match self {
            Self::Windows => "windows-app-support",
            Self::Macos => "macos-app-support",
        }
    }

    /// The person's unit that sets it up.
    pub const fn unit(self) -> &'static str {
        match self {
            Self::Windows => "windows-app-support-setup.service",
            Self::Macos => "macos-app-support-setup.service",
        }
    }

    /// The app server's port on 127.0.0.1, as its compose file binds it.
    pub const fn port(self) -> u16 {
        match self {
            Self::Windows => 7181,
            Self::Macos => 7180,
        }
    }

    /// The compressed layers of the container's image together: windows 6.05
    /// and macos 3.12, from their manifests. Only the progress bar uses it.
    pub const fn image_bytes(self) -> u64 {
        match self {
            Self::Windows => 198_970_145,
            Self::Macos => 161_090_304,
        }
    }

    /// The free space a setup needs from its start to its end. Windows: the
    /// container 1 GB, Microsoft's ISO 8.5 GB, kept beside the disk, and 20
    /// GB on the disk. macOS: the container and Apple's recovery 2 GB, its
    /// installer and what that installs 28 GB, the app server's tools 5 GB.
    pub const fn gigabytes(self) -> u64 {
        match self {
            Self::Windows => 30,
            Self::Macos => 35,
        }
    }
}
