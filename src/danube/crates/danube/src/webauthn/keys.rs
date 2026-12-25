//! Asking the keys on USB, through Mozilla's authenticator crate, and
//! passing on what they say until one has answered.

mod start;

use std::sync::mpsc;

use authenticator::authenticatorservice::AuthenticatorService;
use authenticator::errors::AuthenticatorError;
use authenticator::{Pin, StatusPinUv, StatusUpdate};
use crossbeam_channel::{select, Receiver};
use tracing::{debug, info, warn};

use super::credential::{registered, signed_in};
use super::{Refusal, Request, Status};
use start::{start, Done};

/// Asks the keys, and gives the bridge's answer: the credential's JSON, or
/// the refusal's. `status` hears how it is going, `pins` brings what the
/// person typed, and anything on `cancel` ends it.
pub(super) fn run(
    request: Request,
    status: impl Fn(Status),
    pins: &Receiver<String>,
    cancel: &Receiver<()>,
) -> String {
    match ask(request, status, pins, cancel) {
        Ok(json) => json,
        Err(refusal) => refusal.to_json(),
    }
}

fn ask(
    request: Request,
    status: impl Fn(Status),
    pins: &Receiver<String>,
    cancel: &Receiver<()>,
) -> Result<String, Refusal> {
    let mut service = AuthenticatorService::new()
        .map_err(|e| Refusal::not_allowed(format!("Cannot look for security keys: {e:?}")))?;
    service.add_u2f_usb_hid_platform_transports();

    let (updates, updated) = mpsc::channel::<StatusUpdate>();
    let (done_tx, done) = crossbeam_channel::bounded(1);

    start(&mut service, &request, updates, done_tx)?;
    info!(op = ?request.op, rp = %request.rp_id, "asking the security keys");
    status(Status::Touch);

    // The crate reports on a std channel; a thread of its own carries each
    // report over to one select can wait on with the rest.
    let (relay, reports) = crossbeam_channel::bounded::<StatusUpdate>(8);
    std::thread::scope(|scope| {
        scope.spawn(move || {
            for update in updated {
                if relay.send(update).is_err() {
                    return;
                }
            }
        });
        // The PIN the key asked for goes back on the sender it came with.
        let mut waiting: Option<mpsc::Sender<Pin>> = None;
        let result = loop {
            select! {
                recv(done) -> result => break result.ok(),
                recv(reports) -> update => match update {
                    Ok(StatusUpdate::PinUvError(StatusPinUv::PinRequired(sender))) => {
                        status(Status::Pin { retries: None, wrong: false });
                        waiting = Some(sender);
                    }
                    Ok(StatusUpdate::PinUvError(StatusPinUv::InvalidPin(sender, retries))) => {
                        status(Status::Pin { retries, wrong: true });
                        waiting = Some(sender);
                    }
                    Ok(StatusUpdate::PinUvError(other)) => {
                        // Blocked, not set, too short: the request ends
                        // with the key's error, which says so.
                        debug!(?other, "PIN trouble");
                    }
                    Ok(StatusUpdate::PresenceRequired | StatusUpdate::SelectDeviceNotice) => {
                        status(Status::Touch);
                    }
                    Ok(other) => debug!(?other, "status"),
                    // The crate is done reporting; its answer is on its way.
                    Err(_) => {}
                },
                recv(pins) -> pin => match pin {
                    Ok(pin) => {
                        if let Some(sender) = waiting.take() {
                            status(Status::Touch);
                            let _ = sender.send(Pin::new(&pin));
                        }
                    }
                    // Nobody is left to type a PIN or press Cancel.
                    Err(_) => {
                        let _ = service.cancel();
                        break None;
                    }
                },
                recv(cancel) -> _ => {
                    let _ = service.cancel();
                    break None;
                }
            }
        };
        // Dropping the service ends its reports, and with them the relay.
        drop(service);
        match result {
            Some(Done::Registered(Ok(made))) => Ok(registered(&request, made)),
            Some(Done::Signed(Ok(signed))) => Ok(signed_in(&request, signed)),
            Some(Done::Registered(Err(e)) | Done::Signed(Err(e))) => Err(refusal(e)),
            None => Err(Refusal::cancelled()),
        }
    })
}

/// What a page is told when the keys said no. The specification hides
/// almost every reason behind NotAllowedError, so a site cannot probe which
/// credentials a key holds; only one already registered on the key gets
/// its own name, which is what `excludeCredentials` asks to find out.
fn refusal(error: AuthenticatorError) -> Refusal {
    warn!(?error, "the security key said no");
    match error {
        AuthenticatorError::CredentialExcluded => Refusal::new(
            "InvalidStateError",
            "This security key is already registered.",
        ),
        AuthenticatorError::CancelledByUser => Refusal::cancelled(),
        _ => Refusal::not_allowed("The security key did not complete the request."),
    }
}
