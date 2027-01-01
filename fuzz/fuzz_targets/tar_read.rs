//! Any bytes read as a tar archive never stop the process, within the
//! default limits and small ones. Entries the fuzzer names are written as
//! an archive, which is read as them again; that archive is then changed
//! a byte at a time, each block given the checksum of its own bytes so
//! that the reader goes on past it, and read as any bytes are.
//!
//! What is read keeps its promises. There are no more entries than the
//! limit, none holds more than an entry may, and all hold no more together
//! than they may. Each path is within its length and its depth, stays
//! below the directory it is read from as `glob`'s `stays_below` says, and
//! has no segment that is empty, `.` or `..` and no NUL. Only a file holds
//! bytes, as many as its size, and a mode is twelve bits. A refusal names
//! a kind and a header the archive has blocks for.
//!
//! Read in pieces, wherever it is cut, an archive is answered as the whole
//! is, its refusal too.

#![no_main]

use libfuzzer_sys::arbitrary::{self, Arbitrary};
use libfuzzer_sys::fuzz_target;
use lunarlight_tar::{
    Entry, EntryKind, Error, Head, Limits, Names, Others, Owner, Part, Time, Unpacker, read, write,
};

/// One entry to write.
#[derive(Debug, Arbitrary)]
struct Written {
    path: Vec<u8>,
    user: u64,
    group: u64,
    seconds: i64,
    nanos: u32,
    kind: u8,
    mode: u16,
    data: Vec<u8>,
}

#[derive(Debug, Arbitrary)]
struct Input {
    raw: Vec<u8>,
    parts: Vec<Written>,
    /// Where the written archive is changed, and by which bits.
    changes: Vec<(u16, u8)>,
    /// Whether each block is given its own checksum after the changes.
    summed: bool,
    entries: u8,
    entry_bytes: u16,
    total_bytes: u16,
    path_bytes: u8,
    depth: u8,
    header_bytes: u8,
    /// How long each piece of a stream is.
    cut: u8,
}

/// The entry `part` names, where its path is one an entry has.
fn entry(part: &Written) -> Option<Entry<'_>> {
    let kinds = EntryKind::ALL;
    let kind = kinds[usize::from(part.kind) % kinds.len()];
    let mode = u32::from(part.mode);
    let entry = if kind == EntryKind::File {
        Entry::file(&part.path, mode, &part.data).ok()
    } else {
        Entry::of(&part.path, kind, mode).ok()
    }?;
    let owner = Owner {
        user: part.user,
        group: part.group,
    };
    let time = Time::new(part.seconds, part.nanos % 1_000_000_000)?;
    Some(entry.owned_by(owner).modified_at(time))
}

/// The entries of `archive`, come in pieces of `cut` bytes, each with what it
/// holds.
fn streamed(archive: &[u8], cut: usize, limits: Limits) -> Result<Vec<(Head, Vec<u8>)>, Error> {
    let mut unpacker = Unpacker::new(limits);
    let mut entries: Vec<(Head, Vec<u8>)> = Vec::new();
    for piece in archive.chunks(cut) {
        for part in unpacker.push(piece)? {
            match part {
                Part::Entry(head) => entries.push((head, Vec::new())),
                Part::Bytes(bytes) => entries.last_mut().unwrap().1.extend_from_slice(bytes),
            }
        }
    }
    unpacker.finish()?;
    Ok(entries)
}

/// `block` with the checksum of its own bytes where a header holds one.
fn summed(block: &mut [u8]) {
    if block.len() < 156 {
        return;
    }
    block[148..156].copy_from_slice(b"        ");
    let sum: u32 = block.iter().map(|byte| u32::from(*byte)).sum();
    block[148..156].copy_from_slice(format!("{sum:06o}\0 ").as_bytes());
}

/// Reads `archive` within `limits`, and holds what is read to its
/// promises.
fn held(archive: &[u8], cut: usize, limits: Limits) {
    let whole = read(archive, limits);
    let pieces = streamed(archive, cut, limits);
    let parted = whole.clone().map(|entries| {
        let parted = |entry: &Entry<'_>| (entry.head().clone(), entry.bytes().to_vec());
        entries.iter().map(parted).collect::<Vec<_>>()
    });
    assert_eq!(pieces, parted);
    let entries = match whole {
        Ok(entries) => entries,
        Err(error) => {
            assert_ne!(error.kind(), "");
            assert_ne!(error.to_string(), "");
            assert!(error.at() <= archive.len() / 512, "{error}");
            return;
        }
    };
    assert!(archive.len() >= 1024);
    assert!(entries.len() <= limits.most_entries());
    let mut total: u64 = 0;
    for entry in &entries {
        let bytes = entry.head().path_bytes();
        assert!(bytes.len() <= limits.most_path_bytes(), "{bytes:?}");
        let shown = String::from_utf8_lossy(bytes);
        let path = shown.as_ref();
        assert_ne!(path, "");
        assert!(entry.path().is_some() || limits.which_names() == Names::Bytes);
        assert!(lunarlight_glob::stays_below(path).is_ok(), "{path:?}");
        assert!(!path.contains('\0'), "{path:?}");
        let segments: Vec<&str> = path.split('/').collect();
        assert!(segments.len() <= limits.most_depth(), "{path:?}");
        let named = |segment: &&str| !segment.is_empty() && *segment != "." && *segment != "..";
        assert!(segments.iter().all(named), "{path:?}");
        assert_eq!(u64::try_from(entry.bytes().len()), Ok(entry.size()));
        assert!(entry.size() <= limits.most_entry_bytes());
        assert!(entry.kind() == EntryKind::File || entry.bytes().is_empty());
        assert!(entry.mode() <= 0o7777);
        total += entry.size();
    }
    assert!(total <= limits.most_total_bytes());
}

fuzz_target!(|input: Input| {
    let small = Limits::new()
        .entries(usize::from(input.entries))
        .entry_bytes(u64::from(input.entry_bytes))
        .total_bytes(u64::from(input.total_bytes))
        .path_bytes(usize::from(input.path_bytes))
        .depth(usize::from(input.depth))
        .header_bytes(u64::from(input.header_bytes))
        .names(Names::Bytes)
        .others(Others::Told);
    let cut = usize::from(input.cut).max(1);
    let entries: Vec<Entry<'_>> = input.parts.iter().filter_map(entry).collect();
    let mut written = write(&entries);
    // No limit on a path holds what is written from being read again.
    let any = Limits::new()
        .path_bytes(usize::MAX)
        .depth(usize::MAX)
        .names(Names::Bytes)
        .others(Others::Told);
    assert_eq!(read(&written, any), Ok(entries));
    for (at, bits) in &input.changes {
        let at = usize::from(*at) % written.len();
        written[at] ^= bits;
    }
    if input.summed {
        written.chunks_mut(512).for_each(summed);
    }
    for archive in [&input.raw, &written] {
        held(archive, cut, Limits::new());
        held(archive, cut, small);
    }
});
