//! The mark of a machine that the OS runs parts of itself in.

use miette::IntoDiagnostic;

use crate::Names;

/// `<service>true</service>` in a definition's metadata, which only root may
/// put there.
pub struct ServiceMark;

impl ServiceMark {
    /// The definition with the mark, or none when it has it already, or has
    /// no metadata of ours to put it in.
    ///
    /// # Errors
    /// The definition is not XML.
    pub fn on(definition: &str) -> miette::Result<Option<String>> {
        let document = roxmltree::Document::parse(definition).into_diagnostic()?;
        let ours = |tag: &'static str| {
            document
                .descendants()
                .find(move |node| node.has_tag_name((Names::NAMESPACE, tag)))
        };
        let (Some(machine), None) = (ours("machine"), ours("service")) else {
            return Ok(None);
        };
        let Some(last) = machine.last_element_child() else {
            return Ok(None);
        };
        let at = last.range().end;
        let (before, after) = definition.split_at(at);
        let mark = format!("<service xmlns='{}'>true</service>", Names::NAMESPACE);
        Ok(Some(format!("{before}{mark}{after}")))
    }
}
