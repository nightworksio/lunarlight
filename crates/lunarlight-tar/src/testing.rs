//! Archives written by hand, a block at a time, for the tests of the
//! reader: each part is as tar writes it unless the test says otherwise.

use crate::header::BLOCK;

/// A header's format: what it holds at 257, in eight bytes.
pub(crate) const USTAR: &[u8; 8] = b"ustar\x0000";
pub(crate) const GNU: &[u8; 8] = b"ustar  \0";
pub(crate) const FIRST: &[u8; 8] = &[0; 8];

/// `block` with `bytes` written into it from `at`.
pub(crate) fn put(mut block: Vec<u8>, at: usize, bytes: &[u8]) -> Vec<u8> {
    block[at..at.saturating_add(bytes.len())].copy_from_slice(bytes);
    block
}

/// `block` with its checksum written as the sum of its bytes.
pub(crate) fn summed(block: Vec<u8>) -> Vec<u8> {
    let block = put(block, 148, b"        ");
    let sum: u32 = block.iter().map(|byte| u32::from(*byte)).sum();
    put(block, 148, format!("{sum:06o}\0 ").as_bytes())
}

/// A header of `format`, of the type `flag`, that names `name` and says
/// `size` bytes follow, with the mode `0644`.
pub(crate) fn header(format: &[u8], name: &[u8], flag: u8, size: usize) -> Vec<u8> {
    let block = put(vec![0; BLOCK], 0, name);
    let block = put(block, 100, b"0000644\0");
    let block = put(block, 124, format!("{size:011o}\0").as_bytes());
    let block = put(block, 156, &[flag]);
    summed(put(block, 257, format))
}

/// `data` and the NULs that fill its last block.
pub(crate) fn padded(data: &[u8]) -> Vec<u8> {
    let mut padded = data.to_vec();
    padded.resize(data.len().next_multiple_of(BLOCK), 0);
    padded
}

/// A ustar header of the type `flag` that names `name`, and `data` after
/// it.
pub(crate) fn entry(name: &[u8], flag: u8, data: &[u8]) -> Vec<u8> {
    [header(USTAR, name, flag, data.len()), padded(data)].concat()
}

/// A pax record of `key` and `value`, its length counted as pax counts it.
pub(crate) fn record(key: &str, value: &str) -> Vec<u8> {
    let body = format!(" {key}={value}\n");
    let mut length = body.len();
    // The length counts its own digits, which may add one to it.
    let counted = |length: usize| length.to_string().len().saturating_add(body.len());
    while counted(length) != length {
        length = counted(length);
    }
    format!("{length}{body}").into_bytes()
}

/// The two empty blocks that end an archive.
pub(crate) fn end() -> Vec<u8> {
    vec![0; 2 * BLOCK]
}

/// An archive of `parts`, and its end.
pub(crate) fn archive(parts: &[Vec<u8>]) -> Vec<u8> {
    [parts.concat(), end()].concat()
}
