use serde::Deserialize as _;
use serde_json::json;

use super::*;

#[test]
fn engines_are_known_by_their_files() {
    let engines = |paths: &[&str]| {
        let file = |path| json!({ "path": path, "kind": "library" });
        let files: Vec<_> = paths.iter().map(file).collect();
        let app = json!({
            "name": "app/org.example.App/x86_64/stable",
            "commit": "",
            "runtime": "",
            "preloads": false,
            "files": files,
        });
        Engine::all(&App::deserialize(&app).unwrap())
    };
    assert_eq!(engines(&["bin/paint", "lib/libluajit-5.1.so.2"]), []);
    assert_eq!(
        engines(&["lib/app/libcoreclr.so", "lib/app/libclrjit.so"]),
        [Engine::Dotnet]
    );
    assert_eq!(
        engines(&["lib/wine/x86_64-unix/ntdll.so", "lib/libmonosgen-2.0.so.1"]),
        [Engine::Mono, Engine::Wine]
    );
    assert_eq!(
        engines(&["jre/lib/server/libjvm.so", "bin/qemu-system-x86_64"]),
        [Engine::Java, Engine::Qemu]
    );
}
