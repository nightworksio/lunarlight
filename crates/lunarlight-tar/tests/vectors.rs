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
//! # Where the cases come from
//!
//! A case's first directory says what it is about: `read/` an archive a
//! writer writes, `hostile/` one written to climb out, to mislead or to
//! exhaust, and `limits/` an archive at a limit and one past it. A case
//! named `python-…` holds an archive Python's `tarfile` wrote. Every
//! archive that Python's reader takes is answered as it answers it.

#[cfg(test)]
mod runner {
    use lunarlight_tar::{Entry, Limits, read};
    use lunarlight_testkit::vectors::{Vector, hex, unhex};
    use serde::Deserialize;
    use serde_json::{Value as Json, json};

    /// What a vector reads: an archive, and the limits it names.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Input {
        archive_hex: String,
        entries: Option<usize>,
        entry_bytes: Option<u64>,
        total_bytes: Option<u64>,
        path_bytes: Option<usize>,
        depth: Option<usize>,
    }

    impl Input {
        /// The reader's own limits, with each the vector names in its
        /// place.
        fn limits(&self) -> Limits {
            let own = Limits::new();
            own.entries(self.entries.unwrap_or(own.most_entries()))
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
    /// archive is read as, below every directory this runner knows.
    fn answer(case: &str, input: &Input) -> Json {
        let kind = case.split('/').next();
        assert!(
            matches!(kind, Some("read" | "hostile" | "limits")),
            "{case} is no kind of case this runner knows"
        );
        let archive = unhex(&input.archive_hex).unwrap();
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
