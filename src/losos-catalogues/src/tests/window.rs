use crate::winget::window::Window;

/// A package: its name, its tags, whether Windows lists it and whether it
/// adds a command.
struct Package(&'static str, &'static [&'static str], bool, bool);

impl Package {
    fn is_app(&self) -> bool {
        let Self(name, tags, listed, commands) = *self;
        let tags = tags.iter().map(|tag| (*tag).to_owned()).collect();
        Window {
            name,
            tags,
            listed,
            commands,
        }
        .is_app()
    }
}

#[test]
fn apps_are_told_from_programs_without_a_window() {
    let apps = [
        Package("Mozilla Firefox", &["browser"], true, false),
        Package("Windows Terminal", &["terminal"], true, true),
        Package("Visual Studio Code", &["editor"], true, true),
        Package("CPU-Z", &[], false, false),
        Package("ripgrep-gui", &["gui", "rust"], false, true),
    ];
    for app in apps {
        assert!(app.is_app(), "{}", app.0);
    }
    let others = [
        Package("ripgrep", &["cli"], false, true),
        Package("Node.js", &["runtime"], true, false),
        Package("Rust", &["programming-language"], true, true),
        Package("jq", &[], false, true),
        Package("Helm", &["kubernetes"], false, true),
        Package("NVIDIA Graphics Driver", &[], true, false),
    ];
    for other in others {
        assert!(!other.is_app(), "{}", other.0);
    }
}
