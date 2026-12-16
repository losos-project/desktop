//! Making a machine: install its template or CDs, give it a disk, define it.

use std::path::Path;

use losos_libvirt::{Domain, Undefine, Volume};
use miette::{IntoDiagnostic, WrapErr};
use tracing::{info, warn};

use crate::{Definition, DiskFormat, Names, Source, Spec, Store, VolumeXml};

/// What to take back when a later step fails.
enum Undo {
    Volume(Volume),
    Domain(Domain),
}

/// A machine being made, and what it has made so far.
pub struct Creation<'a, 'b> {
    store: &'b Store<'a>,
    undo: Vec<Undo>,
}

impl<'a, 'b> Creation<'a, 'b> {
    /// Make the machine `spec` describes and leave it stopped. A step that
    /// fails takes back the steps that finished, newest first, so a half-made
    /// machine does not stay behind to be mistaken for a whole one. What
    /// another machine already installed is not made again.
    ///
    /// # Errors
    /// A step failed; the error says which.
    pub fn run(store: &'b Store<'a>, spec: &Spec) -> miette::Result<()> {
        let mut creation = Self {
            store,
            undo: Vec::new(),
        };
        let made = creation.steps(spec);
        if made.is_err() {
            creation.take_back();
        }
        made.wrap_err_with(|| format!("cannot create the machine {}", spec.name))
    }

    fn steps(&mut self, spec: &Spec) -> miette::Result<()> {
        let disk = Names::disk(&spec.name);
        // Rendered first, so a machine that cannot be defined installs nothing.
        let xml = Definition { spec, disk: &disk }.render()?;
        let layer = match &spec.source {
            Source::Template(template) => {
                let volume = self.install(
                    &format!("the template {}", template.name),
                    &Names::template(template),
                    &template.image,
                    template.file_size,
                    template.format,
                )?;
                VolumeXml::layer(&disk, spec.disk_size, &volume.key, template.format)
            }
            Source::Installer { media, .. } => {
                for cd in media {
                    self.install(
                        &format!("the CD {}", cd.name),
                        &Names::media(cd),
                        &cd.image,
                        cd.file_size,
                        DiskFormat::Raw,
                    )?;
                }
                VolumeXml::plain(&disk, spec.disk_size, DiskFormat::Qcow2)
            }
        };
        info!("make the disk of the machine {}", spec.name);
        let volume = self.store.create(&layer)?;
        self.undo.push(Undo::Volume(volume));
        info!("define the machine {}", spec.name);
        let domain = self
            .store
            .connection
            .define_domain_xml(&xml)
            .into_diagnostic()
            .wrap_err("cannot define the machine")?;
        self.undo.push(Undo::Domain(domain));
        Ok(())
    }

    /// Put `image` into the pool as `volume`, unless it is there already.
    fn install(
        &mut self,
        what: &str,
        volume: &str,
        image: &Path,
        size: u64,
        format: DiskFormat,
    ) -> miette::Result<Volume> {
        if let Some(installed) = self.store.find(volume)? {
            return Ok(installed);
        }
        info!("install {what}");
        let (made, sent) = self.store.upload(volume, image, size, format)?;
        self.undo.push(Undo::Volume(made.clone()));
        sent?;
        self.store.refresh()?;
        Ok(made)
    }

    fn take_back(&mut self) {
        while let Some(undo) = self.undo.pop() {
            let undone = match &undo {
                Undo::Volume(volume) => self.store.delete(volume),
                Undo::Domain(domain) => self
                    .store
                    .connection
                    .undefine_domain(domain, &[Undefine::Nvram])
                    .into_diagnostic(),
            };
            if let Err(error) = undone {
                warn!("cannot take a step back: {error:?}");
            }
        }
    }
}
