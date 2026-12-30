use super::*;

#[test]
fn the_first_directory_with_the_library_wins() {
    let root = env::temp_dir().join(format!("danube-gpc-test-{}", std::process::id()));
    let (empty, full) = (root.join("empty"), root.join("full"));
    std::fs::create_dir_all(&empty).unwrap();
    std::fs::create_dir_all(&full).unwrap();
    std::fs::write(full.join(Gpc::library()), b"").unwrap();
    let found = Gpc::first_with_library([root.join("missing"), empty, full.clone()]);
    assert_eq!(found, full.canonicalize().ok());
    assert_eq!(Gpc::first_with_library([root.join("missing")]), None);
    std::fs::remove_dir_all(&root).unwrap();
}
