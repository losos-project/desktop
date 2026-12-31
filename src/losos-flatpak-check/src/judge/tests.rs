use serde::Deserialize as _;
use serde_json::{Value, json};

use super::*;

fn functions(names: &[&str]) -> Vec<Function> {
    names
        .iter()
        .map(|name| Function::named(name.as_bytes()).unwrap())
        .collect()
}

/// One as the facts have it.
fn elf(facts: &Value) -> Elf {
    Elf::deserialize(facts).unwrap()
}

fn file(path: &str, kind: Kind, needed: &[&str], provides: &[&str]) -> Elf {
    let soname = (kind == Kind::Library).then_some(path);
    elf(
        &json!({ "path": path, "kind": kind, "soname": soname, "needed": needed, "provides": provides }),
    )
}

fn problems(preload: &[&str], files: &[Elf]) -> Vec<Problem> {
    let preload = Preload {
        provides: functions(preload),
        versions: vec!["GLIBC_2.25".to_owned()],
    };
    let app = json!({
        "name": "app/org.example.App/x86_64/stable",
        "commit": "",
        "runtime": "",
        "preloads": false,
        "files": files,
    });
    preload
        .judge(&App::deserialize(&app).unwrap())
        .problems()
        .to_vec()
}

/// Firefox: `malloc` and most operators are the program's, and the
/// aligned `new` it lacks came from libstdc++.
#[test]
fn a_browser_breaks_only_when_the_preload_has_operators() {
    let browser = || {
        vec![file(
            "firefox",
            Kind::Program,
            &[],
            &["malloc", "free", "_Znwm"],
        )]
    };
    let aligned = "_ZnwmSt11align_val_t";
    assert_eq!(
        problems(&["malloc", "free", "aligned_alloc"], &browser()),
        []
    );
    assert_eq!(
        problems(&["malloc", "free", "_Znwm", aligned], &browser()),
        [Problem::TakesOver {
            program: "firefox".to_owned(),
            function: aligned.to_owned(),
        }]
    );
}

#[test]
fn a_linked_allocator_must_take_back_what_it_gives_out() {
    let game = |operators: &[&str]| {
        let all = [&["malloc", "free"], operators].concat();
        vec![
            file("game", Kind::Program, &["libengine.so"], &[]),
            file("libengine.so", Kind::Library, &["libtcmalloc.so"], &[]),
            file("libtcmalloc.so", Kind::Library, &[], &all),
        ]
    };
    assert_eq!(
        problems(&["malloc", "free"], &game(&["_Znwm", "_ZdlPv"])),
        []
    );
    assert_eq!(
        problems(&["malloc", "free"], &game(&["_Znwm"])),
        [Problem::Mixes {
            library: "libtcmalloc.so".to_owned(),
            function: "_Znwm".to_owned(),
        }]
    );
}

/// ART: its own `new` calls `malloc`, and the sized `delete` it lacks is the
/// linked allocator's.
#[test]
fn a_program_with_some_operators_mixes_two_heaps() {
    let art = |own: &[&str]| {
        let all = ["malloc", "free", "_Znwm", "_ZdlPv", "_ZdlPvm"];
        vec![
            file("art", Kind::Program, &["libmimalloc.so"], own),
            file("libmimalloc.so", Kind::Library, &[], &all),
        ]
    };
    assert_eq!(problems(&["malloc", "free"], &art(&[])), []);
    assert_eq!(
        problems(&["malloc", "free"], &art(&["_Znwm", "_ZdlPv"])),
        [Problem::Mixes {
            library: "libmimalloc.so".to_owned(),
            function: "_Znwm".to_owned(),
        }]
    );
}

#[test]
fn a_c_library_of_the_apps_own_must_be_new_enough() {
    let libc = |versions: &[&str]| {
        vec![elf(&json!({
            "path": "lib/libc.so.6",
            "kind": Kind::Library,
            "soname": "libc.so.6",
            "libc": versions,
        }))]
    };
    assert_eq!(
        problems(&["malloc"], &libc(&["GLIBC_2.17", "GLIBC_2.25"])),
        []
    );
    assert!(matches!(
        problems(&["malloc"], &libc(&["GLIBC_2.17"]))[..],
        [Problem::OldLibc { .. }]
    ));
}
