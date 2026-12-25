use zvariant::{OwnedValue, Value};

use super::handover::outgoing;
use super::*;
use crate::{FILE_CHOOSER, SCREENSHOT, WALLPAPER};

#[test]
fn a_machine_sends_no_paths_of_its_own() {
    let mut options: HashMap<&str, Value> = HashMap::new();
    options.insert("current_folder", Value::from(b"/home/user\0".to_vec()));
    options.insert("current_name", Value::from("notes.txt"));
    let mut fields = vec![
        Value::from(zvariant::ObjectPath::try_from("/r/1").unwrap()),
        Value::from("org.example.App"),
        Value::from(""),
        Value::from("Save"),
        Value::from(options),
    ];
    outgoing(FILE_CHOOSER, "SaveFile", &mut fields, Place::Machine).unwrap();
    let Value::Dict(options) = &fields[4] else {
        panic!()
    };
    let options: HashMap<String, OwnedValue> =
        HashMap::try_from(Value::Dict(options.try_clone().unwrap())).unwrap();
    assert!(options.contains_key("current_name"));
    assert!(!options.contains_key("current_folder"));
}

#[test]
fn a_host_app_s_wallpaper_is_named_as_it_is() {
    let uri = "file:///home/alice/lake.jpg";
    let mut fields = vec![
        Value::from(""),
        Value::from(""),
        Value::from(""),
        Value::from(uri),
    ];
    outgoing(WALLPAPER, "SetWallpaperURI", &mut fields, Place::Host).unwrap();
    assert_eq!(fields[3], Value::from(uri));
}

#[test]
fn the_frontend_reads_properties_without_the_machine() {
    assert_eq!(properties(SCREENSHOT).len(), 1);
    assert!(properties(FILE_CHOOSER).is_empty());
    assert!(introspection(PATH).contains(FILE_CHOOSER));
}
