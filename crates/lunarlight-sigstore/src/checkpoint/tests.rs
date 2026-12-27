use lunarlight_encoding::encode_base64;

use super::*;

/// The hash of the tree of `entries` (RFC 6962, section 2.1), written as
/// the RFC defines it and not as the proof is checked.
fn tree(entries: &[Vec<u8>]) -> [u8; 32] {
    if let [entry] = entries {
        return *Digest::of([&[0], entry.as_slice()].concat()).as_bytes();
    }
    let (left, right) = entries.split_at(split(entries.len()));
    parent(&tree(left), &tree(right))
}

/// The largest power of two below `length`.
fn split(length: usize) -> usize {
    length.div_ceil(2).next_power_of_two()
}

/// The proof of the entry `at` among `entries` (section 2.1.1).
fn path(at: usize, entries: &[Vec<u8>]) -> Vec<[u8; 32]> {
    if entries.len() == 1 {
        return Vec::new();
    }
    let k = split(entries.len());
    let (left, right) = entries.split_at(k);
    let (mut below, beside) = if at < k {
        (path(at, left), tree(right))
    } else {
        (path(at.saturating_sub(k), right), tree(left))
    };
    below.push(beside);
    below
}

fn entries(size: usize) -> Vec<Vec<u8>> {
    (0..size)
        .map(|at| format!("entry {at}").into_bytes())
        .collect()
}

fn number(at: usize) -> u64 {
    u64::try_from(at).unwrap()
}

#[test]
fn every_entry_of_every_small_tree_is_proven_at_its_own_place_alone() {
    for size in 1..=17 {
        let entries = entries(size);
        let root = tree(&entries);
        for (at, entry) in entries.iter().enumerate() {
            let hashes = path(at, &entries);
            let proof = |at, size| proven(entry, at, size, &hashes);
            assert_eq!(
                proof(number(at), number(size)),
                Some(root),
                "{at} of {size}"
            );
            for other in (0..size).filter(|other| *other != at) {
                assert_ne!(
                    proof(number(other), number(size)),
                    Some(root),
                    "{other} for {at}"
                );
            }
            assert_eq!(proof(number(size), number(size)), None);
        }
    }
}

#[test]
fn a_proof_has_a_hash_for_each_height_and_no_more() {
    let entries = entries(7);
    let entry = &entries[2];
    let hashes = path(2, &entries);
    assert_eq!(hashes.len(), 3);
    assert_eq!(proven(entry, 2, 7, &hashes[..2]), None);
    let more = [hashes.as_slice(), &[[0; 32]]].concat();
    assert_eq!(proven(entry, 2, 7, &more), None);
    assert_eq!(proven(entry, 0, 0, &[]), None);
}

#[test]
fn the_longest_proof_is_of_the_largest_tree() {
    let hashes = [[7; 32]; MOST_PROOF_HASHES];
    assert!(proven(b"", 0, u64::MAX, &hashes).is_some());
    let more = [[7; 32]; MOST_PROOF_HASHES + 1];
    assert_eq!(proven(b"", 0, u64::MAX, &more), None);
}

#[test]
fn a_checkpoint_is_an_origin_a_size_and_a_root() {
    let root = encode_base64(&[9; 32]);
    let body = format!("log.example\n12\n{root}\nmore");
    let (origin, checkpoint) = read(&body).unwrap();
    assert_eq!(origin, "log.example");
    let expected = Checkpoint {
        size: 12,
        root: [9; 32],
    };
    assert_eq!(checkpoint, expected);

    let short = encode_base64(&[9; 31]);
    for refused in [
        String::new(),
        "log.example".to_owned(),
        "log.example\n12".to_owned(),
        format!("\n12\n{root}"),
        format!("log.example\n012\n{root}"),
        format!("log.example\n+12\n{root}"),
        format!("log.example\n-1\n{root}"),
        format!("log.example\n12\n{short}"),
        "log.example\n12\n!".to_owned(),
    ] {
        assert_eq!(read(&refused), None, "{refused}");
    }
}

#[test]
fn a_signature_line_is_a_dash_the_name_and_base64() {
    let line = |text| signature(text, "log.example");
    assert_eq!(line("\u{2014} log.example AAEC"), Some(vec![0, 1, 2]));
    for refused in [
        "- log.example AAEC",
        "\u{2014} log.example.org AAEC",
        "\u{2014} other.example AAEC",
        "\u{2014} log.example  AAEC",
        "\u{2014} log.exampleAAEC",
        "\u{2014} log.example !",
    ] {
        assert_eq!(line(refused), None, "{refused}");
    }
}

#[test]
fn a_checkpoint_past_its_bytes_is_not_read() {
    use lunarlight_testkit::answered;

    use crate::testing::{BUNDLE, ROOT, verifier};
    use crate::{Bundle, TrustedRoot};

    assert_eq!(MOST_CHECKPOINT_BYTES, 16_384);
    let root = TrustedRoot::from_json(ROOT.as_bytes()).unwrap();
    let written: serde_json::Value = serde_json::from_str(BUNDLE).unwrap();
    let proof = &written["verificationMaterial"]["tlogEntries"][0]["inclusionProof"];
    let note = proof["checkpoint"]["envelope"].as_str().unwrap();
    let bundle = Bundle::from_json(BUNDLE.as_bytes()).unwrap();
    let log = root.logs.iter().find(|log| log.is(&bundle.entries[0].log));
    let log = log.unwrap();
    // Lines nobody's name is on are passed over, up to the bound.
    let padded = |length: usize| {
        let padding = length.saturating_sub(note.len());
        format!("{note}{}", "\n".repeat(padding))
    };
    let read = |note: &str| answered(checkpoint(&verifier(), note, log)).unwrap();
    // So is one of the log's own name that is shorter than its hint.
    let short = format!("\n\n\u{2014} {} AAEC\n", log.name);
    assert!(read(&note.replacen("\n\n", &short, 1)).is_ok());
    assert!(read(&padded(MOST_CHECKPOINT_BYTES)).is_ok());
    let refused = read(&padded(MOST_CHECKPOINT_BYTES + 1)).unwrap_err();
    assert_eq!(refused.reason(), Kind::Checkpoint);
}
