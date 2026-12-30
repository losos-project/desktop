use super::*;

#[test]
fn adds_up_the_systems_parts() {
    let folder = std::env::temp_dir().join(format!("apple-systems-setup-{}", std::process::id()));
    let places = Places::under(&folder);
    places.make().unwrap();
    let read = || fs::read_to_string(places.progress()).unwrap();
    Setup::follow(&places, "step system\nprogress 500 2\n".as_bytes());
    assert_eq!(read(), "500");
    assert_eq!(
        Setup::progress("progress 14487942246 9"),
        Some(14_487_942_246)
    );
    assert_eq!(Setup::progress("step cryptex"), None);
    fs::remove_dir_all(folder).unwrap();
}
