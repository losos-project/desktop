//! The encryption every connection runs in.
//!
//! Both ends hold the same random token, so it is the key: a Noise
//! handshake (`NNpsk0`) in which each end proves it has the token without
//! sending it, and which gives the connection keys of its own. Whoever is
//! on the way can neither read nor change anything, and a copy of the
//! token found later opens no connection recorded before.
//!
//! On the wire, everything is a record: a `u16` length, little-endian, and
//! that many bytes, sealed.

use std::io::{self, Read, Write};
use std::sync::Arc;

use sha2::{Digest, Sha256};
use snow::{Builder, HandshakeState, StatelessTransportState};

mod stream;

pub use stream::{Opened, Sealed};

const PATTERN: &str = "Noise_NNpsk0_25519_ChaChaPoly_SHA256";
/// Mixed into the handshake: ends of different versions never meet.
const PROLOGUE: &[u8] = b"losos app-windows 2";
/// What sealing adds to a record.
const TAG: usize = 16;
/// Either message of the handshake: a key and a seal.
const GREETING: usize = 32 + TAG;

/// The keys of one connection, for both its directions.
#[derive(Clone)]
pub struct Keys(Arc<StatelessTransportState>);

impl Keys {
    /// Opens a connection to a server that has `token`.
    ///
    /// # Errors
    ///
    /// When the server hangs up or does not have the token.
    pub fn call(stream: &mut (impl Read + Write), token: &str) -> io::Result<Self> {
        let key = Self::key(token);
        let mut state = Self::builder(&key)?.build_initiator().map_err(broken)?;
        Self::say(&mut state, stream)?;
        Self::hear(&mut state, stream)?;
        Self::done(state)
    }

    /// Answers a client that has `token`.
    ///
    /// # Errors
    ///
    /// When the client hangs up or does not have the token.
    pub fn answer(stream: &mut (impl Read + Write), token: &str) -> io::Result<Self> {
        let key = Self::key(token);
        let mut state = Self::builder(&key)?.build_responder().map_err(broken)?;
        Self::hear(&mut state, stream)?;
        Self::say(&mut state, stream)?;
        Self::done(state)
    }

    /// Opens what the other end sealed.
    pub fn reader<R: Read>(&self, inner: R) -> Opened<R> {
        Opened::new(self.clone(), inner)
    }

    /// Seals what is written for the other end.
    pub fn writer<W: Write>(&self, inner: W) -> Sealed<W> {
        Sealed::new(self.clone(), inner)
    }

    fn key(token: &str) -> [u8; 32] {
        Sha256::digest(token.as_bytes()).into()
    }

    fn builder(key: &[u8; 32]) -> io::Result<Builder<'_>> {
        Builder::new(PATTERN.parse().map_err(broken)?)
            .prologue(PROLOGUE)
            .and_then(|b| b.psk(0, key))
            .map_err(broken)
    }

    fn say(state: &mut HandshakeState, stream: &mut impl Write) -> io::Result<()> {
        let mut message = [0; GREETING];
        let length = state.write_message(&[], &mut message).map_err(broken)?;
        stream.write_all(&message[..length])?;
        stream.flush()
    }

    fn hear(state: &mut HandshakeState, stream: &mut impl Read) -> io::Result<()> {
        let mut message = [0; GREETING];
        stream.read_exact(&mut message)?;
        state
            .read_message(&message, &mut [0; GREETING])
            .map(drop)
            .map_err(|_| {
                let why = "the token does not match, or the other end is another version";
                io::Error::new(io::ErrorKind::PermissionDenied, why)
            })
    }

    fn done(state: HandshakeState) -> io::Result<Self> {
        let keys = state.into_stateless_transport_mode().map_err(broken)?;
        Ok(Self(Arc::new(keys)))
    }
}

fn broken(error: impl std::fmt::Display) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, error.to_string())
}
