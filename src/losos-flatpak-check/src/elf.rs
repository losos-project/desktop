//! What one program or library says about memory in its ELF headers.

use std::collections::BTreeSet;

use object::{
    Endianness, elf,
    read::elf::{Dyn as _, FileHeader, ProgramHeader as _, Sym as _},
};
use serde::{Deserialize, Serialize};

use crate::function::{Function, Origin};

/// How a file is started or loaded.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    /// A program the dynamic loader starts, with the preloaded library.
    Program,
    /// A program with everything in it: nothing is preloaded.
    Static,
    /// A library, or a plug-in.
    Library,
    /// For a 32-bit processor, which cannot load a 64-bit allocator.
    Bits32,
}

/// One 32- or 64-bit x86 ELF file.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Elf {
    /// Relative to the app's `files/`.
    path: String,
    kind: Kind,
    /// The name other files load it by.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    soname: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    needed: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    provides: Vec<Function>,
    /// The functions no library of the runtime has, but an allocator may.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    imports: Vec<Function>,
    /// The versions a copy of the C library defines.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    libc: Vec<String>,
}

impl Elf {
    /// Reads a file, or none when it is not an x86 ELF file or is damaged.
    pub fn read(path: &str, data: &[u8]) -> Option<Self> {
        if let Ok(header) = elf::FileHeader64::<Endianness>::parse(data) {
            let machine = header.e_machine(header.endian().ok()?);
            return (machine == elf::EM_X86_64)
                .then(|| Self::parse(path, header, data))?
                .ok();
        }
        elf::FileHeader32::<Endianness>::parse(data).ok()?;
        Some(Self::empty(path, Kind::Bits32))
    }

    fn empty(path: &str, kind: Kind) -> Self {
        Self {
            path: path.to_owned(),
            kind,
            soname: None,
            needed: Vec::new(),
            provides: Vec::new(),
            imports: Vec::new(),
            libc: Vec::new(),
        }
    }

    fn parse(
        path: &str,
        header: &elf::FileHeader64<Endianness>,
        data: &[u8],
    ) -> object::Result<Self> {
        let endian = header.endian()?;
        let mut found = Self::empty(path, Kind::Library);
        let mut loader = false;
        let mut pie = false;
        let sections = header.sections(endian, data)?;
        let symbols = sections.symbols(endian, data, elf::SHT_DYNSYM)?;
        for segment in header.program_headers(endian, data)? {
            loader |= segment.interpreter(endian, data)?.is_some();
            for entry in segment.dynamic(endian, data)?.unwrap_or_default() {
                let name = || entry.string(endian, symbols.strings()).map(Self::text);
                match entry.tag(endian) {
                    elf::DT_NEEDED => found.needed.push(name()?),
                    elf::DT_SONAME => found.soname = Some(name()?),
                    elf::DT_FLAGS_1 => {
                        pie = entry.val(endian) & elf::DF_1_PIE.0 != 0;
                    }
                    _ => {}
                }
            }
        }
        // A library may name a loader too, to print its version when run.
        found.kind = match (header.e_type(endian), loader) {
            (elf::ET_EXEC, true) => Kind::Program,
            (elf::ET_DYN, true) if pie || found.soname.is_none() => Kind::Program,
            (elf::ET_EXEC, false) => Kind::Static,
            (elf::ET_DYN, false) if pie => Kind::Static,
            _ => Kind::Library,
        };
        for (_, symbol) in symbols.enumerate() {
            if let Some(function) = Function::named(symbol.name(endian, symbols.strings())?) {
                if symbol.is_undefined(endian) {
                    if function.origin() == Origin::Allocator {
                        found.imports.push(function);
                    }
                } else if symbol.st_bind() != elf::STB_LOCAL {
                    found.provides.push(function);
                }
            }
        }
        for functions in [&mut found.provides, &mut found.imports] {
            functions.sort();
            functions.dedup();
        }
        if found.is_libc() {
            found.libc = Self::versions(data)?;
        }
        Ok(found)
    }

    /// The `GLIBC_` versions a file's symbols have: what a C library
    /// defines, or what any other file asks of it.
    pub fn versions(data: &[u8]) -> object::Result<Vec<String>> {
        let header = elf::FileHeader64::<Endianness>::parse(data)?;
        let endian = header.endian()?;
        let sections = header.sections(endian, data)?;
        let symbols = sections.symbols(endian, data, elf::SHT_DYNSYM)?;
        let mut names = BTreeSet::new();
        if let Some(table) = sections.versions(endian, data)? {
            for (index, _) in symbols.enumerate() {
                if let Some(version) = table.version(table.version_index(endian, index).into())?
                    && version.name().starts_with(b"GLIBC_")
                {
                    names.insert(Self::text(version.name()));
                }
            }
        }
        Ok(names.into_iter().collect())
    }

    /// Where it is, relative to the app's `files/`.
    pub fn path(&self) -> &str {
        &self.path
    }

    /// How it is started or loaded.
    pub fn kind(&self) -> Kind {
        self.kind
    }

    /// The name other files load it by.
    pub fn soname(&self) -> Option<&str> {
        self.soname.as_deref()
    }

    /// The libraries it loads, by their names.
    pub fn needed(&self) -> &[String] {
        &self.needed
    }

    /// The memory functions it defines.
    pub fn provides(&self) -> &[Function] {
        &self.provides
    }

    /// The functions it needs that only an allocator may have.
    pub fn imports(&self) -> &[Function] {
        &self.imports
    }

    /// Whether it is a C library that defines `version`.
    pub fn defines(&self, version: &str) -> bool {
        self.libc.iter().any(|known| known == version)
    }

    /// Whether the check needs it: all but plug-ins, which no program is
    /// linked to, without memory functions of their own.
    pub fn matters(&self) -> bool {
        self.kind != Kind::Library
            || self.soname.is_some()
            || !(self.provides.is_empty() && self.imports.is_empty())
    }

    /// Whether it is a copy of the GNU C library.
    pub fn is_libc(&self) -> bool {
        self.soname.as_deref() == Some("libc.so.6")
    }

    fn text(bytes: &[u8]) -> String {
        String::from_utf8_lossy(bytes).into_owned()
    }
}
