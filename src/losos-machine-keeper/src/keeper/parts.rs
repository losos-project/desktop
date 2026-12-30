//! What a keeper keeps the machines in.

use std::sync::Mutex;

use crate::{Keeper, Store, Volumes};

impl Keeper {
    /// One whose files are at `store` and `volumes`.
    #[must_use]
    pub fn at(store: Store, volumes: Volumes) -> Keeper {
        let turn = Mutex::default();
        Keeper {
            store,
            volumes,
            turn,
        }
    }

    /// Their definitions.
    #[must_use]
    pub fn store(&self) -> &Store {
        &self.store
    }

    /// Their disks.
    #[must_use]
    pub fn volumes(&self) -> &Volumes {
        &self.volumes
    }
}
