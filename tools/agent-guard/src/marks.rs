//! The marks that git leaves around a conflict.

/// The three lines around the two sides of a conflict.
#[derive(Clone, Copy)]
pub enum Mark {
    Start,
    Middle,
    End,
}

impl Mark {
    /// With what `merge/start` calls the two sides. A renamed file's old name
    /// follows after a colon.
    pub const fn text(self) -> &'static str {
        match self {
            Self::Start => "<<<<<<< the-pull-request",
            Self::Middle => "=======",
            Self::End => ">>>>>>> the-main-branch",
        }
    }

    fn is(self, line: &str) -> bool {
        let rest = line.strip_prefix(self.text());
        rest.is_some_and(|rest| rest.is_empty() || rest.starts_with(':'))
    }
}

/// A file that had marks.
#[derive(Debug)]
pub struct Marked {
    path: String,
    before: String,
    /// Nothing when the agent removed the file.
    after: Option<String>,
}

/// The lines of a file with marks, in order.
enum Part<'a> {
    /// What the two sides agree on.
    Agreed(Vec<&'a str>),
    /// Both sides' lines of one conflict, without the marks.
    Conflict(Vec<&'a str>),
}

impl Marked {
    pub const fn new(path: String, before: String, after: Option<String>) -> Self {
        Self {
            path,
            before,
            after,
        }
    }

    pub fn path(&self) -> &str {
        &self.path
    }

    /// Whether a mark is still there. The middle one can also be a line of
    /// the file itself.
    pub fn is_open(&self) -> bool {
        let after = self.after.as_deref().unwrap_or_default();
        let count = |text: &str, mark: Mark| {
            let lines = text.lines();
            lines.filter(|line| mark.is(line)).count()
        };
        let conflicts = count(&self.before, Mark::Start);
        count(after, Mark::Start) + count(after, Mark::End) > 0
            || count(after, Mark::Middle) + conflicts > count(&self.before, Mark::Middle)
    }

    /// Whether all it did was to choose lines inside the conflicts, in any
    /// order and none of them twice.
    pub fn is_chosen(&self) -> bool {
        let Some(after) = &self.after else {
            return false;
        };
        let mut left: &[&str] = &after.lines().collect::<Vec<_>>();
        let parts = self.parts();
        let mut open: Option<&[&str]> = None;
        for (at, part) in parts.iter().enumerate() {
            match part {
                Part::Conflict(lines) => open = Some(lines),
                Part::Agreed(lines) => {
                    let last = at + 1 == parts.len();
                    let Some(start) = Self::find(left, lines, open.is_none(), last) else {
                        return false;
                    };
                    if !Self::are_from(&left[..start], open.take().unwrap_or_default()) {
                        return false;
                    }
                    left = &left[start + lines.len()..];
                }
            }
        }
        left.is_empty()
    }

    /// Where these lines are: right here, at the very end, or next.
    fn find(all: &[&str], lines: &[&str], here: bool, last: bool) -> Option<usize> {
        if here {
            return all.starts_with(lines).then_some(0);
        }
        if last {
            return all.ends_with(lines).then(|| all.len() - lines.len());
        }
        all.windows(lines.len().max(1))
            .position(|window| window == lines)
    }

    fn are_from(chosen: &[&str], both: &[&str]) -> bool {
        let mut both = both.to_vec();
        chosen.iter().all(|line| {
            let at = both.iter().position(|other| other == line);
            at.map(|at| both.swap_remove(at)).is_some()
        })
    }

    /// Agreed lines, maybe none, are always first and last.
    fn parts(&self) -> Vec<Part<'_>> {
        let mut parts = Vec::new();
        let mut lines = Vec::new();
        let mut inside = false;
        for line in self.before.lines() {
            if !inside && Mark::Start.is(line) {
                // Two conflicts with nothing between them are as one.
                match parts.pop() {
                    Some(Part::Conflict(before)) if lines.is_empty() => lines = before,
                    part => {
                        parts.extend(part);
                        parts.push(Part::Agreed(std::mem::take(&mut lines)));
                    }
                }
                inside = true;
            } else if inside && Mark::End.is(line) {
                parts.push(Part::Conflict(std::mem::take(&mut lines)));
                inside = false;
            } else if !(inside && Mark::Middle.is(line)) {
                lines.push(line);
            }
        }
        parts.push(Part::Agreed(lines));
        parts
    }
}
