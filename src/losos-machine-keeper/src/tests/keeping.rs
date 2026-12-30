//! Keeping definitions: whose they are, and what they may not do.

use tempfile::TempDir;

use super::Kept;
use crate::{Error, Keeper, Name, Store, Volumes, definition::Definition};

/// A keeper whose files are a test's own.
pub struct Desk {
    pub folder: TempDir,
    pub keeper: Keeper,
}

impl Desk {
    pub fn new() -> Desk {
        let folder = TempDir::new().unwrap();
        let store = Store::under(&folder.path().join("definitions"));
        let volumes = Volumes::under(&folder.path().join("images"));
        let keeper = Keeper::at(store, volumes);
        Desk { folder, keeper }
    }

    fn define(&self, xml: &str) -> Result<Name, Error> {
        let proposal = self.keeper.propose(xml)?;
        self.keeper.define(&proposal)?;
        Ok(proposal.name().clone())
    }
}

fn small() -> &'static str {
    "<domain type='kvm'>
  <name>small one</name>
  <memory unit='MiB'>512</memory>
  <vcpu>1</vcpu>
  <os><type arch='x86_64' machine='q35'>hvm</type></os>
  <devices>
    <disk type='volume' device='disk'>
      <driver name='qemu' type='qcow2'/>
      <source pool='default' volume='small.qcow2'/>
      <target dev='vda' bus='virtio'/>
    </disk>
    <interface type='network'>
      <source network='default'/>
      <model type='virtio'/>
    </interface>
  </devices>
</domain>"
}

#[test]
fn a_machine_keeps_its_uuid_and_mac() {
    let desk = Desk::new();
    let name = desk.define(small()).unwrap();
    let first = desk.keeper.store().read(&name).unwrap();
    let machine = Definition::read(&first).unwrap();
    assert!(machine.uuid().is_some() && machine.macs().count() == 1);
    // Made again from the same text, which names neither.
    desk.define(small()).unwrap();
    assert_eq!(desk.keeper.store().read(&name).unwrap(), first);
}

#[test]
fn two_machines_do_not_share_an_address() {
    let desk = Desk::new();
    let name = desk.define(small()).unwrap();
    let first = desk.keeper.store().read(&name).unwrap();
    let copy = first.replace("small one", "another");
    assert!(matches!(desk.define(&copy), Err(Error::Conflict(_))));
}

#[test]
fn a_change_between_asking_and_keeping_is_no_change() {
    let desk = Desk::new();
    let late = desk.keeper.propose(small()).unwrap();
    desk.define(small()).unwrap();
    assert!(matches!(desk.keeper.define(&late), Err(Error::Conflict(_))));
}

#[test]
fn a_disk_in_use_stays() {
    let desk = Desk::new();
    let image = desk.folder.path().join("image");
    std::fs::write(
        &image,
        [vec![7; 100], vec![0; 200_000], vec![7; 5]].concat(),
    )
    .unwrap();
    let open = || std::fs::File::open(&image).unwrap().into();
    desk.keeper.volumes().import("small.qcow2", open()).unwrap();
    assert!(desk.keeper.volumes().import("small.qcow2", open()).is_err());
    let kept = desk.folder.path().join("images/small.qcow2");
    assert_eq!(std::fs::read(kept).unwrap(), std::fs::read(&image).unwrap());
    let name = desk.define(small()).unwrap();
    assert!(desk.keeper.delete_volume("small.qcow2").is_err());
    desk.keeper.store().forget(&name).unwrap();
    desk.keeper.delete_volume("small.qcow2").unwrap();
    assert_eq!(desk.keeper.volumes().list().unwrap(), []);
}

#[test]
fn what_is_the_computers_is_named() {
    let desk = Desk::new();
    let plain = desk.keeper.propose(small()).unwrap();
    assert!(plain.wants().given().is_empty() && plain.wants().reserved().is_empty());
    let volume = "<source pool='default' volume='small.qcow2'/>";
    let whole = small().replace(volume, "<source dev='/dev/sda'/>");
    let to_read = whole.replace("<source dev", "<readonly/><source dev");
    desk.define(&to_read).unwrap();
    let more = desk.keeper.propose(&whole).unwrap();
    assert_eq!(more.wants().beyond(more.before()), ["the disk /dev/sda"]);
    let gaming = desk.keeper.propose(Kept::gaming()).unwrap();
    let given: Vec<_> = gaming.wants().given().iter().collect();
    assert!(
        given.iter().any(|one| one.starts_with("the device 0000:")),
        "{given:?}"
    );
    // Out of the folder of disks is no volume.
    for escape in ["../../etc/shadow", ".hidden", "a/b"] {
        let out = small().replace("small.qcow2", escape);
        assert!(desk.keeper.propose(&out).is_err(), "{escape}");
    }
    let up = small().replace(volume, "<source file='/var/lib/libvirt/images/../x'/>");
    assert!(!desk.keeper.propose(&up).unwrap().wants().given().is_empty());
}

#[test]
fn a_name_is_its_units_and_back() {
    for name in ["work", "Windows 11", "a-b_c.d", "č"] {
        let name = Name::new(name).unwrap();
        assert_eq!(Name::of_instance(&name.instance()).unwrap(), name);
    }
    assert_eq!(
        Name::new("Win-11 a").unwrap().instance(),
        "Win\\x2d11\\x20a"
    );
    for name in ["", ".", "..", "a/b", "a\nb"] {
        assert!(Name::new(name).is_err());
    }
}
