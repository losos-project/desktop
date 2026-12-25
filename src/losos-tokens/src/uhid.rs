//! uhid, the kernel's way to make a HID device from user space
//! (include/uapi/linux/uhid.h): a machine makes its copy of each key this
//! way, and hidraw, libfido2 and every browser take it for a key on USB.

use crate::{frame::truncate, REPORT_LEN};

/// `sizeof(struct uhid_event)`: a type and the largest request,
/// CREATE2's.
pub const EVENT_LEN: usize = 4 + 4372;

pub const DESTROY: u32 = 1;
pub const STOP: u32 = 3;
pub const OUTPUT: u32 = 6;
pub const GET_REPORT: u32 = 9;
pub const GET_REPORT_REPLY: u32 = 10;
pub const CREATE2: u32 = 11;
pub const INPUT2: u32 = 12;
pub const SET_REPORT: u32 = 13;
pub const SET_REPORT_REPLY: u32 = 14;

const BUS_USB: u16 = 0x03;
/// EIO, for the report requests a FIDO key never answers.
const EIO: u16 = 5;

/// A FIDO key's report descriptor (CTAP 2.1, section 11.2.8.1): one
/// 64-byte input report and one 64-byte output report, no report IDs.
pub const FIDO_DESCRIPTOR: [u8; 34] = [
    0x06, 0xd0, 0xf1, // Usage Page (FIDO Alliance)
    0x09, 0x01, // Usage (CTAPHID)
    0xa1, 0x01, // Collection (Application)
    0x09, 0x20, //   Usage (Input Report Data)
    0x15, 0x00, //   Logical Minimum (0)
    0x26, 0xff, 0x00, //   Logical Maximum (255)
    0x75, 0x08, //   Report Size (8)
    0x95, 0x40, //   Report Count (64)
    0x81, 0x02, //   Input (Data, Var, Abs)
    0x09, 0x21, //   Usage (Output Report Data)
    0x15, 0x00, //   Logical Minimum (0)
    0x26, 0xff, 0x00, //   Logical Maximum (255)
    0x75, 0x08, //   Report Size (8)
    0x95, 0x40, //   Report Count (64)
    0x91, 0x02, //   Output (Data, Var, Abs)
    0xc0, // End Collection
];

fn event(kind: u32) -> Vec<u8> {
    let mut event = vec![0u8; EVENT_LEN];
    event[0..4].copy_from_slice(&kind.to_ne_bytes());
    event
}

/// The length of `bytes` as an event holds it.
fn length(bytes: &[u8]) -> [u8; 2] {
    u16::try_from(bytes.len()).unwrap_or(u16::MAX).to_ne_bytes()
}

/// CREATE2 for a copy of a key: its name, the relay's mark as its
/// physical path, its vendor and product, and the FIDO descriptor.
#[must_use]
pub fn create(name: &str, phys: &str, vendor: u32, product: u32) -> Vec<u8> {
    let mut event = event(CREATE2);
    let request = &mut event[4..];
    let name = truncate(name, 127).as_bytes();
    request[0..name.len()].copy_from_slice(name);
    let phys = truncate(phys, 63).as_bytes();
    request[128..128 + phys.len()].copy_from_slice(phys);
    request[256..258].copy_from_slice(&length(&FIDO_DESCRIPTOR));
    request[258..260].copy_from_slice(&BUS_USB.to_ne_bytes());
    request[260..264].copy_from_slice(&vendor.to_ne_bytes());
    request[264..268].copy_from_slice(&product.to_ne_bytes());
    request[276..276 + FIDO_DESCRIPTOR.len()].copy_from_slice(&FIDO_DESCRIPTOR);
    event
}

#[must_use]
pub fn destroy() -> Vec<u8> {
    event(DESTROY)
}

/// INPUT2: a report from the key, as the device sends it.
#[must_use]
pub fn input(report: &[u8]) -> Vec<u8> {
    let mut event = event(INPUT2);
    event[4..6].copy_from_slice(&length(report));
    event[6..6 + report.len()].copy_from_slice(report);
    event
}

/// The reply to a `GET_REPORT` or `SET_REPORT` request, refusing it: a FIDO
/// key has no feature reports, and hidraw would wait five seconds for
/// an answer that never comes.
#[must_use]
pub fn refuse(request: &[u8]) -> Option<Vec<u8>> {
    let kind = u32::from_ne_bytes(request[0..4].try_into().ok()?);
    let reply = match kind {
        GET_REPORT => GET_REPORT_REPLY,
        SET_REPORT => SET_REPORT_REPLY,
        _ => return None,
    };
    let mut event = event(reply);
    // The request's id, then the error.
    event[4..8].copy_from_slice(&request[4..8]);
    event[8..10].copy_from_slice(&EIO.to_ne_bytes());
    Some(event)
}

/// The report in an OUTPUT event: what a program wrote to hidraw, less
/// the report number hidraw puts first, which is 0 on a device without
/// report IDs.
#[must_use]
pub fn output(event: &[u8]) -> Option<[u8; REPORT_LEN]> {
    if u32::from_ne_bytes(event[0..4].try_into().ok()?) != OUTPUT {
        return None;
    }
    let size = u16::from_ne_bytes(event[4 + 4096..4 + 4098].try_into().ok()?) as usize;
    let data = &event[4..4 + size.min(4096)];
    let data = match data.len() {
        65 => &data[1..],
        _ => data,
    };
    let mut report = [0u8; REPORT_LEN];
    let n = data.len().min(REPORT_LEN);
    report[..n].copy_from_slice(&data[..n]);
    Some(report)
}

#[must_use]
pub fn kind(event: &[u8]) -> Option<u32> {
    Some(u32::from_ne_bytes(event.get(0..4)?.try_into().ok()?))
}

#[cfg(test)]
mod tests {
    use crate::{uhid, RELAYED_PHYS, REPORT_LEN};

    #[test]
    fn uhid_events_have_the_kernels_layout() {
        let create = uhid::create("Key", RELAYED_PHYS, 0x1050, 0x0407);
        assert_eq!(create.len(), uhid::EVENT_LEN);
        assert_eq!(uhid::kind(&create), Some(uhid::CREATE2));
        assert_eq!(&create[4..7], b"Key");
        assert_eq!(
            &create[132..132 + RELAYED_PHYS.len()],
            RELAYED_PHYS.as_bytes()
        );
        assert_eq!(u16::from_ne_bytes([create[260], create[261]]), 34);
        assert_eq!(u16::from_ne_bytes([create[262], create[263]]), 3);
        assert_eq!(&create[280..314], &uhid::FIDO_DESCRIPTOR);

        let input = uhid::input(&[9; REPORT_LEN]);
        assert_eq!(u16::from_ne_bytes([input[4], input[5]]), 64);
        assert_eq!(&input[6..70], &[9; REPORT_LEN]);

        // hidraw's write of 65 bytes, report number first.
        let mut output = vec![0u8; uhid::EVENT_LEN];
        output[0..4].copy_from_slice(&uhid::OUTPUT.to_ne_bytes());
        output[4] = 0;
        output[5..69].copy_from_slice(&[5; REPORT_LEN]);
        output[4100..4102].copy_from_slice(&65u16.to_ne_bytes());
        assert_eq!(uhid::output(&output), Some([5; REPORT_LEN]));

        let mut get = vec![0u8; uhid::EVENT_LEN];
        get[0..4].copy_from_slice(&uhid::GET_REPORT.to_ne_bytes());
        get[4..8].copy_from_slice(&42u32.to_ne_bytes());
        let reply = uhid::refuse(&get).unwrap();
        assert_eq!(uhid::kind(&reply), Some(uhid::GET_REPORT_REPLY));
        assert_eq!(&reply[4..8], &42u32.to_ne_bytes());
        assert_eq!(uhid::refuse(&output), None);
    }
}
