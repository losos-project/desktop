use super::*;

const HANDLE: &str = "/org/freedesktop/portal/desktop/request/losos_portal/r1";

/// `method` as `machine`, or an app on the host, asks for it.
fn ask(
    interface: &str,
    method: &str,
    machine: Option<&str>,
    fields: Vec<Value<'static>>,
) -> zbus::Result<Vec<Value<'static>>> {
    let question = Question {
        interface,
        method,
        machine,
        home: Path::new("/home/alice"),
    };
    let handle = ObjectPath::try_from("/r/1").unwrap();
    let mut all = vec![Value::from(handle), Value::from("org.example.App")];
    all.push(Value::from("wayland:x"));
    all.extend(fields);
    let body = Body::from_fields(all).unwrap();
    let ready = question.prepare(&body, HANDLE)?.fields()?;
    Ok(ready.into_iter().map(Value::from).collect())
}

fn options(given: &[(&str, Value<'static>)]) -> Value<'static> {
    let owned = given
        .iter()
        .map(|(key, value)| ((*key).to_owned(), value.try_clone().unwrap()));
    Value::from(owned.collect::<Options>())
}

fn sent(name: &str) -> Value<'static> {
    let path = Picture::uploads(Path::new("/home/alice"), "work").join(name);
    Value::from(crate::uri_from_path(&path))
}

#[test]
fn the_request_is_this_buss_own() {
    let fields = ask(SCREENSHOT, "Screenshot", None, vec![options(&[])]).unwrap();
    let handle = ObjectPath::try_from(HANDLE).unwrap();
    assert_eq!(fields[0], Value::from(handle));
    assert_eq!(fields[2], Value::from(""));
}

#[test]
fn a_machines_screenshot_is_always_framed_by_the_person() {
    let given = options(&[("permission_store_checked", Value::from(true))]);
    let shot = |machine| {
        let fields = vec![given.try_clone().unwrap()];
        ask(SCREENSHOT, "Screenshot", machine, fields).unwrap()
    };
    let machine = shot(Some("work"));
    assert_eq!(machine[3], options(&[("interactive", Value::from(true))]));
    assert_eq!(machine[1], Value::from("work: org.example.App"));
    let host = shot(None);
    assert_eq!(host[3], given);
    assert_eq!(host[1], Value::from("org.example.App"));
    // A machine may be called anything, and is a machine all the same.
    let named = shot(Some("host"));
    assert_eq!(named[3], machine[3]);
}

#[test]
fn a_machine_says_what_the_screenshot_is_of() {
    let kept = |target: Value<'static>| {
        let fields = vec![options(&[("target", target)])];
        let asked = ask(SCREENSHOT, "Screenshot", Some("work"), fields).unwrap();
        let options = Question::options(&asked, 3).unwrap();
        assert_eq!(options["interactive"], Value::from(true));
        options.contains_key("target")
    };
    assert!(kept(Value::from(1_u32)));
    assert!(kept(Value::from(4_u32)));
    // A window, two at once, and no target at all.
    assert!(!kept(Value::from(2_u32)));
    assert!(!kept(Value::from(5_u32)));
    assert!(!kept(Value::from("screen")));
}

#[test]
fn a_machine_sets_only_a_picture_it_sent_and_only_when_asked() {
    let set = |machine, uri| {
        let given = options(&[("set-on", Value::from("both"))]);
        ask(WALLPAPER, "SetWallpaperURI", machine, vec![uri, given])
    };
    let fields = set(Some("work"), sent("sky.png")).unwrap();
    let shown = [
        ("set-on", Value::from("both")),
        ("show-preview", Value::from(true)),
    ];
    assert_eq!(fields[4], options(&shown));
    assert_eq!(fields[1], Value::from("work: org.example.App"));
    assert!(set(Some("other"), sent("sky.png")).is_err());
    let private = || Value::from("file:///home/alice/Pictures/private.png");
    assert!(set(Some("work"), private()).is_err());
    let host = set(None, private()).unwrap();
    assert_eq!(host[4], options(&shown[..1]));
}

#[test]
fn every_dialog_says_which_machine_asks() {
    let titled = |interface, method, machine| {
        let fields = vec![Value::from("Allow it?"), options(&[])];
        ask(interface, method, machine, fields).unwrap()[3]
            .try_clone()
            .unwrap()
    };
    for (interface, method) in [(FILE_CHOOSER, "SaveFiles"), (ACCESS, "AccessDialog")] {
        let title = titled(interface, method, Some("work"));
        assert_eq!(title, Value::from("work: Allow it?"));
        let title = titled(interface, method, None);
        assert_eq!(title, Value::from("Allow it?"));
    }
    let color = ask(SCREENSHOT, "PickColor", Some("work"), vec![options(&[])]).unwrap();
    assert_eq!(color[1], Value::from("work: org.example.App"));
}

#[test]
fn an_access_title_is_no_format() {
    let titled = |interface, machine| {
        let fields = vec![Value::from("100% %s"), options(&[])];
        ask(interface, "AccessDialog", machine, fields)
            .unwrap()
            .remove(3)
    };
    assert_eq!(titled(ACCESS, None), Value::from("100%% %%s"));
    assert_eq!(titled(ACCESS, Some("5%")), Value::from("5%%: 100%% %%s"));
    // Only that dialog's.
    assert_eq!(titled(FILE_CHOOSER, None), Value::from("100% %s"));
}

#[test]
fn the_account_dialog_names_the_machine_in_its_reason() {
    let reason = |machine, given: &[(&str, Value<'static>)]| {
        let fields = vec![options(given)];
        let mut fields = ask(ACCOUNT, "GetUserInformation", machine, fields).unwrap();
        (fields.remove(1), fields.remove(2))
    };
    let given = [("reason", Value::from("to greet you"))];
    let (app, shown) = reason(Some("work"), &given);
    // No app's name, which GTK would look for among the portal machine's.
    assert_eq!(app, Value::from(""));
    let text = "work: org.example.App: to greet you";
    assert_eq!(shown, options(&[("reason", Value::from(text))]));
    let (_, shown) = reason(Some("work"), &[]);
    let text = "work: org.example.App";
    assert_eq!(shown, options(&[("reason", Value::from(text))]));
    let (app, shown) = reason(None, &given);
    assert_eq!(app, Value::from("org.example.App"));
    assert_eq!(shown, options(&given));
}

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

#[test]
fn a_machines_request_of_another_shape_is_refused() {
    let odd = || vec![Value::from(7u32)];
    for (interface, method) in [
        (SCREENSHOT, "Screenshot"),
        (WALLPAPER, "SetWallpaperURI"),
        (ACCOUNT, "GetUserInformation"),
        (ACCESS, "AccessDialog"),
    ] {
        let fields = if interface == SCREENSHOT {
            Vec::new()
        } else {
            odd()
        };
        assert!(ask(interface, method, Some("work"), fields).is_err());
    }
}
