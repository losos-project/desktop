use super::*;

fn functions(names: &[&str]) -> Vec<Function> {
    names
        .iter()
        .map(|name| Function::named(name.as_bytes()).unwrap())
        .collect()
}

fn file(path: &str, kind: Kind, needed: &[&str], provides: &[&str]) -> Elf {
    Elf {
        path: path.to_owned(),
        kind,
        soname: (kind == Kind::Library).then(|| path.to_owned()),
        needed: needed.iter().map(|&name| name.to_owned()).collect(),
        provides: functions(provides),
        imports: Vec::new(),
        libc: Vec::new(),
    }
}

fn problems(preload: &[&str], files: Vec<Elf>) -> Vec<Problem> {
    let preload = Preload {
        provides: functions(preload),
        versions: vec!["GLIBC_2.25".to_owned()],
    };
    let app = App {
        name: "app/org.example.App/x86_64/stable".to_owned(),
        commit: String::new(),
        runtime: String::new(),
        preloads: false,
        files,
    };
    preload.judge(&app).problems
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
        problems(&["malloc", "free", "aligned_alloc"], browser()),
        []
    );
    assert_eq!(
        problems(&["malloc", "free", "_Znwm", aligned], browser()),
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
        problems(&["malloc", "free"], game(&["_Znwm", "_ZdlPv"])),
        []
    );
    assert_eq!(
        problems(&["malloc", "free"], game(&["_Znwm"])),
        [Problem::Mixes {
            library: "libtcmalloc.so".to_owned(),
            function: "_Znwm".to_owned(),
        }]
    );
}

#[test]
fn a_c_library_of_the_apps_own_must_be_new_enough() {
    let libc = |versions: &[&str]| {
        let mut libc = file("lib/libc.so.6", Kind::Library, &[], &[]);
        libc.soname = Some("libc.so.6".to_owned());
        libc.libc = versions.iter().map(|&version| version.to_owned()).collect();
        vec![libc]
    };
    assert_eq!(
        problems(&["malloc"], libc(&["GLIBC_2.17", "GLIBC_2.25"])),
        []
    );
    assert!(matches!(
        problems(&["malloc"], libc(&["GLIBC_2.17"]))[..],
        [Problem::OldLibc { .. }]
    ));
}
