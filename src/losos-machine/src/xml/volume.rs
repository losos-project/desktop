//! The volumes a machine is made of.

use crate::{DiskFormat, Xml};

/// A storage volume's definition.
pub struct VolumeXml;

impl VolumeXml {
    /// A volume of `bytes` in `format`, of which the first bytes are about to
    /// be overwritten by an upload, or of which a machine will write the rest.
    #[must_use]
    pub fn plain(name: &str, bytes: u64, format: DiskFormat) -> String {
        format!(
            "<volume>
  <name>{}</name>
  <capacity unit='bytes'>{bytes}</capacity>
  <target><format type='{}'/></target>
</volume>
",
            Xml::escape(name),
            format.name()
        )
    }

    /// A qcow2 volume of `bytes` that reads what it has not written from the
    /// volume at `backing_path`, in `backing`'s format.
    #[must_use]
    pub fn layer(name: &str, bytes: u64, backing_path: &str, backing: DiskFormat) -> String {
        format!(
            "<volume>
  <name>{}</name>
  <capacity unit='bytes'>{bytes}</capacity>
  <target><format type='qcow2'/></target>
  <backingStore>
    <path>{}</path>
    <format type='{}'/>
  </backingStore>
</volume>
",
            Xml::escape(name),
            Xml::escape(backing_path),
            backing.name()
        )
    }
}
