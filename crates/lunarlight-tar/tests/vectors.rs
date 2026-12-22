//! The shared vectors of `vectors/tar/`, run through this crate.
//!
//! # The shape of a vector
//!
//! `input` holds `archive_hex`, the archive's bytes in hex, and may hold
//! any of `entries`, `entry_bytes`, `total_bytes`, `path_bytes` and
//! `depth`, the limit of that name; one it does not hold is the reader's
//! own.
//!
//! `expect` is `{ "ok": [ … ] }`, every entry in order as `{ "path",
//! "kind", "mode", "size", "hex" }`: its path, its kind by name, its mode
//! as a number, how many bytes it holds, and those bytes in hex. A refusal
//! is `{ "error", "header" }`: its kind by name, and the header it was
//! found at, counted from 1, or the last header read for an archive that
//! ends early.
//!
//! A case below `write/` holds `entries` in place of `archive_hex`, each
//! `{ "path", "kind", "mode" }` and, for a file, `hex`. It expects
//! `{ "ok": { "archive_hex" } }`, the archive they are written as, or
//! `{ "error" }`, the kind the first entry that is none is refused by.
//!
//! # Where the cases come from
//!
//! A case's first directory says what it is about: `read/` an archive a
//! writer writes, `hostile/` one written to climb out, to mislead or to
//! exhaust, and `limits/` an archive at a limit and one past it. A case
//! named `python-…` holds an archive Python's `tarfile` wrote. Every
//! archive that Python's reader takes is answered as it answers it, and
//! every archive below `write/` is read by it as the entries it was
//! written from.

#[cfg(test)]
mod runner {
    use lunarlight_tar::{Entry, EntryKind, Kind, Limits, read, write};
    use lunarlight_testkit::vectors::{Vector, hex, unhex};
    use serde::Deserialize;
    use serde_json::{Value as Json, json};

    /// What a vector reads: an archive, and the limits it names.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Input {
        archive_hex: Option<String>,
        entries: Option<Entries>,
        entry_bytes: Option<u64>,
        total_bytes: Option<u64>,
        path_bytes: Option<usize>,
        depth: Option<usize>,
    }

    /// What a vector's `entries` is: the most entries its archive is read
    /// within, or below `write/` the entries it has written.
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Entries {
        Most(usize),
        Written(Vec<Written>),
    }

    /// An entry a vector has written.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Written {
        path: String,
        kind: String,
        mode: u32,
        #[serde(default)]
        hex: String,
    }

    impl Written {
        fn entry<'a>(&self, bytes: &'a [u8]) -> Result<Entry<'a>, Kind> {
            let kind = EntryKind::ALL
                .into_iter()
                .find(|kind| kind.name() == self.kind);
            match kind.unwrap() {
                EntryKind::File => Entry::file(&self.path, self.mode, bytes),
                kind => Entry::of(&self.path, kind, self.mode),
            }
        }
    }

    /// The archive `written` are written as, or the kind the first that
    /// is no entry is refused by.
    fn written(written: &[Written]) -> Json {
        let held: Vec<Vec<u8>> = written
            .iter()
            .map(|entry| unhex(&entry.hex).unwrap())
            .collect();
        let entries: Result<Vec<Entry<'_>>, Kind> = written
            .iter()
            .zip(&held)
            .map(|(entry, bytes)| entry.entry(bytes))
            .collect();
        match entries {
            Ok(entries) => {
                let archive = write(&entries);
                assert_eq!(read(&archive, Limits::new()), Ok(entries));
                json!({ "ok": { "archive_hex": hex(&archive) } })
            }
            Err(kind) => json!({ "error": kind.name() }),
        }
    }

    impl Input {
        /// The reader's own limits, with each the vector names in its
        /// place.
        fn limits(&self) -> Limits {
            let own = Limits::new();
            let most = match self.entries {
                Some(Entries::Most(most)) => most,
                Some(Entries::Written(_)) | None => own.most_entries(),
            };
            own.entries(most)
                .entry_bytes(self.entry_bytes.unwrap_or(own.most_entry_bytes()))
                .total_bytes(self.total_bytes.unwrap_or(own.most_total_bytes()))
                .path_bytes(self.path_bytes.unwrap_or(own.most_path_bytes()))
                .depth(self.depth.unwrap_or(own.most_depth()))
        }
    }

    fn entry(entry: &Entry<'_>) -> Json {
        json!({
            "path": entry.path(),
            "kind": entry.kind().name(),
            "mode": entry.mode(),
            "size": entry.size(),
            "hex": hex(entry.bytes()),
        })
    }

    /// The answer to a vector of `case`, as a vector holds it: what its
    /// entries are written as below `write/`, and what its archive is read
    /// as below every other directory this runner knows.
    fn answer(case: &str, input: &Input) -> Json {
        match (case.split('/').next(), &input.entries) {
            (Some("write"), Some(Entries::Written(entries))) => return written(entries),
            (Some("read" | "hostile" | "limits"), _) => {}
            _ => panic!("{case} is no kind of case this runner knows"),
        }
        let archive = unhex(input.archive_hex.as_deref().unwrap()).unwrap();
        match read(&archive, input.limits()) {
            Ok(entries) => json!({ "ok": entries.iter().map(entry).collect::<Vec<_>>() }),
            Err(error) => json!({ "error": error.kind(), "header": error.header() }),
        }
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/tar"),
            "tar",
            |vector: Vector<Input>| {
                let answer = answer(&vector.case, &vector.input);
                (vector.expect, answer)
            },
        )
        .unwrap();
    }
}
