//! The memory of Windows' programs, given to the renderer and taken back.

use miette::{IntoDiagnostic, Result, miette};
use windows_card_protocol::{FromPc, Place, Use};
use windows_card_renderer::Memory as Kind;

use super::Programs;
use crate::files::Shared;

impl Programs {
    pub(super) fn give(
        &mut self,
        program: u32,
        resource: u32,
        usage: Use,
        place: Place,
    ) -> Result<()> {
        self.known(program)?;
        if self.shared.contains_key(&resource) {
            return Err(miette!("memory {resource} is given already"));
        }
        let stretches = self
            .sections
            .get(&place.section())
            .and_then(|pages| pages.stretches(place))
            .ok_or_else(|| miette!("{place:?} is nowhere"))?;
        let file = self
            .maker
            .make(self.memory.file(), &stretches)
            .into_diagnostic()?;
        let ours = file.try_clone().into_diagnostic()?;
        let kind = match usage {
            Use::Commands => Kind::Commands,
            Use::Card => Kind::Card,
        };
        self.renderer
            .give(program, resource, (kind, file), place.size())
            .into_diagnostic()?;
        self.shared.insert(resource, Shared::new(program, ours));
        Ok(())
    }

    pub(super) fn free(&mut self, program: u32, resource: u32) {
        if let Some(shared) = self.shared.get_mut(&resource)
            && shared.free(program)
        {
            self.renderer.take(program, resource);
        }
    }

    /// Whether memory is on its way back to Windows.
    pub fn freeing(&self) -> bool {
        self.shared.values().any(Shared::freed)
    }

    /// What is done since the last time: commands, and memory that neither
    /// the renderer nor the card has any more.
    pub fn done(&mut self) -> Vec<FromPc> {
        let retired = self.renderer.retired(self.open.iter().copied());
        let mut done: Vec<_> = retired
            .into_iter()
            .map(|retired| FromPc::Retired {
                program: retired.program(),
                ring: retired.ring(),
                fence: retired.fence(),
            })
            .collect();
        self.shared.retain(|&resource, shared| {
            // What the kernel does not say counts as in use.
            let free = shared.freed() && shared.alone().unwrap_or(false);
            if free {
                done.push(FromPc::Freed {
                    program: shared.program(),
                    resource,
                });
            }
            !free
        });
        done
    }
}
