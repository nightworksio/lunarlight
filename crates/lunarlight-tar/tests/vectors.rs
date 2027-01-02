//! The shared vectors of `vectors/tar/`, run through this crate.
//!
//! # The shape of a vector
//!
//! `input` holds `archive_hex`, the archive's bytes in hex, and may hold
//! any of `entries`, `entry_bytes`, `total_bytes`, `path_bytes`, `depth` and
//! `header_bytes`, the limit of that name; one it does not hold is the
//! reader's own. `names` is `bytes` where a name may be no text, and `others`
//! is `told` where an entry that is neither a file nor a directory is told and
//! does not refuse the archive.
//!
//! `expect` is `{ "ok": [ … ] }`, every entry in order as `{ "path",
//! "kind", "mode", "size", "user", "group", "seconds", "nanos", "hex" }`: its
//! path, its kind by name, its mode as a number, how many bytes it holds,
//! whose it is and when it was changed, each `null` where the archive says no
//! number, and those bytes in hex. One whose path is no text has `path_hex` in
//! place of `path`. A refusal is `{ "error", "header" }`: its kind by name, and the header it was
//! found at, counted from 1, or the last header read for an archive that
//! ends early. An archive read in pieces, wherever it is cut, is answered as
//! the whole is.
//!
//! A case below `write/` holds `entries` in place of `archive_hex`, each
//! `{ "path", "kind", "mode" }`, or `path_hex`, and, for a file, `hex`. Any of
//! `user`, `group`, `seconds` and `nanos` it does not hold is 0. It expects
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
    use lunarlight_tar::{
        Entry, EntryKind, Error, Head, Kind, Limits, Names, Others, Owner, Packer, Part, Time,
        Unpacker, read, write,
    };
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
        header_bytes: Option<u64>,
        names: Option<String>,
        others: Option<String>,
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
        path: Option<String>,
        path_hex: Option<String>,
        kind: String,
        mode: u32,
        #[serde(default)]
        user: u64,
        #[serde(default)]
        group: u64,
        #[serde(default)]
        seconds: i64,
        #[serde(default)]
        nanos: u32,
        #[serde(default)]
        hex: String,
    }

    impl Written {
        fn entry<'a>(&self, bytes: &'a [u8]) -> Result<Entry<'a>, Kind> {
            let kind = EntryKind::ALL
                .into_iter()
                .find(|kind| kind.name() == self.kind);
            let path = match (&self.path, &self.path_hex) {
                (Some(path), None) => path.clone().into_bytes(),
                (None, Some(hex)) => unhex(hex).unwrap(),
                _ => panic!("an entry holds one of `path` and `path_hex`"),
            };
            let entry = match kind.unwrap() {
                EntryKind::File => Entry::file(path, self.mode, bytes),
                kind => Entry::of(path, kind, self.mode),
            }?;
            let owner = Owner {
                user: self.user,
                group: self.group,
            };
            let time = Time::new(self.seconds, self.nanos).unwrap();
            Ok(entry.owned_by(owner).modified_at(time))
        }
    }

    /// The archive `entries` are written as in pieces.
    fn packed(entries: &[Entry<'_>]) -> Vec<u8> {
        let mut packer = Packer::new();
        let mut archive = Vec::new();
        for entry in entries {
            archive.extend(packer.entry(entry.head()).unwrap());
            for piece in entry.bytes().chunks(100) {
                archive.extend(packer.push(piece).unwrap());
            }
        }
        archive.extend(packer.finish().unwrap());
        archive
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
                assert_eq!(packed(&entries), archive);
                let any = Limits::new().names(Names::Bytes).others(Others::Told);
                assert_eq!(read(&archive, any), Ok(entries));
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
                .header_bytes(self.header_bytes.unwrap_or(own.most_header_bytes()))
                .names(match self.names.as_deref() {
                    None => own.which_names(),
                    Some("bytes") => Names::Bytes,
                    Some(other) => panic!("{other} are no names"),
                })
                .others(match self.others.as_deref() {
                    None => own.which_others(),
                    Some("told") => Others::Told,
                    Some(other) => panic!("{other} is not done with others"),
                })
        }
    }

    fn entry(head: &Head, bytes: &[u8]) -> Json {
        let mut entry = json!({
            "kind": head.kind().name(),
            "mode": head.mode(),
            "size": head.size(),
            "user": head.owner().map(|owner| owner.user),
            "group": head.owner().map(|owner| owner.group),
            "seconds": head.modified().map(Time::seconds),
            "nanos": head.modified().map(Time::nanos),
            "hex": hex(bytes),
        });
        match head.path() {
            Some(path) => entry["path"] = json!(path),
            None => entry["path_hex"] = json!(hex(head.path_bytes())),
        }
        entry
    }

    /// The entries of `archive`, come in pieces of `cut` bytes, as a vector
    /// holds them.
    fn streamed(archive: &[u8], cut: usize, limits: Limits) -> Result<Vec<Json>, Error> {
        let mut unpacker = Unpacker::new(limits);
        let mut entries: Vec<(Head, Vec<u8>)> = Vec::new();
        for piece in archive.chunks(cut) {
            for part in unpacker.push(piece)? {
                match part {
                    Part::Entry(head) => entries.push((head, Vec::new())),
                    Part::Bytes(bytes) => entries.last_mut().unwrap().1.extend(bytes),
                }
            }
        }
        unpacker.finish()?;
        Ok(entries
            .iter()
            .map(|(head, bytes)| entry(head, bytes))
            .collect())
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
        let whole = read(&archive, input.limits()).map(|entries| {
            let held = |held: &Entry<'_>| entry(held.head(), held.bytes());
            entries.iter().map(held).collect::<Vec<_>>()
        });
        for cut in [1, 100, 512, 4096] {
            let pieces = streamed(&archive, cut, input.limits());
            assert_eq!(pieces, whole, "{case}, in pieces of {cut}");
        }
        match whole {
            Ok(entries) => json!({ "ok": entries }),
            Err(error) => json!({ "error": error.kind(), "header": error.at() }),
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
