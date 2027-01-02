use std::{env, fs};

use super::*;

#[test]
fn focus_is_on_while_anything_holds_it() {
    let process = std::process::id();
    let held = env::temp_dir().join(format!("losos-guest-sleep-focus-{process}"));
    let focus = Focus(held.clone());
    assert!(!focus.is_on());
    fs::create_dir_all(&held).unwrap();
    assert!(!focus.is_on());
    fs::write(held.join("fullscreen"), "").unwrap();
    assert!(focus.is_on());
    fs::remove_dir_all(held).unwrap();
}
