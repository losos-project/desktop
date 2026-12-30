//! Encoded pictures in the framing any decoder takes.

/// H.264 with start codes, which any decoder takes.
pub struct AnnexB;

impl AnnexB {
    /// An encoded picture as H.264 Annex B: start codes before each NAL unit,
    /// and the parameter sets, which a keyframe has, before those. `VideoToolbox`
    /// keeps the sets aside, and puts a length of four bytes before each unit.
    pub fn picture(parameter_sets: &[Vec<u8>], units: &[u8]) -> Vec<u8> {
        let start = [0, 0, 0, 1];
        let mut out = Vec::new();
        for set in parameter_sets {
            out.extend_from_slice(&start);
            out.extend_from_slice(set);
        }
        let mut rest = units;
        while let Some((length, after)) = rest.split_first_chunk::<4>() {
            let length = u32::from_be_bytes(*length) as usize;
            // One that says it is longer than what there is is left out.
            let Some((unit, after)) = after.split_at_checked(length) else {
                break;
            };
            out.extend_from_slice(&start);
            out.extend_from_slice(unit);
            rest = after;
        }
        out
    }
}

#[cfg(test)]
mod tests;
