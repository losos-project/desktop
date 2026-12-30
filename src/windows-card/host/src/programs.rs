mod given;

use std::collections::{BTreeMap, BTreeSet};

use miette::{IntoDiagnostic, Result, miette};
use tracing::warn;
use windows_card_protocol::{FromPc, Submission, ToPc};
use windows_card_renderer::Renderer;
use windows_card_shared_memory::Maker;

use crate::files::Shared;
use crate::memory::{Memory, Pages};
use crate::permission::Permission;

/// The programs in Windows that draw with the card, and the memory that they
/// share with it.
#[derive(Debug)]
pub struct Programs {
    renderer: Renderer,
    maker: Maker,
    memory: Memory,
    permission: Permission,
    open: BTreeSet<u32>,
    sections: BTreeMap<u32, Pages>,
    shared: BTreeMap<u32, Shared>,
}

impl Programs {
    pub const fn new(
        renderer: Renderer,
        maker: Maker,
        memory: Memory,
        permission: Permission,
    ) -> Self {
        Self {
            renderer,
            maker,
            memory,
            permission,
            open: BTreeSet::new(),
            sections: BTreeMap::new(),
            shared: BTreeMap::new(),
        }
    }

    pub const fn renderer(&self) -> &Renderer {
        &self.renderer
    }

    pub const fn open(&self) -> &BTreeSet<u32> {
        &self.open
    }

    /// Does what windows-card-server says. What there is to answer now is
    /// added to `answers`.
    ///
    /// # Errors
    /// If Windows' memory cannot be read, after which nothing can go on.
    pub fn take(&mut self, message: ToPc, answers: &mut Vec<FromPc>) -> Result<()> {
        match message {
            ToPc::Hello { number } => {
                while let Some(&program) = self.open.first() {
                    self.close(program);
                }
                self.sections.clear();
                answers.push(FromPc::Hello { number });
            }
            ToPc::Open { program, name } => answers.push(self.start(program, &name)),
            ToPc::Close { program } => self.close(program),
            ToPc::Section { section, cookies } => {
                let pages = self.memory.find(&cookies).into_diagnostic()?;
                let found = pages.is_some();
                if let Some(pages) = pages {
                    self.sections.insert(section, pages);
                } else {
                    warn!(pages = cookies.len(), "Windows' memory was not found");
                }
                answers.push(FromPc::Placed { section, found });
            }
            ToPc::Drop { section } => {
                self.sections.remove(&section);
            }
            ToPc::Allocate {
                program,
                resource,
                usage,
                place,
            } => {
                let done = self.give(program, resource, usage, place);
                if done.is_err() {
                    answers.push(FromPc::Freed { program, resource });
                }
                self.lost_unless(program, done, answers);
            }
            ToPc::Free { program, resource } => self.free(program, resource),
            ToPc::Submit {
                program,
                submission,
            } => {
                let done = self.submit(program, &submission);
                self.lost_unless(program, done, answers);
            }
        }
        Ok(())
    }

    /// A program that the person keeps off the card gets no abilities.
    fn start(&mut self, program: u32, name: &str) -> FromPc {
        let opened = self.permission.given() && {
            let opened = self.renderer.open(program, name);
            if let Err(error) = &opened {
                warn!(name, %error, "the program draws without the card");
            }
            opened.is_ok()
        };
        let abilities = if opened {
            self.open.insert(program);
            self.renderer.abilities()
        } else {
            Vec::new()
        };
        FromPc::Opened {
            program,
            rings: Renderer::rings(),
            abilities,
        }
    }

    fn close(&mut self, program: u32) {
        self.open.remove(&program);
        for (&resource, shared) in &mut self.shared {
            if shared.free(program) {
                self.renderer.take(program, resource);
            }
        }
        self.renderer.close(program);
    }

    fn submit(&self, program: u32, submission: &Submission) -> Result<()> {
        self.known(program)?;
        self.renderer
            .submit(
                program,
                submission.commands(),
                submission.ring(),
                submission.fence(),
            )
            .into_diagnostic()
    }

    fn known(&self, program: u32) -> Result<()> {
        self.open
            .contains(&program)
            .then_some(())
            .ok_or_else(|| miette!("program {program} is not open"))
    }

    fn lost_unless(&mut self, program: u32, done: Result<()>, answers: &mut Vec<FromPc>) {
        if let Err(error) = done {
            warn!(program, %error, "a program lost the card");
            self.close(program);
            answers.push(FromPc::Lost { program });
        }
    }
}
