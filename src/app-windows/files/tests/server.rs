//! The server, asked as sshfs asks it.

use std::{
    fs, io,
    os::unix::net::UnixStream,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
};

use app_windows_files::{Client, Server};

/// A folder of this test's own.
struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Self {
        let folder =
            std::env::temp_dir().join(format!("losos-files-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).expect("a folder");
        Self(folder)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn it_says_where_home_is() {
    let (here, there) = UnixStream::pair().expect("a pair");
    let server = thread::spawn(move || Server::serve(&there, &there));
    let home = Client::new(&here, &here).home().expect("a home");
    drop(here);
    assert_eq!(home, std::env::var("HOME").unwrap_or_default());
    server.join().expect("no panic").expect("a clean end");
}

#[test]
fn what_is_no_sftp_ends_it() {
    let served = Server::serve(&b"GET / HTTP/1.1\r\n\r\n"[..], io::sink());
    assert!(served.is_err());
}

/// With the real `sftp` of OpenSSH, where there is one.
#[test]
fn openssh_can_use_it() {
    let scratch = Scratch::new("openssh");
    let folder = scratch.path();
    fs::write(folder.join("a.txt"), vec![b'a'; 700_000]).expect("a file");
    let script = format!(
        "cd {0}\nget a.txt {0}/b.txt\nput {0}/b.txt c.txt\nmkdir sub\nrename c.txt sub/c.txt\n\
         ln -s a.txt link\nchmod 600 a.txt\nls -l sub\n",
        folder.display()
    );
    fs::write(folder.join("script"), script).expect("a script");
    let server = env!("CARGO_BIN_EXE_serve-files");
    let ran = Command::new("sftp")
        .args(["-b", "script", "-D", server])
        .current_dir(folder)
        .stdin(Stdio::null())
        .output();
    let Ok(ran) = ran else {
        eprintln!("no sftp here");
        return;
    };
    assert!(
        ran.status.success(),
        "{}",
        String::from_utf8_lossy(&ran.stderr)
    );
    let copied = fs::read(folder.join("sub/c.txt")).expect("the copy");
    assert_eq!(copied, vec![b'a'; 700_000]);
    let target = fs::read_link(folder.join("link")).expect("a link");
    assert_eq!(target, Path::new("a.txt"));
}
