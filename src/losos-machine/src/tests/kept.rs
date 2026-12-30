//! What is written here is what the machines' keeper reads.

use losos_machine_keeper::{Keeper, Store, Volumes};
use tempfile::TempDir;

use super::xml::{cd, render, spec, template};
use crate::{Firmware, ServiceMark, Source, Spec, System};

/// The definition of `spec`, once the keeper has read it and found nothing in
/// it that takes a password.
fn kept(spec: &Spec) -> String {
    let folder = TempDir::new().unwrap();
    let keeper = Keeper::at(Store::under(folder.path()), Volumes::default());
    let xml = render(spec).unwrap();
    let proposal = keeper.propose(&xml).unwrap();
    assert_eq!(
        proposal.wants().beyond(proposal.before()),
        Vec::<&str>::new()
    );
    assert!(proposal.wants().reserved().is_empty());
    xml
}

#[test]
fn every_kind_of_machine_is_kept_without_a_password() {
    let mut from_template = spec("x86_64", true, Source::Template(template(Firmware::Uefi)));
    kept(&from_template);
    from_template.render_node = Some("/dev/dri/renderD128".into());
    kept(&from_template);
    kept(&spec(
        "x86_64",
        false,
        Source::Template(template(Firmware::Bios)),
    ));
    for system in [System::Linux, System::Windows] {
        let media = vec![cd("one"), cd("two")];
        kept(&spec("x86_64", true, Source::Installer { system, media }));
    }
}

#[test]
fn only_root_marks_a_machine_as_the_systems() {
    let xml = kept(&spec(
        "x86_64",
        true,
        Source::Template(template(Firmware::Uefi)),
    ));
    let marked = ServiceMark::on(&xml).unwrap().unwrap();
    let keeper = Keeper::default();
    assert!(
        !keeper
            .propose(&marked)
            .unwrap()
            .wants()
            .reserved()
            .is_empty()
    );
    // Once is enough.
    assert_eq!(ServiceMark::on(&marked).unwrap(), None);
    assert_eq!(ServiceMark::on("<domain/>").unwrap(), None);
}
