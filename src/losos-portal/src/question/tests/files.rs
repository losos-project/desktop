//! The file chooser: a machine names files, and no places.

use super::*;

#[test]
fn a_machine_names_files_and_no_places() {
    let save = |method, machine, given: &[(&str, Value<'static>)]| {
        let fields = vec![Value::from("Save"), options(given)];
        ask(FILE_CHOOSER, method, machine, fields).map(|mut fields| fields.remove(4))
    };
    let files = |names: &[&str]| {
        let names = names.iter().map(|name| format!("{name}\0").into_bytes());
        [("files", Value::from(names.collect::<Vec<_>>()))]
    };
    let work = Some("work");
    let good = files(&["a.txt", "ü b..txt"]);
    assert_eq!(save("SaveFiles", work, &good).unwrap(), options(&good));
    for bad in ["../x", "a/b", "/x", "..", ".", "", ".bashrc"] {
        let given = files(&["a.txt", bad]);
        assert!(save("SaveFiles", work, &given).is_err(), "{bad}");
        assert!(save("SaveFiles", None, &given).is_ok(), "{bad}");
    }
    // The person sees this one, so it may be hidden or empty.
    for (name, taken) in [("a.txt", true), (".env", true), ("", true), ("../x", false)] {
        let given = [("current_name", Value::from(name))];
        assert_eq!(save("SaveFile", work, &given).is_ok(), taken, "{name}");
    }
    let places = [
        (
            "current_folder",
            Value::from(b"/home/alice/.config\0".to_vec()),
        ),
        (
            "current_file",
            Value::from(b"/home/alice/.bashrc\0".to_vec()),
        ),
    ];
    assert_eq!(save("OpenFile", work, &places).unwrap(), options(&[]));
    assert_eq!(save("OpenFile", None, &places).unwrap(), options(&places));
}
