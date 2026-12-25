//! Handing a checked request to the authenticator crate, in the arguments
//! it takes.

use std::sync::mpsc;

use authenticator::authenticatorservice::{AuthenticatorService, RegisterArgs, SignArgs};
use authenticator::ctap2::server::{
    AuthenticationExtensionsClientInputs, PublicKeyCredentialDescriptor,
    PublicKeyCredentialParameters, RelyingParty, Transport,
};
use authenticator::statecallback::StateCallback;
use authenticator::StatusUpdate;
use crossbeam_channel::Sender;
use sha2::{Digest, Sha256};

use super::super::request::Args;
use super::super::{Refusal, Request};

pub(super) enum Done {
    Registered(authenticator::Result<authenticator::RegisterResult>),
    Signed(authenticator::Result<authenticator::SignResult>),
}

/// Starts the request on every key; the crate reports on `updates`, and its
/// answer comes on `done_tx`.
pub(super) fn start(
    service: &mut AuthenticatorService,
    request: &Request,
    updates: mpsc::Sender<StatusUpdate>,
    done_tx: Sender<Done>,
) -> Result<(), Refusal> {
    let hash: [u8; 32] = Sha256::digest(request.client_data_json.as_bytes()).into();
    let timeout_ms = u64::try_from(request.timeout.as_millis()).unwrap_or(u64::MAX);
    let origin = request.origin.clone();

    match &request.args {
        Args::Create {
            rp_name,
            user,
            algorithms,
            exclude,
            resident_key,
            user_verification,
            cred_props,
            ..
        } => {
            let args = RegisterArgs {
                client_data_hash: hash,
                relying_party: RelyingParty {
                    id: request.rp_id.clone(),
                    name: rp_name.clone(),
                },
                origin,
                user: user.clone(),
                pub_cred_params: algorithms
                    .iter()
                    .map(|&alg| PublicKeyCredentialParameters { alg })
                    .collect(),
                exclude_list: descriptors(exclude),
                user_verification_req: *user_verification,
                resident_key_req: *resident_key,
                extensions: AuthenticationExtensionsClientInputs {
                    cred_props: Some(*cred_props),
                    ..Default::default()
                },
                pin: None,
                use_ctap1_fallback: false,
            };
            let callback = StateCallback::new(Box::new(move |result| {
                let _ = done_tx.send(Done::Registered(result));
            }));
            service
                .register(timeout_ms, args, updates, callback)
                .map_err(|e| Refusal::not_allowed(format!("Cannot ask the security key: {e:?}")))?;
        }
        Args::Get {
            allow,
            user_verification,
            app_id,
        } => {
            let args = SignArgs {
                client_data_hash: hash,
                origin,
                relying_party_id: request.rp_id.clone(),
                allow_list: descriptors(allow),
                user_verification_req: *user_verification,
                user_presence_req: true,
                extensions: AuthenticationExtensionsClientInputs {
                    app_id: app_id.clone(),
                    ..Default::default()
                },
                pin: None,
                use_ctap1_fallback: false,
            };
            let callback = StateCallback::new(Box::new(move |result| {
                let _ = done_tx.send(Done::Signed(result));
            }));
            service
                .sign(timeout_ms, args, updates, callback)
                .map_err(|e| Refusal::not_allowed(format!("Cannot ask the security key: {e:?}")))?;
        }
    }
    Ok(())
}

fn descriptors(ids: &[Vec<u8>]) -> Vec<PublicKeyCredentialDescriptor> {
    ids.iter()
        .map(|id| PublicKeyCredentialDescriptor {
            id: id.clone(),
            transports: vec![Transport::USB],
        })
        .collect()
}
