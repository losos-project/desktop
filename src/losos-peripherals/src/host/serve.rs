//! The router's start, and its one loop over everything it hears of.

use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use crossbeam_channel::{bounded, select, tick, unbounded};
use tracing::{info, warn};

use super::bluetooth::Bluetooth;
use super::bluetoothctl::{bluetoothctl, control_socket};
use super::usb_machine::{bound_to_vfio, controllers, listen_to_usb_machine};
use super::{Config, Msg, Router, Source, DISPOSABLE};
use crate::control::Callers;
use crate::guest::Report;
use crate::keep::mounted_disks;
use crate::machines;
use crate::ports::Ports;
use crate::uevent;

/// Runs the router until the kernel's events stop.
pub fn serve(config: Config) -> io::Result<()> {
    let kernel = uevent::Socket::open()?;
    let mountinfo = fs::read_to_string("/proc/self/mountinfo")?;
    let (first, last) = config.disposable_cids;
    let on = fs::read_to_string(config.state.join("bluetooth")).is_ok_and(|s| s.trim() == "on");
    let (events, received) = bounded::<Msg>(256);
    let mut router = Router {
        events: events.clone(),
        disks: mounted_disks(Path::new("/sys"), &mountinfo),
        ports: Ports::default(),
        placed: HashMap::new(),
        free_cids: (first..=last).collect(),
        modules: HashMap::new(),
        usb_controllers: config
            .usb
            .as_ref()
            .map(|u| controllers(&u.devices))
            .unwrap_or_default(),
        usb_up: false,
        usb_starting: None,
        usb_idle: None,
        bluetooth: Arc::new(Mutex::new(Bluetooth { on, radio: None })),
        bridges: HashMap::new(),
        config,
    };

    // Sockets a router before this one left are for machines destroyed
    // below. Anyone signed in may look in the directories, as at the
    // control socket.
    for bridge in router.config.disposables.values().flat_map(|d| &d.bridges) {
        let _ = fs::remove_dir_all(&bridge.dir);
        fs::create_dir_all(&bridge.dir)?;
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&bridge.dir, fs::Permissions::from_mode(0o755))?;
    }

    // Disposable machines a router before this one made are for devices it
    // no longer knows of.
    for name in machines::running(DISPOSABLE).unwrap_or_default() {
        info!(machine = %name, "destroying a disposable machine left from before");
        let _ = machines::destroy(&name);
    }

    // On a channel of its own with no end to it, so that nothing the router
    // is busy with, nor what the USB machine sends, keeps this from hearing.
    let (heard, told) = unbounded::<Msg>();
    let ports = router.ports.clone();
    thread::spawn(move || loop {
        let msg = match kernel.next() {
            Ok(ev) => {
                let Some(name) = ev.usb_device() else {
                    continue;
                };
                // Before the router hears of it, which may be a minute with
                // libvirt: whatever comes next into that port waits for it.
                if ev.get("ACTION") == "remove" {
                    ports.gone(name);
                }
                Msg::Kernel(ev)
            }
            Err(e) if uevent::Event::lost(&e) => Msg::KernelLost,
            Err(e) => {
                warn!(error = %e, "cannot read device events");
                return;
            }
        };
        if heard.send(msg).is_err() {
            return;
        }
    });

    // The ports first, so nothing plugged in from now on is configured
    // behind the router's back; then what was there before.
    for dir in Router::present() {
        router.host_add(&dir);
    }
    // Controllers bound for passthrough at boot are no use to the host:
    // their machine runs from the start.
    if router.usb_controllers.iter().any(|f| bound_to_vfio(f)) || on {
        router.start_usb();
    }
    if on {
        router.start(&router.config.bluetooth.unit.clone());
    }

    if let Some(usb) = router.config.usb.clone() {
        let u = events.clone();
        thread::spawn(move || listen_to_usb_machine(usb.machine.cid, u));
    }
    {
        let listener = control_socket(&router.config.control)?;
        let c = events.clone();
        let shared = router.bluetooth.clone();
        let cid = router.config.bluetooth.cid;
        thread::spawn(move || {
            let callers = Callers::default();
            for conn in listener.incoming().flatten() {
                let c = c.clone();
                let shared = shared.clone();
                let answered = callers.admit(conn).and_then(|caller| {
                    thread::Builder::new().spawn(move || {
                        if let Err(e) = bluetoothctl(&caller, cid, &shared, &c) {
                            warn!(error = %e, "cannot answer bluetoothctl");
                        }
                    })
                });
                if let Err(e) = answered {
                    warn!(error = %e, "refused bluetoothctl");
                }
            }
        });
    }
    drop(events);

    let every = tick(Duration::from_secs(5));
    router.save();
    loop {
        let msg = select! {
            recv(told) -> msg => msg,
            recv(received) -> msg => msg,
            recv(every) -> _ => {
                router.retry();
                router.stop_usb_if_idle();
                router.save();
                continue;
            }
        };
        match msg {
            Ok(Msg::Kernel(ev)) => router.kernel(&ev),
            Ok(Msg::KernelLost) => router.look_again(),
            Ok(Msg::Usb(Report::Add(device))) => router.usb_add(device),
            Ok(Msg::Usb(Report::Remove(busid))) => router.remove(Source::UsbMachine, &busid),
            Ok(Msg::UsbUp) => router.usb_up(),
            Ok(Msg::UsbGone) => router.usb_gone(),
            Ok(Msg::SetBluetooth(on)) => router.set_bluetooth(on),
            Ok(Msg::Relayed(busid)) => router.relayed(&busid),
            Ok(Msg::RelayEnded(busid)) => router.relay_ended(&busid),
            // The kernel's events stopped.
            Err(_) => return Ok(()),
        }
        router.save();
    }
}
