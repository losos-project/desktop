//! A text that more than one crate says.

use crate::Repository;

#[test]
fn a_text_of_two_crates_counts_for_both() {
    let repository = Repository::new(
        "shared",
        &[
            ("crates/app/Cargo.toml", ""),
            (
                "crates/app/src/main.rs",
                "t!(\"Only here\"); t!(\"Next\"); t!(\"Back\")",
            ),
            ("crates/first/Cargo.toml", ""),
            (
                "crates/first/src/lib.rs",
                "t!(\"Next\"); t!(\"Back\"); t!(\"Mine\")",
            ),
            ("locales/first/sk.toml", "\"Back\" = \"Späť\"\n"),
        ],
    );
    let task = repository.task(100).into_items();
    let texts: Vec<_> = task
        .iter()
        .map(|item| (item.language().tag(), item.english()))
        .collect();
    assert_eq!(
        texts,
        [
            ("pt-BR", "Next"),
            ("pt-BR", "Back"),
            ("pt-BR", "Mine"),
            ("sk", "Next"),
            ("sk", "Mine"),
            ("sk", "Only here"),
            ("pt-BR", "Only here"),
        ]
    );

    // "Back" was translated when `first` alone said it.
    repository.land("4 = \"Ďalej\"\n5 = \"Moje\"\n");
    assert_eq!(
        repository.read("locales/first/sk.toml"),
        "\"Back\" = \"Späť\"\n\"Mine\" = \"Moje\"\n"
    );
    assert_eq!(
        repository.read("locales/app/sk.toml"),
        "\"Next\" = \"Ďalej\"\n"
    );
}
