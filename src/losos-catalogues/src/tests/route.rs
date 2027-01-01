use std::{fs, path::Path};

use crate::{command::Command, error::Error, http::Client, route::Route, scratch::Scratch};

#[test]
fn schizo_mode_wins_over_the_stores_own_tor() {
    let scratch = Scratch::new("test-route").unwrap();
    let (schizo, store) = (scratch.path("schizo"), scratch.path("store-tor"));
    let chosen = || Route::from_files(Path::new(&schizo), Path::new(&store));
    assert_eq!(chosen(), Route::Direct);
    fs::write(&store, "").unwrap();
    assert_eq!(chosen(), Route::Tor);
    fs::write(&schizo, "").unwrap();
    assert_eq!(chosen(), Route::Schizo);
    assert!(Route::Tor.proxy().is_some() && Route::Schizo.proxy().is_none());
}

/// Nothing listens on Tor's port here, so nothing may be reached.
#[test]
fn without_tor_running_there_is_no_connection() {
    let client = Client::new(Route::Tor).unwrap();
    let answer = client.get("https://f-droid.org/", 1);
    assert!(matches!(answer, Err(Error::Unreachable(..))), "{answer:?}");
}

#[test]
fn only_https_is_used() {
    let client = Client::new(Route::Direct).unwrap();
    let answer = client.get("http://f-droid.org/", 1);
    assert!(matches!(answer, Err(Error::NotSecure(_))), "{answer:?}");
}

/// The Store would take any other answer for an address to connect through.
#[test]
fn the_proxy_is_asked_for_alone() {
    let parse =
        |args: &[&str]| Command::parse(&args.iter().map(|&arg| arg.into()).collect::<Vec<_>>());
    assert!(matches!(parse(&["proxy"]), Some(Command::Proxy)));
    assert!(parse(&["proxy", "play"]).is_none());
}
