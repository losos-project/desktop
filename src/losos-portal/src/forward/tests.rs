use std::collections::HashMap;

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
fn a_request_can_be_withdrawn_before_anyone_waits_for_it() {
    let running = Running::default();
    let request = running.begin("/r/1");
    running.close("/r/1");
    // A second `Close` waits for nobody.
    running.close("/r/1");
    assert!(request.withdrawn().try_recv().is_ok());
}

#[test]
fn a_request_has_an_object_only_while_it_runs() {
    let running = Running::default();
    let request = running.begin("/r/1");
    assert!(running.has("/r/1") && !running.has("/r/2"));
    let withdrawn = request.withdrawn();
    drop(request);
    assert!(!running.has("/r/1"));
    // Whoever still waits for a `Close` hears that none can come.
    assert!(withdrawn.recv().is_err());
}

#[test]
fn a_request_object_says_that_it_announces_itself() {
    assert_eq!(
        properties("/r/1", REQUEST)["version"],
        OwnedValue::from(2u32)
    );
    assert!(properties(PATH, REQUEST).is_empty());
    assert!(properties("/r/1", SCREENSHOT).is_empty());
}

#[test]
fn the_frontend_reads_properties_without_the_machine() {
    let screenshot = properties(PATH, SCREENSHOT);
    assert_eq!(screenshot["version"], OwnedValue::from(3_u32));
    // The screen and an area of it.
    assert_eq!(screenshot["AvailableTargets"], OwnedValue::from(5_u32));
    assert!(properties(PATH, FILE_CHOOSER).is_empty());
    assert!(introspection(PATH).contains(FILE_CHOOSER));
}
