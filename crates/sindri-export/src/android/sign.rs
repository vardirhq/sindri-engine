//! Signing a package, which Android will not install one without.
//!
//! The signature is the "APK Signature Scheme v2" block: digests of
//! everything in the archive, signed, in a block of its own between the files
//! and the archive's directory. Android 7 and later read it, and nothing here
//! runs on anything older. The certificate in it says only which key signed;
//! nobody vouches for it, on any app. What it settles is that an update comes
//! from whoever made the game, so the key has to be kept.

use std::path::Path;

use p256::ecdsa::{Signature, SigningKey, signature::Signer as _};
use p256::pkcs8::{DecodePrivateKey as _, EncodePrivateKey as _, EncodePublicKey as _, LineEnding};
use sha2::{Digest as _, Sha256};

use super::chunks::size;
use crate::write::{ExportError, create};

const V2_BLOCK: u32 = 0x7109_871a;
const ECDSA_SHA256: u32 = 0x0201;
const MAGIC: &[u8] = b"APK Sig Block 42";
/// Digests are taken of a megabyte at a time.
const PIECE: usize = 1 << 20;
/// The end of an archive's directory, without a comment.
const END: usize = 22;

/// The key in `path`, made there if there is none yet.
pub(super) fn key(path: &Path) -> Result<SigningKey, ExportError> {
    let bad = |error: &dyn std::fmt::Display| {
        ExportError::Project(format!("{}: {error}", path.display()))
    };
    if path.is_file() {
        let text =
            std::fs::read_to_string(path).map_err(|error| ExportError::unreadable(path, &error))?;
        return SigningKey::from_pkcs8_pem(&text).map_err(|error| {
            bad(&format!(
                "not a P-256 key in a PKCS#8 PEM file, which signing takes: {error}"
            ))
        });
    }
    let key = new_key()?;
    let text = key.to_pkcs8_pem(LineEnding::LF).map_err(|e| bad(&e))?;
    if let Some(folder) = path.parent() {
        create(folder)?;
    }
    write_private(path, text.as_bytes()).map_err(|error| ExportError::unwritable(path, &error))?;
    Ok(key)
}

fn new_key() -> Result<SigningKey, ExportError> {
    use p256::elliptic_curve::Generate as _;
    SigningKey::try_generate().map_err(|error| {
        ExportError::Project(format!("this system has no random numbers: {error}"))
    })
}

/// Writes a file only this person can read.
fn write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write as _;
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(path)?.write_all(bytes)
}

/// `archive` signed with `key`: a zip without a comment, as one is written
/// here, comes back as a package Android will install.
pub(super) fn signed(archive: &[u8], key: &SigningKey) -> Result<Vec<u8>, ExportError> {
    let broken = || ExportError::Project("the package is not an archive".to_owned());
    let end_at = archive.len().checked_sub(END).ok_or_else(broken)?;
    let end = &archive[end_at..];
    if !end.starts_with(b"PK\x05\x06") {
        return Err(broken());
    }
    let directory_at = u32::from_le_bytes([end[16], end[17], end[18], end[19]]) as usize;
    let files = archive.get(..directory_at).ok_or_else(broken)?;
    let directory = archive.get(directory_at..end_at).ok_or_else(broken)?;

    let public = key
        .verifying_key()
        .to_public_key_der()
        .map_err(|error| ExportError::Project(format!("the signing key: {error}")))?;
    // The end record says where the directory is. It is signed as if the
    // block were not there, which is what `end` still says.
    let content = [
        sized(&[&sized(&[
            &ECDSA_SHA256.to_le_bytes(),
            &sized(&[&digest(&[files, directory, end])]),
        ])]),
        sized(&[&sized(&[&certificate(key, public.as_bytes())])]),
        sized(&[]),
    ]
    .concat();
    let signature: Signature = key.sign(&content);
    let signature = sized(&[
        &ECDSA_SHA256.to_le_bytes(),
        &sized(&[signature.to_der().as_bytes()]),
    ]);
    let signer = sized(&[
        &sized(&[&content]),
        &sized(&[&signature]),
        &sized(&[public.as_bytes()]),
    ]);
    let block = block(&sized(&[&signer]));

    let mut out = Vec::with_capacity(archive.len() + block.len());
    out.extend(files);
    out.extend(&block);
    out.extend(directory);
    out.extend(&end[..16]);
    out.extend(size(directory_at + block.len()).to_le_bytes());
    out.extend(&end[20..]);
    Ok(out)
}

/// The signing block around its one entry.
fn block(value: &[u8]) -> Vec<u8> {
    // An entry's length counts its number; the block's own, given at both
    // ends, counts everything but the first of the two.
    let entry = value.len() as u64 + 4;
    let whole = 8 + entry + 8 + MAGIC.len() as u64;
    let mut out = whole.to_le_bytes().to_vec();
    out.extend(entry.to_le_bytes());
    out.extend(V2_BLOCK.to_le_bytes());
    out.extend(value);
    out.extend(whole.to_le_bytes());
    out.extend(MAGIC);
    out
}

/// `parts` together, after how long they are.
fn sized(parts: &[&[u8]]) -> Vec<u8> {
    let body = parts.concat();
    let mut out = size(body.len()).to_le_bytes().to_vec();
    out.extend(body);
    out
}

/// The digest of the archive's three sections: one of each piece's own.
fn digest(sections: &[&[u8]]) -> Vec<u8> {
    let mut count = 0;
    let mut digests = Vec::new();
    for piece in sections.iter().flat_map(|section| section.chunks(PIECE)) {
        let mut hash = Sha256::new();
        hash.update([0xa5]);
        hash.update(size(piece.len()).to_le_bytes());
        hash.update(piece);
        digests.extend(hash.finalize());
        count += 1;
    }
    let mut hash = Sha256::new();
    hash.update([0x5a]);
    hash.update(size(count).to_le_bytes());
    hash.update(&digests);
    hash.finalize().to_vec()
}

/// A certificate of `key`, by `key`. The same key always makes the same one,
/// so the key alone is what there is to keep.
fn certificate(key: &SigningKey, public: &[u8]) -> Vec<u8> {
    const SEQUENCE: u8 = 0x30;
    // ecdsa-with-SHA256, and the common name.
    const SIGNED_WITH: &[u8] = &[0x06, 8, 0x2a, 0x86, 0x48, 0xce, 0x3d, 4, 3, 2];
    const COMMON_NAME: &[u8] = &[0x06, 3, 0x55, 4, 3];
    let algorithm = der(SEQUENCE, &[SIGNED_WITH]);
    let name = der(0x0c, &[b"Sindri game"]);
    let name = der(
        SEQUENCE,
        &[&der(0x31, &[&der(SEQUENCE, &[COMMON_NAME, &name])])],
    );
    // The number is the key's own, short and positive.
    let mut serial = Sha256::digest(public)[..8].to_vec();
    serial[0] = serial[0] & 0x7f | 0x40;
    let validity = der(
        SEQUENCE,
        &[
            &der(0x17, &[b"200101000000Z"]),
            &der(0x18, &[b"21200101000000Z"]),
        ],
    );
    let body = der(
        SEQUENCE,
        &[
            // Version 3.
            &[0xa0, 3, 2, 1, 2],
            &der(0x02, &[&serial]),
            &algorithm,
            &name,
            &validity,
            &name,
            public,
        ],
    );
    let signature: Signature = key.sign(&body);
    let signature = der(0x03, &[&[0], signature.to_der().as_bytes()]);
    der(SEQUENCE, &[&body, &algorithm, &signature])
}

/// One value in DER: what it is, how long, and `parts` together.
fn der(kind: u8, parts: &[&[u8]]) -> Vec<u8> {
    let body = parts.concat();
    let length = body.len().to_be_bytes();
    let mut out = vec![kind];
    if body.len() < 0x80 {
        out.push(length[length.len() - 1]);
    } else {
        let first = length.iter().position(|byte| *byte != 0).unwrap_or(0);
        let length = &length[first..];
        out.push(0x80 | u8::try_from(length.len()).unwrap_or(8));
        out.extend(length);
    }
    out.extend(body);
    out
}
