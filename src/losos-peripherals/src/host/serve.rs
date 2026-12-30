//! The router's start, and its one loop over everything it hears of.

use std::collections::HashMap;
use std::fs;
use std::io;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use crossbeam_channel::{bounded, select, tick, unbounded, Receiver, Sender};
use tracing::{info, warn};

use super::bluetooth::Bluetooth;
use super::bluetoothctl::{bluetoothctl, control_socket};
use super::usb_machine::{bound_to_vfio, controllers, listen_to_usb_machine};
use super::{Config, Msg, Router, Source, DISPOSABLE};
use crate::control::Callers;
use crate::guest::Report;
use crate::keep::mounted_disks;
use crate::machines;
use crate::ports::{self, Ports};
use crate::uevent;

/// Runs the router until the kernel's events stop.
///
/// # Errors
/// When the kernel's events cannot be heard, or the router's sockets not made.
pub fn serve(config: Config) -> io::Result<()> {
    let kernel = uevent::Socket::open()?;
    let on = fs::read_to_string(config.state.join("bluetooth")).is_ok_and(|s| s.trim() == "on");
    let (events, received) = bounded::<Msg>(256);
    let mut router = Router::new(config, events, on)?;
    router.clear_up()?;
    let told = hear_kernel(kernel, router.ports.clone());

    // The ports first, so nothing plugged in from now on is configured
    // behind the router's back; then what was there before.
    let later = Path::new("/sys/module/usbcore/parameters/authorized_default");
    if let Err(e) = ports::ask_first(later) {
        warn!(error = %e, "the kernel uses a new controller's devices unasked");
    }
    for dir in Router::present() {
        router.host_add(&dir);
    }
    // Controllers bound for passthrough at boot are no use to the host:
    // their machine runs from the start.
    if router.usb_controllers.iter().any(|f| bound_to_vfio(f)) || on {
        router.start_usb();
    }
    if on {
        Router::start(&router.config.bluetooth.unit);
    }

    if let Some(cid) = router.config.usb.as_ref().map(|usb| usb.machine.cid) {
        let to = router.events.clone();
        thread::spawn(move || listen_to_usb_machine(cid, &to));
    }
    router.answer_bluetoothctl()?;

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
        // The kernel's events stopped.
        let Ok(msg) = msg else { return Ok(()) };
        router.act(msg);
        router.save();
    }
}

/// The kernel's events about USB devices, from a thread of their own.
fn hear_kernel(kernel: uevent::Socket, ports: Ports) -> Receiver<Msg> {
    // On a channel of its own with no end to it, so that nothing the router
    // is busy with, nor what the USB machine sends, keeps this from hearing.
    let (heard, told) = unbounded::<Msg>();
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
    told
}

impl Router {
    /// A router that knows of no device yet. `on` is whether Bluetooth is.
    fn new(config: Config, events: Sender<Msg>, on: bool) -> io::Result<Self> {
        let mountinfo = fs::read_to_string("/proc/self/mountinfo")?;
        let (first, last) = config.disposable_cids;
        Ok(Self {
            events,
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
        })
    }

    /// Clears up after a router before this one, whose devices this one does
    /// not know: its bridges' sockets and its disposable machines.
    fn clear_up(&self) -> io::Result<()> {
        for bridge in self.config.disposables.values().flat_map(|d| &d.bridges) {
            let _ = fs::remove_dir_all(&bridge.dir);
            fs::create_dir_all(&bridge.dir)?;
            // Anyone signed in may look in, as at the control socket.
            fs::set_permissions(&bridge.dir, fs::Permissions::from_mode(0o755))?;
        }
        for name in machines::running(DISPOSABLE).unwrap_or_default() {
            info!(machine = %name, "destroying a disposable machine left from before");
            let _ = machines::destroy(&name);
        }
        Ok(())
    }

    /// Answers the control socket, each caller on a thread of its own.
    fn answer_bluetoothctl(&self) -> io::Result<()> {
        let listener = control_socket(&self.config.control)?;
        let events = self.events.clone();
        let shared = self.bluetooth.clone();
        let cid = self.config.bluetooth.cid;
        thread::spawn(move || {
            let callers = Callers::default();
            for conn in listener.incoming().flatten() {
                let (events, shared) = (events.clone(), shared.clone());
                let answered = callers.admit(conn).and_then(|caller| {
                    thread::Builder::new().spawn(move || {
                        if let Err(e) = bluetoothctl(&caller, cid, &shared, &events) {
                            warn!(error = %e, "cannot answer bluetoothctl");
                        }
                    })
                });
                if let Err(e) = answered {
                    warn!(error = %e, "refused bluetoothctl");
                }
            }
        });
        Ok(())
    }

    fn act(&mut self, msg: Msg) {
        match msg {
            Msg::Kernel(ev) => self.kernel(&ev),
            Msg::KernelLost => self.look_again(),
            Msg::Usb(Report::Add(device)) => self.usb_add(device),
            Msg::Usb(Report::Remove(busid)) => self.remove(Source::UsbMachine, &busid),
            Msg::UsbUp => self.usb_up(),
            Msg::UsbGone => self.usb_gone(),
            Msg::SetBluetooth(on) => self.set_bluetooth(on),
            Msg::Relayed(busid) => self.relayed(&busid),
            Msg::RelayEnded(busid) => self.relay_ended(&busid),
        }
    }
}
