use std::os::fd::AsFd;

use super::{Request, Stretch};

/// `struct udmabuf_create_list` of the kernel's `linux/udmabuf.h`.
#[test]
fn the_request_is_the_kernels() {
    let file = std::fs::File::open("/dev/null").unwrap();
    let stretches = [Stretch::new(1 << 33, 2 << 20), Stretch::new(0, 4096)];
    let Request(words) = Request::new(file.as_fd(), &stretches).unwrap();
    assert_eq!(words.len(), 7);
    assert_eq!(words[0], 2 << 32 | 1);
    assert_eq!(words[1], words[4]);
    assert_eq!(words[2..4], [1 << 33, 2 << 20]);
    assert_eq!(words[5..], [0, 4096]);
}
