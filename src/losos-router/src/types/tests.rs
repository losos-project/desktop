use std::fs;

use super::*;

fn types(folder: &Path) -> Types {
    let mime = folder.join("share/mime");
    fs::create_dir_all(&mime).unwrap();
    let globs = "# comment\n50:text/markdown:*.md\n50:application/gzip:*.gz\n\
                 50:application/x-compressed-tar:*.tar.gz\n10:text/x-readme:readme*\n\
                 50:application/vnd.openxmlformats-officedocument.wordprocessingml.document:*.docx\n";
    fs::write(mime.join("globs2"), globs).unwrap();
    let parents = "text/markdown text/plain\n\
                   application/vnd.openxmlformats-officedocument.wordprocessingml.document application/zip\n";
    fs::write(mime.join("subclasses"), parents).unwrap();
    fs::write(mime.join("aliases"), "text/x-markdown text/markdown\n").unwrap();
    Types::known(&Places::within(folder))
}

#[test]
fn a_name_tells_the_type() {
    let folder = std::env::temp_dir().join(format!("losos-router-types-{}", std::process::id()));
    let types = types(&folder);
    let named = |name| types.named(name);
    assert_eq!(named("Notes.MD").as_deref(), Some("text/markdown"));
    assert_eq!(
        named("a.tar.gz").as_deref(),
        Some("application/x-compressed-tar")
    );
    assert_eq!(named(".md"), None);
    assert_eq!(named("notes"), None);
    assert_eq!(
        types.line_of("text/x-markdown"),
        ["text/markdown", "text/plain"]
    );

    let note = folder.join("a.md");
    fs::write(&note, "# Title\n").unwrap();
    assert_eq!(types.of(&note).as_deref(), Ok("text/markdown"));
    assert_eq!(types.of(&folder).as_deref(), Ok("inode/directory"));
    // A package is one whatever it is called.
    fs::write(&note, b"!<arch>\ndebian-binary   ").unwrap();
    assert_eq!(
        types.of(&note).as_deref(),
        Ok("application/vnd.debian.binary-package")
    );
    fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn archives_are_told_by_their_types() {
    for kind in [
        "application/x-compressed-tar",
        "application/gzip",
        "application/x-bzip2",
        "application/vnd.rar",
        "application/x-7z-compressed",
        "application/zstd",
    ] {
        assert!(Types::is_packed(kind), "{kind}");
    }
    for kind in ["application/pdf", "application/x-starcalc", "text/x-tar"] {
        assert!(!Types::is_packed(kind), "{kind}");
    }
}
