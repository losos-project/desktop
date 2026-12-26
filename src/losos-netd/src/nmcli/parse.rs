//! Reading nmcli's arguments, and the passwd-file that goes with them.

use super::{Add, Command, Key, Output, Request};

/// Reads nmcli's arguments.
///
/// # Errors
/// nmcli's sentence for arguments that are wrong or not available here.
pub fn parse(args: &[String]) -> Result<Command, String> {
    let mut output = Output {
        terse: false,
        fields: None,
        values_only: false,
    };
    let mut wait = None;
    let mut rest: Vec<&str> = Vec::new();
    let mut it = args.iter().map(String::as_str);
    while let Some(arg) = it.next() {
        match arg {
            "-t" | "--terse" => output.terse = true,
            "-f" | "--fields" => {
                output.fields = Some(split_fields(
                    it.next().ok_or("option '-f' requires an argument")?,
                ));
            }
            "-g" | "--get-values" => {
                output.fields = Some(split_fields(
                    it.next().ok_or("option '-g' requires an argument")?,
                ));
                output.values_only = true;
                output.terse = true;
            }
            "-w" | "--wait" => {
                wait = Some(
                    it.next()
                        .and_then(|w| w.parse().ok())
                        .ok_or("option '--wait' requires a number of seconds")?,
                );
            }
            // Accepted and without effect here: colours, pretty tables, and
            // the default of asking nothing.
            "-c" | "--colors" | "-m" | "--mode" => {
                it.next();
            }
            "-p" | "--pretty" | "-e" | "--escape" => {}
            _ => {
                rest.push(arg);
                // Everything after the object is the command's own.
                rest.extend(it.by_ref());
            }
        }
    }
    let request = parse_request(&rest)?;
    Ok(Command {
        output,
        wait,
        request,
    })
}

fn split_fields(text: &str) -> Vec<String> {
    text.split(',').map(|f| f.trim().to_owned()).collect()
}

/// Whether `word` is an abbreviation of `full` that nmcli takes: any
/// leading part of it.
fn is(word: &str, full: &str) -> bool {
    !word.is_empty() && full.starts_with(word)
}

fn parse_key(words: &[&str]) -> Result<Key, String> {
    match words {
        [kind, value, ..] if *kind == "uuid" => Ok(Key::Uuid((*value).to_owned())),
        [kind, value, ..] if *kind == "id" => Ok(Key::Id((*value).to_owned())),
        [value, ..] => Ok(Key::Id((*value).to_owned())),
        [] => Err("no connection given".into()),
    }
}

/// The value after `name` among `words`, which go in name-value pairs.
fn after<'a>(words: &[&'a str], name: &str) -> Option<&'a str> {
    words
        .windows(2)
        .find(|pair| pair[0] == name)
        .map(|pair| pair[1])
}

fn parse_request(words: &[&str]) -> Result<Request, String> {
    let unsupported = || {
        Err(format!(
            "'{}' is not available here: the network machine answers the commands Settings uses",
            words.join(" ")
        ))
    };
    match words {
        [] | ["g" | "ge" | "gen" | "general"] => Ok(Request::General),
        [g, s] if is(g, "general") && is(s, "status") => Ok(Request::General),
        [m] if is(m, "monitor") => Ok(Request::Monitor),
        [r, w, rest @ ..] if is(r, "radio") && is(w, "wifi") => match rest {
            [] => Ok(Request::Radio { on: None }),
            ["on"] => Ok(Request::Radio { on: Some(true) }),
            ["off"] => Ok(Request::Radio { on: Some(false) }),
            _ => unsupported(),
        },
        [d] if is(d, "device") => Ok(Request::Devices),
        [d, s] if is(d, "device") && is(s, "status") => Ok(Request::Devices),
        [d, c, device] if is(d, "device") && (*c == "connect" || is(c, "disconnect")) => {
            Ok(Request::DeviceConnect {
                device: (*device).to_owned(),
                connect: *c == "connect",
            })
        }
        [d, w, rest @ ..] if is(d, "device") && is(w, "wifi") => {
            let (verb, rest) = match rest {
                [v, rest @ ..] if is(v, "list") || is(v, "rescan") => (*v, rest),
                _ => ("list", rest),
            };
            let ifname = after(rest, "ifname").map(str::to_owned);
            if is(verb, "rescan") {
                Ok(Request::WifiRescan { ifname })
            } else {
                Ok(Request::WifiList {
                    ifname,
                    rescan: after(rest, "--rescan") == Some("yes"),
                })
            }
        }
        [c] if is(c, "connection") => Ok(Request::Connections),
        [c, s] if is(c, "connection") && is(s, "show") => Ok(Request::Connections),
        [c, s, rest @ ..] if is(c, "connection") && is(s, "show") => Ok(Request::Connection {
            key: parse_key(rest)?,
        }),
        [c, u, rest @ ..] if is(c, "connection") && *u == "up" => {
            let key = parse_key(rest)?;
            Ok(Request::Up {
                key,
                passwd_file: after(rest, "passwd-file").map(str::to_owned),
            })
        }
        [c, d, rest @ ..] if is(c, "connection") && is(d, "down") => Ok(Request::Down {
            key: parse_key(rest)?,
        }),
        [c, d, rest @ ..] if is(c, "connection") && is(d, "delete") => Ok(Request::Delete {
            key: parse_key(rest)?,
        }),
        [c, a, rest @ ..] if is(c, "connection") && is(a, "add") => {
            match after(rest, "type") {
                Some("wifi" | "802-11-wireless") => {}
                _ => return Err("only Wi-Fi connections can be added here".into()),
            }
            let ssid = after(rest, "ssid").ok_or("a Wi-Fi connection needs an ssid")?;
            Ok(Request::Add(Add {
                ifname: after(rest, "ifname")
                    .filter(|i| *i != "*")
                    .map(str::to_owned),
                name: after(rest, "con-name").map(str::to_owned),
                ssid: ssid.to_owned(),
                save: after(rest, "save") != Some("no"),
                key_mgmt: after(rest, "wifi-sec.key-mgmt")
                    .or_else(|| after(rest, "802-11-wireless-security.key-mgmt"))
                    .map(str::to_owned),
                pmf: after(rest, "wifi-sec.pmf")
                    .or_else(|| after(rest, "802-11-wireless-security.pmf"))
                    .map(str::to_owned),
                psk: after(rest, "wifi-sec.psk")
                    .or_else(|| after(rest, "802-11-wireless-security.psk"))
                    .map(str::to_owned),
            }))
        }
        _ => unsupported(),
    }
}

/// The secret in a passwd-file's text: the value of its `...psk:` line.
#[must_use]
pub fn passwd_file_psk(text: &str) -> Option<String> {
    text.lines().find_map(|line| {
        let (key, value) = line.split_once(':')?;
        let property = key.trim().rsplit('.').next();
        (property == Some("psk")).then(|| value.to_owned())
    })
}
