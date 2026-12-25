//! What a job says, as the box shows it.

/// What a job has said since the box last heard from it.
#[derive(Default)]
pub(super) struct Log(String);

impl Log {
    /// Adds a line of the bridge's own.
    pub(super) fn line(&mut self, line: &str) {
        self.0.push_str(line);
        self.0.push('\n');
    }

    /// Adds what a program printed, as it is.
    pub(super) fn output(&mut self, printed: &[u8]) {
        self.0.push_str(&String::from_utf8_lossy(printed));
    }

    /// Takes everything said so far, to send it.
    pub(super) fn take(&mut self) -> String {
        std::mem::take(&mut self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sends_each_part_once() {
        let mut log = Log::default();
        log.line("Update");
        log.output(b"done\n");
        assert_eq!(log.take(), "Update\ndone\n");
        assert_eq!(log.take(), "");
    }
}
