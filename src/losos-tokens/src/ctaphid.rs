//! CTAPHID, as much of it as keeping machines apart needs (CTAP 2.1,
//! section 11.2.4): every report starts with the channel it is on, and a
//! machine gets a channel by sending INIT with a nonce on the broadcast
//! channel, which the key answers there with the same nonce and the new
//! channel.

use super::REPORT_LEN;

pub const BROADCAST: [u8; 4] = [0xff; 4];
/// INIT with the bit that marks the first report of a message.
pub const INIT: u8 = 0x86;

#[must_use]
pub fn channel(report: &[u8; REPORT_LEN]) -> [u8; 4] {
    let [a, b, c, d, ..] = *report;
    [a, b, c, d]
}

/// The nonce of an INIT request or response: the first eight bytes of
/// its payload, after channel, command and length.
#[must_use]
pub fn init_nonce(report: &[u8; REPORT_LEN]) -> Option<[u8; 8]> {
    if report[4] != INIT {
        return None;
    }
    report[7..15].try_into().ok()
}

/// The channel an INIT response gives out, after its nonce.
#[must_use]
pub fn init_channel(report: &[u8; REPORT_LEN]) -> Option<[u8; 4]> {
    let len = u16::from_be_bytes([report[5], report[6]]);
    if report[4] != INIT || len < 17 {
        return None;
    }
    report[15..19].try_into().ok()
}
