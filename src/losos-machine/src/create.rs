//! Making a machine: install its template or CDs, give it a disk, define it.

use std::path::Path;

use losos_machines::Keeper;
use miette::{IntoDiagnostic, WrapErr};
use tracing::{info, warn};

use crate::{Definition, Names, Source, Spec, Store};

/// A machine being made, and the disks it has made so far.
pub struct Creation<'a> {
    keeper: &'a Keeper,
    store: Store<'a>,
    made: Vec<String>,
}

impl<'a> Creation<'a> {
    /// Make the machine `spec` describes and leave it stopped. When a step
    /// fails, the disks made before it are deleted, newest first, so a
    /// half-made machine does not stay behind to be mistaken for a whole one.
    /// What another machine already installed is not made again.
    ///
    /// # Errors
    /// A step failed; the error says which.
    pub fn run(keeper: &'a Keeper, spec: &Spec) -> miette::Result<()> {
        let mut creation = Self {
            keeper,
            store: Store::of(keeper),
            made: Vec::new(),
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
        let mut layer = None;
        match &spec.source {
            Source::Template(template) => {
                let under = Names::template(template);
                let what = format!("the template {}", template.name);
                self.install(&what, &under, &template.image)?;
                layer = Some((under, template.format));
            }
            Source::Installer { media, .. } => {
                for cd in media {
                    let what = format!("the CD {}", cd.name);
                    self.install(&what, &Names::media(cd), &cd.image)?;
                }
            }
        }
        info!("make the disk of the machine {}", spec.name);
        let under = layer
            .as_ref()
            .map(|(name, format)| (name.as_str(), *format));
        self.store.create(&disk, spec.disk_size, under)?;
        self.made.push(disk);
        info!("define the machine {}", spec.name);
        self.keeper
            .define(&xml)
            .into_diagnostic()
            .wrap_err("cannot define the machine")
    }

    /// Copy `image` in as the disk `name`, unless it is there already.
    fn install(&mut self, what: &str, name: &str, image: &Path) -> miette::Result<()> {
        if self.store.has(name)? {
            return Ok(());
        }
        info!("install {what}");
        self.store.import(name, image)?;
        self.made.push(name.to_owned());
        Ok(())
    }

    fn take_back(&mut self) {
        while let Some(disk) = self.made.pop() {
            if let Err(error) = self.store.delete(&disk) {
                warn!("cannot take a step back: {error:?}");
            }
        }
    }
}
