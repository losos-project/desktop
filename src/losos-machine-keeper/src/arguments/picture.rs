//! The screen, the pointer and the sound.

use serde_json::json;

use super::{Access, Arguments, Given};
use crate::definition::{Definition, Extra, Screen, UsbController, Video};

impl Arguments {
    pub(super) fn picture(&mut self, machine: &Definition, given: &Given) {
        let devices = machine.devices();
        let spice = matches!(devices.screen(), Screen::Spice { .. });
        match devices.screen() {
            Screen::None => self.say(&["-display", "none"]),
            Screen::Card { node } => self.say(&[
                "-display",
                &format!("egl-headless,rendernode={}", Arguments::quoted(node)),
            ]),
            Screen::Spice { uncompressed } => {
                let socket = Arguments::quoted(&given.screen);
                let mut spice = format!(
                    "unix=on,addr={socket}/screen.sock,disable-ticketing=on,\
                     seamless-migration=off"
                );
                if *uncompressed {
                    spice.push_str(",image-compression=off");
                }
                self.say(&["-display", "none", "-spice", &spice]);
            }
        }
        match devices.video() {
            Video::None => {}
            Video::Virtio {
                accelerated,
                address,
            } => {
                let driver = if *accelerated {
                    "virtio-vga-gl"
                } else {
                    "virtio-vga"
                };
                self.device(json!({ "driver": driver, "id": "video" }), *address);
            }
            Video::Other { driver, address } => {
                self.device(json!({ "driver": driver, "id": "video" }), *address);
            }
        }
        if devices.has(Extra::Viewer) && spice {
            self.say(&["-chardev", "spicevmc,id=viewer,name=vdagent"]);
            self.json(
                "-device",
                &json!({
                    "driver": "virtserialport", "chardev": "viewer",
                    "name": "com.redhat.spice.0",
                }),
            );
        }
        let usb = devices.ports() != UsbController::None;
        if devices.has(Extra::Tablet) {
            let driver = if usb {
                "usb-tablet"
            } else {
                "virtio-tablet-pci"
            };
            self.device(json!({ "driver": driver, "id": "tablet" }), None);
        }
        if spice && usb {
            for port in 0..devices.redirected() {
                self.say(&[
                    "-chardev",
                    &format!("spicevmc,id=redirected{port},name=usbredir"),
                ]);
                self.device(
                    json!({ "driver": "usb-redir", "chardev": format!("redirected{port}") }),
                    None,
                );
            }
        }
        if devices.has(Extra::Sound) {
            let kind = if spice { "spice" } else { "none" };
            self.say(&["-audiodev", &format!("{kind},id=audio")]);
            self.device(
                json!({ "driver": "ich9-intel-hda", "id": "sound" }),
                machine.place("sound"),
            );
            self.device(
                json!({ "driver": "hda-duplex", "bus": "sound.0", "audiodev": "audio" }),
                None,
            );
        }
        for (index, input) in devices.evdev().iter().enumerate() {
            let event = self.file(input.path(), Access::Write);
            let mut object = json!({
                "qom-type": "input-linux", "id": format!("input{index}"), "evdev": event,
            });
            if input.grabs() {
                object["grab_all"] = json!(true);
                object["grab-toggle"] = json!("ctrl-ctrl");
            }
            if input.repeats() {
                object["repeat"] = json!(true);
            }
            self.json("-object", &object);
        }
    }
}
