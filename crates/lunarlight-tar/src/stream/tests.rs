use super::*;
use crate::testing::{USTAR, archive, end, entry, header, padded, put, record, summed};
use crate::{Entry, EntryKind, Others, read};

/// What a stream of `archive` cut every `cut` bytes answers: each entry with
/// what it holds.
fn streamed(archive: &[u8], cut: usize, limits: Limits) -> Result<Vec<(Head, Vec<u8>)>, Error> {
    let mut unpacker = Unpacker::new(limits);
    let mut entries: Vec<(Head, Vec<u8>)> = Vec::new();
    for piece in archive.chunks(cut) {
        for part in unpacker.push(piece)? {
            match part {
                Part::Entry(head) => entries.push((head, Vec::new())),
                Part::Bytes(bytes) => {
                    assert_ne!(bytes.len(), 0);
                    entries.last_mut().unwrap().1.extend_from_slice(bytes);
                }
            }
        }
    }
    unpacker.finish()?;
    Ok(entries)
}

/// Holds a stream of `archive`, wherever it is cut, to what the whole is read
/// as within `limits`.
fn alike(archive: &[u8], limits: Limits) {
    let whole = read(archive, limits).map(|entries| {
        let held = |entry: &Entry<'_>| (entry.head().clone(), entry.bytes().to_vec());
        entries.iter().map(held).collect::<Vec<_>>()
    });
    for cut in [1, 2, 511, 512, 513, 1 << 20] {
        assert_eq!(streamed(archive, cut, limits), whole, "{cut}");
    }
}

#[test]
fn a_stream_is_read_as_the_whole_is_wherever_it_is_cut() {
    let large = vec![b'x'; 1300];
    let long = "n".repeat(300);
    let named = [record("path", "named"), record("mtime", "5.5")].concat();
    let whole = archive(&[
        entry(b"d/", b'5', b""),
        entry(b"none", b'0', b""),
        entry(b"g", b'g', &record("comment", "x")),
        entry(b"p", b'x', &named),
        entry(b"a", b'0', &large),
        entry(b"L", b'L', long.as_bytes()),
        entry(b"K", b'K', &large),
        entry(b"b", b'0', &large[..512]),
        entry(b"p", b'x', b""),
        entry(b"own", b'Z', &large),
        entry(b"link", b'2', b""),
    ]);
    let told = Limits::new().others(Others::Told);
    assert_eq!(read(&whole, told).unwrap().len(), 6);
    alike(&whole, told);
    alike(&whole, Limits::new());
    // What follows the end is not read, in the piece it ends in or another.
    alike(&[whole, vec![0xff; 700]].concat(), told);
    let more = put(vec![0; 512], 504, b"\x01");
    let sparse = summed(put(header(USTAR, b"s", b'S', 9), 482, b"\x01"));
    let sparse = [sparse, more, vec![0; 512], padded(b"123456789")].concat();
    alike(&archive(&[sparse, entry(b"a", b'0', b"1")]), told);
    alike(&end(), Limits::new());
}

#[test]
fn a_stream_is_refused_as_the_whole_is_wherever_it_is_cut() {
    let whole = archive(&[
        entry(b"p", b'x', &record("path", "named")),
        entry(b"a", b'0', b"hello"),
    ]);
    for end in (0..whole.len())
        .step_by(97)
        .chain([512, 1024, 1536, 2048, 2560])
    {
        alike(&whole[..end], Limits::new());
    }
    for refused in [
        entry(b"../a", b'0', b"x"),
        entry(b"p", b'x', b"none"),
        entry(b"a", b'S', b""),
        header(USTAR, b"a", b'0', 1 << 31),
        vec![1; 512],
    ] {
        alike(
            &archive(&[entry(b"first", b'0', b"1"), refused]),
            Limits::new(),
        );
    }
    for limits in [
        Limits::new().entries(0),
        Limits::new().entry_bytes(4),
        Limits::new().total_bytes(18),
        Limits::new().header_bytes(13),
        Limits::new().path_bytes(4),
    ] {
        assert!(read(&whole, limits).is_err());
        alike(&whole, limits);
    }
}

#[test]
fn a_bound_is_held_before_the_bytes_it_speaks_of_come() {
    let most = 1 << 10;
    let limits = Limits::new().entry_bytes(most).header_bytes(64);
    for (flag, most) in [(b'0', most), (b'x', 64), (b'L', 64), (b'K', most)] {
        let size = usize::try_from(most).unwrap() + 1;
        let mut unpacker = Unpacker::new(limits);
        let header = header(USTAR, b"a", flag, size);
        let refused = unpacker.push(&header);
        assert_eq!(
            refused.unwrap_err(),
            Error::new(Kind::EntryTooLarge { most }, 1)
        );
    }
}

#[test]
fn what_was_refused_is_refused_again_and_a_stream_shows_nothing_it_holds() {
    let mut unpacker = Unpacker::new(Limits::new());
    assert_eq!(unpacker.push(b"secret"), Ok(vec![]));
    let shown = format!("{unpacker:?}");
    assert_eq!(shown, "Unpacker { headers: 0, held: 6, .. }");
    let checksum = Error::new(Kind::Checksum, 1);
    assert_eq!(unpacker.push(&[1; 512]), Err(checksum));
    assert_eq!(unpacker.push(&end()), Err(checksum));
    assert_eq!(unpacker.finish(), Err(checksum));

    let head = Head::of("secret", EntryKind::File, 0o600).unwrap();
    let shown = format!("{:?} {:?}", Part::Entry(head), Part::Bytes(b"secret"));
    assert!(!shown.contains("secret"), "{shown}");
    assert!(shown.ends_with("Bytes(6)"), "{shown}");
}
