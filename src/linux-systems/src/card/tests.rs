use std::{fs, path::Path};

use super::Card;

#[test]
fn the_first_card_that_draws_is_used() {
    let folder = std::env::temp_dir().join(format!("linux-systems-card-{}", std::process::id()));
    fs::create_dir_all(&folder).unwrap();
    assert!(Card::first(&folder).is_none());
    // Only a render node can be opened by a program that shows nothing.
    for node in ["card0", "renderD129", "renderD128"] {
        fs::write(folder.join(node), "").unwrap();
    }
    let arguments = Card::first(&folder).unwrap().arguments();
    fs::remove_dir_all(&folder).unwrap();
    let node = folder.join("renderD128");
    let screen = format!("egl-headless,rendernode={}", node.display());
    assert_eq!(arguments.last(), Some(&screen));
}

#[test]
fn a_pc_without_a_card_has_none() {
    assert!(Card::first(Path::new("/nowhere")).is_none());
}
