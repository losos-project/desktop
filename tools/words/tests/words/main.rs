//! From the text in the code to its translations, and what is kept out.

use std::path::{Path, PathBuf};
use std::process::Command;

use words::{Answer, Catalogue, Language, Line, Literal, Sources, Task};

mod shared;

/// A repository of its own for a test.
struct Repository(PathBuf);

impl Repository {
    fn new(name: &str, files: &[(&str, &str)]) -> Self {
        let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
        let _ = std::fs::remove_dir_all(&folder);
        for (path, text) in files {
            let path = folder.join(path);
            std::fs::create_dir_all(path.parent().expect("a folder")).expect("a folder");
            std::fs::write(path, text).expect("a file");
        }
        for arguments in [&["init", "--quiet"][..], &["add", "--all"]] {
            let git = Command::new("git")
                .arg("-C")
                .arg(&folder)
                .args(arguments)
                .status();
            assert!(git.expect("git").success());
        }
        Self(folder)
    }

    fn task(&self, most: usize) -> Task {
        let languages = Language::all(["en_GB.UTF-8", "sk_SK", "pt_BR", "sk_SK"]);
        let sources = Sources::read(&self.0).expect("sources");
        Task::next(
            &sources,
            &Catalogue::of(&self.0),
            &languages,
            &["first"],
            most,
        )
    }

    fn land(&self, answer: &str) -> String {
        let answer = Answer::to(self.task(100), answer);
        let sources = Sources::read(&self.0).expect("sources");
        answer
            .land(&sources, &Catalogue::of(&self.0))
            .expect("written")
    }

    fn read(&self, path: &str) -> String {
        std::fs::read_to_string(self.0.join(path)).unwrap_or_default()
    }
}

fn two_crates(name: &str) -> Repository {
    Repository::new(
        name,
        &[
            ("crates/app/Cargo.toml", ""),
            (
                "crates/app/src/main.rs",
                "// t!(\"Not this\")\nlet a = t!(\"Delete %{name}?\", name);\nformat!(\"Nor this\");\n",
            ),
            ("crates/app/src/tests.rs", "t!(\"Nor that\")"),
            (
                "crates/app/data/app.desktop",
                "[Desktop Entry]\nName=Files\nExec=app\n",
            ),
            ("crates/first/Cargo.toml", ""),
            (
                "crates/first/src/lib.rs",
                "derisk_words::t!(\n    \"One \\\n     line\"\n);\nmark!(\"Say \\\"yes\\\"\")",
            ),
            (
                "locales/first/sk.toml",
                "\"Gone\" = \"Preč\"\n\"One line\" = \"Jeden riadok\"\n",
            ),
        ],
    )
}

#[test]
fn a_locale_reads_one_translation() {
    let all = Language::all(["en_US", "de_AT", "de_DE", "pt_PT.UTF-8/UTF-8", "zh_TW", "C"]);
    let tags: Vec<_> = all.iter().map(Language::tag).collect();
    assert_eq!(tags, ["de", "pt-PT", "zh-TW"]);
}

#[test]
fn a_literal_ends_at_its_quote() {
    let literal = Literal::at(r#""a \"b\" \u{2026}", c"#).expect("a literal");
    assert_eq!(literal.into_parts(), ("a \"b\" …".to_owned(), ", c"));
    assert_eq!(Literal::at("name"), None);
}

#[test]
fn a_line_has_a_key_and_a_text() {
    assert_eq!(
        Line::of("3 = \"Áno\" # yes"),
        Line::Value("3".into(), "Áno".into())
    );
    assert_eq!(
        Line::of("3 = 'a \"b\"'"),
        Line::Value("3".into(), "a \"b\"".into())
    );
    assert_eq!(Line::of("[sk]"), Line::Table("sk"));
    assert_eq!(Line::of("# 3 = nothing"), Line::Other);
}

#[test]
fn the_first_areas_come_before_the_others() {
    let task = two_crates("first").task(100);
    let items = task.clone().into_items();
    let texts: Vec<_> = items
        .iter()
        .map(|item| (item.language().tag(), item.english()))
        .collect();
    assert_eq!(
        texts,
        [
            ("pt-BR", "One line"),
            ("pt-BR", "Say \"yes\""),
            ("sk", "Say \"yes\""),
            ("sk", "Files"),
            ("sk", "Delete %{name}?"),
            ("pt-BR", "Files"),
            ("pt-BR", "Delete %{name}?"),
        ]
    );
    assert_eq!(Task::of(&task.to_string()), task);
    assert_eq!(two_crates("few").task(2).into_items().len(), 2);
}

#[test]
fn good_translations_are_put_in_and_old_ones_taken_out() {
    let repository = two_crates("land");
    let said =
        repository.land("[pt-BR]\n3 = \"Povedz \\\"áno\\\"\"\n4 = \"Súbory\"\n5 = \"Zmazať?\"\n");
    assert_eq!(
        repository.read("locales/first/sk.toml"),
        "\"One line\" = \"Jeden riadok\"\n\"Say \\\"yes\\\"\" = \"Povedz \\\"áno\\\"\"\n"
    );
    assert_eq!(
        repository.read("locales/app/sk.toml"),
        "\"Files\" = \"Súbory\"\n"
    );
    assert!(said.contains("- sk: 2 of 3 texts"), "{said}");
    assert!(
        said.contains("- sk, \"Delete %{name}?\": does not have the same %{names}"),
        "{said}"
    );
}

#[test]
fn a_crate_may_have_its_own_translations() {
    let files = [
        ("crates/first/Cargo.toml", ""),
        ("crates/first/src/lib.rs", "t!(\"Close\")"),
        ("crates/first/locales/de.toml", ""),
    ];
    let repository = Repository::new("own", &files);
    repository.land("1 = \"Zavrieť\"");
    let sk = "crates/first/locales/sk.toml";
    let pt = "crates/first/locales/pt-BR.toml";
    assert_eq!(
        repository.read(sk) + &repository.read(pt),
        "\"Close\" = \"Zavrieť\"\n"
    );
}

#[test]
fn a_translation_says_what_the_text_says() {
    let long = "Kopírovať ".repeat(9);
    let ok = |english, text| Answer::fault(english, text).is_none();
    assert!(ok("Copy %{a} to %{b}", "Kopírovať do %{b} súbor %{a}"));
    assert!(!ok("Copy %{a}", "Kopírovať %{a} %{b}"));
    assert!(!ok("Copy", "Kopírovať z https://example.org"));
    assert!(!ok("Copy", "Kopírovať\u{202E}"));
    assert!(!ok("Copy", &long));
    assert!(!ok("Copy", ""));
}
