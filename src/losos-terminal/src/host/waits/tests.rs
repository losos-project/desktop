use std::io::{Read, Write};
use std::os::fd::OwnedFd;

use super::*;

fn request(words: &[&str]) -> Request {
    let words = words.iter().map(|&word| word.to_owned()).collect();
    let variables = [
        ("LANG", "sk_SK.UTF-8"),
        ("LANGUAGE", "../../tmp/evil"),
        ("LD_PRELOAD", "/tmp/evil.so"),
    ];
    let variables = variables.map(|(name, value)| (name.into(), value.into()));
    Request::new("sh", words, "/".into(), variables.into_iter())
}

/// The files of a program, and what it writes.
fn files() -> (Files, std::io::PipeReader) {
    let (output, theirs) = std::io::pipe().unwrap();
    let null = || OwnedFd::from(std::fs::File::open("/dev/null").unwrap());
    (Files::from([null(), theirs.into(), null()]), output)
}

#[test]
fn a_command_has_the_callers_files_and_not_its_environment() {
    let (caller, _theirs) = UnixStream::pair().unwrap();
    let waits = Waits::of(&caller).unwrap();
    let (files, mut output) = files();
    let script = "echo $LANG $PAGER ${LANGUAGE-none} ${LD_PRELOAD-none}; pwd; exit 7";
    let request = request(&["-c", script]);
    let reply = waits.run(Path::new("/bin/sh"), Path::new("/usr"), &request, files);
    assert!(matches!(reply.unwrap(), Reply::Ended(7)));
    let mut said = String::new();
    output.read_to_string(&mut said).unwrap();
    assert_eq!(said, "sk_SK.UTF-8 cat none none\n/usr\n");
}

#[test]
fn it_ends_when_nobody_waits_any_more() {
    let (caller, mut theirs) = UnixStream::pair().unwrap();
    let waits = Waits::of(&caller).unwrap();
    let (files, mut output) = files();
    let run = waits.clone();
    let runs = thread::spawn(move || {
        let request = request(&["-c", "echo runs; sleep 60"]);
        run.run(Path::new("/bin/sh"), Path::new("/"), &request, files)
    });
    output.read_exact(&mut [0; 5]).unwrap();
    assert!(!waits.over());
    theirs.write_all(&[0]).unwrap();
    assert!(matches!(runs.join().unwrap().unwrap(), Reply::Ended(143)));
    assert!(waits.over());
}
