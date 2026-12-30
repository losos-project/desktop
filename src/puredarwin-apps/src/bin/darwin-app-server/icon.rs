//! Pictures in an app's icon file.

/// The bytes of an icon file: a PNG, as `PureDarwin`'s own apps have, or
/// Apple's `icns`, which holds a picture for each of several sizes.
pub struct Icon<'a>(pub &'a [u8]);

impl<'a> Icon<'a> {
    const PNG: &'static [u8] = b"\x89PNG\r\n\x1a\n";
    /// The sizes to look for, best first: 128 pixels, which is what the app
    /// grid draws, at twice its scale, then as it is, then larger ones.
    const SIZES: [&'static [u8]; 6] = [b"ic13", b"ic08", b"ic07", b"ic14", b"ic09", b"ic10"];

    /// A picture the PC can show. Old files have only bitmaps of Apple's own.
    pub fn png(&self) -> Option<&'a [u8]> {
        if self.0.starts_with(Self::PNG) {
            return Some(self.0);
        }
        Self::SIZES.iter().find_map(|size| {
            self.pictures()
                .find(|(kind, picture)| kind == size && picture.starts_with(Self::PNG))
                .map(|(_, picture)| picture)
        })
    }

    /// Each picture and its kind. The length written before it counts its
    /// own eight bytes of kind and length too.
    fn pictures(&self) -> impl Iterator<Item = (&'a [u8], &'a [u8])> + use<'a> {
        let mut rest = self
            .0
            .strip_prefix(b"icns")
            .and_then(|file| file.get(4..))
            .unwrap_or_default();
        std::iter::from_fn(move || {
            let (kind, after) = rest.split_at_checked(4)?;
            let (length, _) = after.split_first_chunk::<4>()?;
            let length = usize::try_from(u32::from_be_bytes(*length)).ok()?;
            let picture = rest.get(8..length)?;
            rest = &rest[length..];
            Some((kind, picture))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    impl Icon<'_> {
        fn file(pictures: &[(&[u8], &[u8])]) -> Vec<u8> {
            let mut body = Vec::new();
            for (kind, picture) in pictures {
                body.extend_from_slice(kind);
                body.extend_from_slice(&u32::try_from(picture.len() + 8).unwrap().to_be_bytes());
                body.extend_from_slice(picture);
            }
            let length = u32::try_from(body.len() + 8).unwrap().to_be_bytes();
            [b"icns", length.as_slice(), &body].concat()
        }
    }

    #[test]
    fn the_best_size_is_taken() {
        let (small, large) = (
            [Icon::PNG, b"small"].concat(),
            [Icon::PNG, b"large"].concat(),
        );
        let file = Icon::file(&[
            (b"ic10", &large),
            (b"ic07", &small),
            (b"ic13", b"JPEG 2000"),
        ]);
        assert_eq!(Icon(&file).png(), Some(small.as_slice()));
        assert_eq!(Icon(&small).png(), Some(small.as_slice()));
    }

    #[test]
    fn a_broken_file_has_none() {
        let file = Icon::file(&[(b"ic07", Icon::PNG)]);
        assert_eq!(Icon(&file[..file.len() - 1]).png(), None);
        assert_eq!(Icon(b"icns\0\0\0\x10ic07\0\0\0\0").png(), None);
        assert_eq!(Icon(b"").png(), None);
    }
}
