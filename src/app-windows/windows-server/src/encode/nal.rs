//! Reading Annex B data.

/// Annex B: NAL units, each after a `00 00 01` start code.
pub struct Annex;

impl Annex {
    /// The types of the NAL units in Annex B data, in order.
    pub fn nal_types(data: &[u8]) -> Vec<u8> {
        data.windows(4)
            .filter(|w| w[..3] == [0, 0, 1])
            .map(|w| w[3] & 0x1F)
            .collect()
    }
}
