use super::Shared;

#[test]
fn the_kernels_count_is_read() {
    let info = "pos:\t0\nflags:\t02000002\nsize:\t4096\ncount:\t3\nexp_name:\tudmabuf\n";
    assert_eq!(Shared::count(info), Some(3));
    assert_eq!(Shared::count("pos:\t0\n"), None);
}
