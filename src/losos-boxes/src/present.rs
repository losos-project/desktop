//! The boxes present on the network, and what each change to them means for
//! the entries on disk.

use std::collections::{BTreeMap, BTreeSet};

use crate::{Instance, LososBox};

/// The boxes present, by host, each with the instances that make it present.
/// A box is announced once per link and address family, and again as a
/// workstation, so it stays until the last of those is gone.
#[derive(Debug, Default)]
pub struct Boxes {
    boxes: BTreeMap<String, (LososBox, BTreeSet<Instance>)>,
    hosts: BTreeMap<Instance, String>,
}

/// What a change to [`Boxes`] means for the entries on disk.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Change {
    /// Write this box's entry, new or with something in it changed.
    Write(LososBox),
    /// Remove the entry with this file name.
    Remove(String),
}

impl Boxes {
    /// Records `instance` as showing `found`. A box already present keeps
    /// the version its own announcement gave when a workstation probe, which
    /// knows none, arrives later.
    /// [`Boxes::add`], but with every change it means: an instance that
    /// moved to another host takes the old host's entry with it when it was
    /// the last there, and the new host's entry is written besides.
    pub fn replace(&mut self, instance: Instance, found: LososBox) -> Vec<Change> {
        let mut changes = Vec::new();
        if self
            .hosts
            .get(&instance)
            .is_some_and(|previous| *previous != found.host)
        {
            changes.extend(self.remove(&instance));
        }
        changes.extend(self.add(instance, found));
        changes
    }

    pub fn add(&mut self, instance: Instance, found: LososBox) -> Option<Change> {
        if let Some(previous) = self.hosts.get(&instance) {
            if *previous != found.host {
                // The instance moved to another host: forget the old pairing.
                let change = self.remove(&instance);
                let added = self.add(instance, found);
                return added.or(change);
            }
        }
        self.hosts.insert(instance.clone(), found.host.clone());
        match self.boxes.get_mut(&found.host) {
            Some((current, instances)) => {
                instances.insert(instance);
                let merged = LososBox {
                    version: found.version.or_else(|| current.version.clone()),
                    ..found
                };
                (merged != *current).then(|| {
                    *current = merged.clone();
                    Change::Write(merged)
                })
            }
            None => {
                self.boxes.insert(
                    found.host.clone(),
                    (found.clone(), BTreeSet::from([instance])),
                );
                Some(Change::Write(found))
            }
        }
    }

    /// Forgets `instance`, and the box with it when it was the last.
    pub fn remove(&mut self, instance: &Instance) -> Option<Change> {
        let host = self.hosts.remove(instance)?;
        let (found, instances) = self.boxes.get_mut(&host)?;
        instances.remove(instance);
        if !instances.is_empty() {
            return None;
        }
        let file = found.file_name();
        self.boxes.remove(&host);
        Some(Change::Remove(file))
    }

    /// The boxes present, by host.
    pub fn iter(&self) -> impl Iterator<Item = &LososBox> {
        self.boxes.values().map(|(b, _)| b)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BOX_TYPE, WORKSTATION_TYPE};

    fn instance(name: &str, service_type: &str, family: i64) -> Instance {
        Instance {
            name: name.into(),
            service_type: service_type.into(),
            domain: "local".into(),
            ifindex: 2,
            family,
        }
    }

    fn mattbox(version: Option<&str>) -> LososBox {
        LososBox {
            host: "mattbox.local".into(),
            port: 80,
            version: version.map(str::to_owned),
        }
    }

    #[test]
    fn an_instance_that_moves_takes_the_old_entry_with_it() {
        let mut boxes = Boxes::default();
        let one = instance("mattbox", BOX_TYPE, 2);
        boxes.replace(one.clone(), mattbox(Some("v0.4.0")));
        let moved = LososBox {
            host: "otherbox.local".into(),
            port: 80,
            version: Some("v0.4.0".into()),
        };
        let changes = boxes.replace(one, moved.clone());
        assert_eq!(changes.len(), 2);
        assert!(matches!(&changes[0], Change::Remove(_)));
        assert_eq!(changes[1], Change::Write(moved));
    }

    #[test]
    fn a_box_stays_until_its_last_instance_goes() {
        let mut boxes = Boxes::default();
        let v4 = instance("mattbox", BOX_TYPE, 2);
        let v6 = instance("mattbox", BOX_TYPE, 10);
        let ws = instance("mattbox [00:11:22:33:44:55]", WORKSTATION_TYPE, 2);

        assert_eq!(
            boxes.add(v4.clone(), mattbox(Some("v0.4.0"))),
            Some(Change::Write(mattbox(Some("v0.4.0"))))
        );
        assert_eq!(boxes.add(v6.clone(), mattbox(Some("v0.4.0"))), None);
        // The workstation probe knows no version and keeps the announced one.
        assert_eq!(boxes.add(ws.clone(), mattbox(None)), None);
        assert_eq!(boxes.iter().count(), 1);

        assert_eq!(boxes.remove(&v4), None);
        assert_eq!(boxes.remove(&ws), None);
        assert_eq!(
            boxes.remove(&v6),
            Some(Change::Remove("losos-box-mattbox.local.desktop".into()))
        );
        assert_eq!(boxes.remove(&v6), None);
        assert_eq!(boxes.iter().count(), 0);
    }

    #[test]
    fn a_later_announcement_adds_the_version() {
        let mut boxes = Boxes::default();
        let ws = instance("mattbox [00:11:22:33:44:55]", WORKSTATION_TYPE, 2);
        assert_eq!(
            boxes.add(ws, mattbox(None)),
            Some(Change::Write(mattbox(None)))
        );
        assert_eq!(
            boxes.add(instance("mattbox", BOX_TYPE, 2), mattbox(Some("v0.5.0"))),
            Some(Change::Write(mattbox(Some("v0.5.0"))))
        );
    }
}
