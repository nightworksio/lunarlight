//! A transparency log's checkpoint, and the proof that the log includes an
//! entry.
//!
//! A checkpoint (C2SP `tlog-checkpoint`) is a signed note: a text of the
//! log's origin, how many entries it has and the root of their Merkle tree,
//! each on a line, any lines a log adds, an empty line, and signature lines,
//! `— <name> <base64>`, where the base64 holds four bytes that hint at the
//! key and the signature. Others sign it too, a log's witnesses, whose
//! lines are passed over: one line that is the log's own, by its name, by
//! the hint and by its signature, is what makes it the log's.
//!
//! A proof (RFC 6962, section 2.1.1, checked as RFC 9162 has it in section
//! 2.1.3.2) is the hashes beside the path from an entry to the root.

use lunarlight_crypto::{Digest, KeyKind, Material, Verifier};
use lunarlight_encoding::decode_base64;

use crate::error::{Error, Kind};
use crate::root::Log;
use crate::signed::holds;

/// The most hashes of a proof: the height of a tree of as many entries as a
/// log's index counts.
pub const MOST_PROOF_HASHES: usize = 64;

/// The most bytes of a checkpoint read: one with some tens of witnesses.
pub const MOST_CHECKPOINT_BYTES: usize = 16 * 1024;

/// What a signature line begins with: an em dash and a space.
const SIGNED: &str = "\u{2014} ";

/// What parts a Rekor v1 checkpoint's origin into the log's name and the
/// tree's number.
const TREE: &str = " - ";

/// What a log's checkpoint says of its tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Checkpoint {
    pub(crate) size: u64,
    pub(crate) root: [u8; 32],
}

/// The checkpoint `note` holds, where `log` signed it.
pub(crate) async fn checkpoint<V: Verifier + ?Sized>(
    verifier: &V,
    note: &str,
    log: &Log,
) -> Result<Checkpoint, Error> {
    let refused = || Error::new(Kind::Checkpoint);
    if note.len() > MOST_CHECKPOINT_BYTES {
        return Err(refused());
    }
    let (body, signatures) = note.split_once("\n\n").ok_or_else(refused)?;
    // What is signed ends with the last line's end.
    let signed = format!("{body}\n");
    let (origin, read) = read(body).ok_or_else(refused)?;
    let origin = origin.split_once(TREE).map_or(origin, |(name, _)| name);
    if origin != log.name {
        return Err(refused());
    }
    let hint = hint(log);
    for line in signatures.lines() {
        let Some(signature) = signature(line, &log.name) else {
            continue;
        };
        let Some((hinted, signature)) = signature.split_at_checked(hint.len()) else {
            continue;
        };
        if hinted == hint
            && holds(verifier, &log.key, log.hash, signed.as_bytes(), signature).await?
        {
            return Ok(read);
        }
    }
    Err(refused())
}

/// The origin of the checkpoint `body` writes, and what it says of the tree.
fn read(body: &str) -> Option<(&str, Checkpoint)> {
    let mut lines = body.lines();
    let origin = lines.next().filter(|origin| !origin.is_empty())?;
    let written = lines.next()?;
    let size: u64 = written.parse().ok()?;
    // One spelling of a number: no sign and no leading zero.
    if size.to_string() != written {
        return None;
    }
    let root = decode_base64(lines.next()?)?.try_into().ok()?;
    Some((origin, Checkpoint { size, root }))
}

/// What the signature line `line` holds after the name `name`, where it is
/// that name's.
fn signature(line: &str, name: &str) -> Option<Vec<u8>> {
    let held = line.strip_prefix(SIGNED)?.strip_prefix(name)?;
    decode_base64(held.strip_prefix(' ')?)
}

/// The four bytes a signature line of `log`'s begins with (C2SP
/// `signed-note`): of the SHA-256 of an ECDSA key's `SubjectPublicKeyInfo`,
/// and for another key of the log's name, a line's end, what the signature
/// is, and the key.
fn hint(log: &Log) -> [u8; 4] {
    let named = |kind: &[u8], key: &[u8]| {
        let parts = [log.name.as_bytes(), b"\n", kind, key];
        Digest::of(parts.concat())
    };
    let digest = match log.key.material() {
        Material::Ed25519(key) => named(&[0x01], &key[..]),
        _ if log.key.kind() == KeyKind::Rsa => {
            named(b"\xffPKIX-RSA-PKCS#1v1.5", &log.key.to_spki())
        }
        _ => Digest::of(log.key.to_spki()),
    };
    let [a, b, c, d, ..] = *digest.as_bytes();
    [a, b, c, d]
}

/// The root the proof `hashes` leads to from the entry `body`, the
/// `index`th of a tree of `size`, or nothing where it is no proof of one.
pub(crate) fn proven(body: &[u8], index: u64, size: u64, hashes: &[[u8; 32]]) -> Option<[u8; 32]> {
    // The number of the last entry, which an empty tree has none of.
    let mut last = size.checked_sub(1)?;
    if index > last || hashes.len() > MOST_PROOF_HASHES {
        return None;
    }
    let mut at = index;
    let mut root = *Digest::of([&[0][..], body].concat()).as_bytes();
    for beside in hashes {
        if last == 0 {
            return None;
        }
        if at & 1 == 1 || at == last {
            root = parent(beside, &root);
            // An entry with none to its right at this height rises to the
            // first height it has one to its left at.
            let risen = at.trailing_zeros();
            at = at.checked_shr(risen).unwrap_or(0);
            last = last.checked_shr(risen).unwrap_or(0);
        } else {
            root = parent(&root, beside);
        }
        at >>= 1;
        last >>= 1;
    }
    (last == 0).then_some(root)
}

/// The hash of the node above `left` and `right`.
fn parent(left: &[u8; 32], right: &[u8; 32]) -> [u8; 32] {
    *Digest::of([&[1][..], left, right].concat()).as_bytes()
}

#[cfg(test)]
mod tests;
