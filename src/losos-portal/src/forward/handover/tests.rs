//! Answers that hand a machine's app files, with a relay that has one.

use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::thread;

use super::*;
use crate::{read_json, send_stream, write_json, Reply, Request};

/// A folder for a test's copies, removed when this is dropped.
struct Copies(PathBuf);

impl Copies {
    fn new(name: &str) -> Copies {
        let dir = format!("losos-portal-handover-{name}-{}", std::process::id());
        Copies(std::env::temp_dir().join(dir))
    }

    /// The `image` an app gets when the person's picture is `picture`, from a
    /// relay that answers with `bytes` or refuses.
    fn image(&self, picture: &str, bytes: Option<&'static [u8]>) -> String {
        let staging = Staging::at(self.0.clone()).unwrap();
        let results = [("name", "Alice"), ("image", picture)]
            .map(|(key, value)| (key.to_owned(), OwnedValue::from(zvariant::Str::from(value))));
        let body = response_body(0, results.into()).unwrap();
        let method = "GetUserInformation";
        let answer = incoming(ACCOUNT, method, body, &staging, || Self::relay(bytes));
        let Some((0, results)) = response(&answer.unwrap()) else {
            panic!("no answer");
        };
        assert_eq!(*results["name"], Value::from("Alice"));
        String::try_from(results["image"].try_clone().unwrap()).unwrap()
    }

    fn relay(bytes: Option<&'static [u8]>) -> io::Result<UnixStream> {
        let (machine, mut relay) = UnixStream::pair()?;
        thread::spawn(move || {
            let Request::Fetch { path } = read_json(&mut relay).unwrap() else {
                panic!("not a fetch");
            };
            assert_eq!(path, "/home/a/face.png");
            let Some(mut bytes) = bytes else {
                return write_json(&mut relay, &Reply::failed("not picked")).unwrap();
            };
            let file = Reply {
                kind: Some("file".into()),
                ..Reply::ok()
            };
            write_json(&mut relay, &file).unwrap();
            send_stream(&mut relay, &mut bytes).unwrap();
        });
        Ok(machine)
    }
}

impl Drop for Copies {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn an_app_in_a_machine_gets_a_copy_of_the_accounts_picture() {
    let copies = Copies::new("copy");
    let image = copies.image("file:///home/a/face.png", Some(b"a face"));
    let copy = path_from_uri(&image).unwrap();
    assert!(copy.starts_with(&copies.0), "{image}");
    assert_eq!(std::fs::read(copy).unwrap(), b"a face");
}

#[test]
fn an_account_without_a_picture_is_still_an_answer() {
    let copies = Copies::new("none");
    assert_eq!(copies.image("", None), "");
    // Nor does a picture that cannot be fetched take the names with it.
    assert_eq!(copies.image("file:///home/a/face.png", None), "");
}
