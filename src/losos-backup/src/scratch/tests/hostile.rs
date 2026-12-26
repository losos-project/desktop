use super::*;

/// Every way in a repository's configuration to name a program, each of
/// which would leave a file: none does, and all of the work is there.
#[test]
fn runs_nothing_the_repository_names() {
    let Some(home) = Fixture::new("hostile", &[]) else {
        return;
    };
    let ran = home.dir.join("ran");
    fs::create_dir(&ran).unwrap();
    let mark = |name: &str| format!("touch {}/{name};", ran.display());
    let url = home.dir.join("box.git").display().to_string();
    let inner = home.repo.path.join("module");
    home.git(&["init", "-q", "-b", "main", "module"]);
    home.write("module/inside", "1");
    let inside = |args: &[&str]| git(&inner, args, &ident("pc")).unwrap();
    inside(&["add", "-A"]);
    inside(&["commit", "-q", "-m", "first"]);
    home.write("b.txt", "b");
    home.commit();
    let submodules = "[submodule \"module\"]\n\tpath = module\n\turl = ../module\n";
    home.write(".gitmodules", submodules);
    home.write(".gitattributes", "* filter=evil\n*.p filter=process\n");
    home.write("a.txt", "two");
    home.write("new.p", "new");
    home.write("module/inside", "2");
    inside(&["config", "core.fsmonitor", &mark("inner-fsmonitor")]);
    for name in ["pre-push", "post-index-change", "reference-transaction"] {
        let hook = home.repo.path.join(".git/hooks").join(name);
        let text = format!("#!/bin/sh\n{}\n", mark(name));
        home.write(&format!(".git/hooks/{name}"), &text);
        let mode = std::os::unix::fs::PermissionsExt::from_mode(0o755);
        fs::set_permissions(hook, mode).unwrap();
    }
    let ext = format!("ext::sh -c {}/address", mark("address").replace(' ', "% "));
    fs::write(
        home.dir.join("more"),
        format!("[core]\n\tfsmonitor = \"{}\"\n", mark("included")),
    )
    .unwrap();
    for (key, value) in [
        ("core.fsmonitor", mark("fsmonitor")),
        ("filter.evil.clean", format!("{} cat", mark("clean"))),
        ("filter.process.process", mark("process")),
        ("protocol.ext.allow", "always".into()),
        (&format!("url.{ext}.insteadOf"), url.clone()),
        ("submodule.recurse", "true".into()),
        ("push.recurseSubmodules", "on-demand".into()),
        ("core.sshCommand", mark("ssh")),
        ("include.path", home.dir.join("more").display().to_string()),
    ] {
        home.git(&["config", key, &value]);
    }

    let scratch = home.scratch();
    let commit = scratch.snapshot("pc").unwrap().unwrap();
    home.push(&scratch, &url, &commit);
    let files = [
        ".gitattributes",
        ".gitignore",
        ".gitmodules",
        "a.txt",
        "b.txt",
        "module",
        "new.p",
    ];
    assert_eq!(Fixture::files(&scratch, &commit), files);
    let left: Vec<_> = fs::read_dir(&ran).unwrap().flatten().collect();
    assert!(left.is_empty(), "{left:?}");

    // The same configuration has git itself run them, or this shows nothing.
    let _ = git(&home.repo.path, &["status"], &[]);
    let _ = git(&home.repo.path, &["ls-remote", &url], &[]);
    for name in ["included", "clean", "inner-fsmonitor", "address"] {
        assert!(ran.join(name).exists(), "{name} did not run");
    }
}
