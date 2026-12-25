//! What the host reads about a machine from its libvirt definition.

/// The vsock address and the template of a machine, from its libvirt
/// definition: the `<cid>` libvirt gave it, and the template losos-machine recorded in
/// its `<metadata>` (`<pm:template name='losos-boxes' .../>`), under
/// whatever prefix libvirt writes the namespace with.
pub fn machine_cid_and_template(xml: &str) -> (Option<u32>, Option<&str>) {
    let attribute = |element: &str, name: &str| -> Option<&str> {
        let start = xml.find(element)? + element.len();
        let rest = &xml[start..];
        let rest = &rest[..rest.find('>')?];
        let value = &rest[rest.find(&format!("{name}="))? + name.len() + 1..];
        let quote = value.chars().next().filter(|q| *q == '\'' || *q == '"')?;
        let value = &value[1..];
        Some(&value[..value.find(quote)?])
    };
    let cid = attribute("<cid ", "address").and_then(|a| a.parse().ok());
    let template = attribute(":template ", "name").or_else(|| attribute("<template ", "name"));
    (cid, template)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_machines_address_and_template() {
        // Abridged from `virsh dumpxml` of a running machine losos-machine made.
        let xml = "<domain type='qemu' id='1'>\n  <name>boxes</name>\n  <metadata>\n    \
                   <pm:machine xmlns:pm=\"https://losos-project.github.io/xmlns/pm-machine/1\">\n      \
                   <pm:label>green</pm:label>\n      \
                   <pm:template name='losos-boxes' digest='0123abcd'/>\n    \
                   </pm:machine>\n  </metadata>\n  <devices>\n    \
                   <vsock model='virtio'>\n      <cid auto='yes' address='3'/>\n    </vsock>\n";
        assert_eq!(
            machine_cid_and_template(xml),
            (Some(3), Some("losos-boxes"))
        );
        let other = xml.replace("pm:", "ns0:").replace("'3'", "'17'");
        assert_eq!(
            machine_cid_and_template(&other),
            (Some(17), Some("losos-boxes"))
        );
        // Not running, so no address; made from a CD, so no template.
        assert_eq!(
            machine_cid_and_template("<domain><name>win</name></domain>"),
            (None, None)
        );
    }
}
