//! Assets stored smaller than they are.
//!
//! A static host compresses text on its own and usually leaves a model or a
//! sound alone, because it does not know the type. So an export stores such a
//! file gzipped, under its own name, and whoever fetches it unpacks what
//! begins as gzip does. Nothing else has to be told: the manifest records the
//! contents rather than how they were stored, and no asset kind is gzip.

use std::borrow::Cow;
use std::io::{Read, Write};

use flate2::{Compression, read::MultiGzDecoder, write::GzEncoder};

const GZIP: [u8; 2] = [0x1f, 0x8b];

/// `bytes` gzipped, or as they are when that saves less than a tenth: a
/// picture is already compressed, and unpacking it would only cost time.
#[must_use]
pub fn packed(bytes: &[u8]) -> Cow<'_, [u8]> {
    // The time in the header is left at zero, so an export is reproducible.
    let mut encoder = GzEncoder::new(Vec::new(), Compression::best());
    match encoder.write_all(bytes).and_then(|()| encoder.finish()) {
        Ok(small) if small.len() < bytes.len() / 10 * 9 => Cow::Owned(small),
        _ => Cow::Borrowed(bytes),
    }
}

/// What [`packed`] was given.
///
/// # Errors
/// It begins as gzip does and is cut short or damaged.
pub fn unpacked(bytes: Vec<u8>) -> std::io::Result<Vec<u8>> {
    if !bytes.starts_with(&GZIP) {
        return Ok(bytes);
    }
    let mut whole = Vec::with_capacity(bytes.len() * 2);
    MultiGzDecoder::new(bytes.as_slice()).read_to_end(&mut whole)?;
    Ok(whole)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_shrinks_is_packed_and_comes_back_whole() {
        let model = b"glTF".repeat(4000);
        let stored = packed(&model);
        assert!(stored.len() < model.len() / 10);
        assert!(stored.starts_with(&GZIP));
        assert_eq!(unpacked(stored.into_owned()).unwrap(), model);
    }

    #[test]
    fn what_does_not_shrink_is_left_alone() {
        // A generator's output, which no compressor finds a pattern in.
        let mut state = 1_u32;
        let noise: Vec<u8> = (0..4000)
            .map(|_| {
                state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                state.to_be_bytes()[0]
            })
            .collect();
        assert!(matches!(packed(&noise), Cow::Borrowed(_)));
        assert_eq!(unpacked(noise.clone()).unwrap(), noise);
        assert!(packed(&[]).is_empty());
    }

    #[test]
    fn a_file_cut_short_is_an_error_rather_than_half_a_model() {
        let stored = packed(&b"glTF".repeat(4000)).into_owned();
        assert!(unpacked(stored[..stored.len() / 2].to_vec()).is_err());
    }
}
