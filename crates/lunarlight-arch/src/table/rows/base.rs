//! The rows of the base layer.

use crate::table::{Component, Layer, PORT, ambient, at, core};

/// Every crate of the base layer.
pub(super) const BASE: &[Component] = &[
    // The environment-backed `Secrets` reads the environment and the files
    // it names. Its port is written by `port`, the hosts a secret is bound
    // to are read by `idna`'s grammar of a host's name and `ip`'s reading
    // of an address, and what reads as a credential in a text is
    // `withheld`'s to say. `idna` is a rank above `unicode` and `ip` and
    // `withheld` each one above `said`, so `secret` stands a rank above
    // the three.
    Component {
        rank: 2,
        ..ambient(
            "lunarlight-secret",
            Layer::Base,
            &["std::env::vars_os", "std::fs::read_to_string"],
        )
    },
    // Another system's words, with every credential in them withheld. A
    // word is read by `unicode`'s classes, and what a message says is kept
    // as `said` has it, each a rank below it.
    at(1, core("lunarlight-withheld", Layer::Base)),
    // The system clock reads the host's time. Its ports are written by
    // `port` in the same way, and why a timeout is refused it says through
    // `said`, a rank below it.
    Component {
        rank: 1,
        ..ambient(
            "lunarlight-clock",
            Layer::Base,
            &["std::time::SystemTime::now"],
        )
    },
    // The system source of random bytes asks the host through getrandom,
    // which the workspace's file does not ban. Its port is written by
    // `port` in the same way, and what the host said is held as
    // `withheld`'s `Quoted`, a rank below it.
    at(2, core("lunarlight-rand", Layer::Base)),
    // A text's lines and places, and why a reader refused one, which it says
    // through `said`, a rank below it. Its graphemes end where `unicode`,
    // a rank below it too, ends them.
    at(1, core("lunarlight-lines", Layer::Base)),
    // Patterns of paths. Why one is refused it says through `said`, a rank
    // below it.
    at(1, core("lunarlight-glob", Layer::Base)),
    // Text from elsewhere, written so that a terminal or a log shows what it
    // is. Its lines end where `lines` ends them, a rank below it, and its
    // columns are `unicode`'s.
    at(2, core("lunarlight-shown", Layer::Base)),
    // How long to wait before trying again, and the share of a wait a draw
    // moves it by. It names nothing: the caller brings the draw.
    core("lunarlight-backoff", Layer::Base),
    // A closed set of values, each written as one name and found again by
    // it, through one declarative macro, and a name split into its words
    // and written in a case. It names nothing.
    core("lunarlight-named", Layer::Base),
    // A double cut to a whole number and a whole number's nearest double,
    // exactly and without a cast, which `exposition` and `promql` count
    // moments and lengths of time by. It names nothing.
    core("lunarlight-number", Layer::Base),
    // The forges a repository is kept on, one value every component names a
    // forge by, found by its name through `named`, a rank below it.
    at(1, core("lunarlight-forges", Layer::Base)),
    // Addresses and the ranges they are listed in, read and written one
    // way, and IANA's special-purpose blocks. Why a text is none it says
    // through `said`, a rank below it.
    at(1, core("lunarlight-ip", Layer::Base)),
    // CBOR read within bounds in RFC 8949's deterministic form, for the keys and
    // attestations of passkeys. Why bytes are refused it says through
    // `said`, a rank below it.
    at(1, core("lunarlight-cbor", Layer::Base)),
    // Sizes in bytes, read and written in decimal and binary units, each
    // by its own symbol. Its units are found by their symbols through
    // `named`, and why a text is refused is said through `said`, both a
    // rank below it.
    at(1, core("lunarlight-units", Layer::Base)),
    // The plumbing every port has: the boxed future, the twin and the
    // forwards, written by one declarative macro. It names nothing, so the
    // ports of its own layer are written with it.
    core(PORT, Layer::Base),
    // The bytes of a binary structure read from the front, big-endian,
    // which `webauthn`, `crypto-rustcrypto` and `socket` read with. It names
    // nothing.
    core("lunarlight-bytes", Layer::Base),
    // The proleptic Gregorian calendar as numbers, a date as the days from
    // 1970 and the days of a month, which `ident` and `ical` count dates
    // with. It names nothing.
    core("lunarlight-calendar", Layer::Base),
    // A domain name in any script, as IDNA2008 and UTS #46 read it, with
    // Punycode and Normalization Form C, which `schema` and `url` both read
    // names by. It reads each character by `unicode`'s tables, a rank
    // below it.
    at(1, core("lunarlight-idna", Layer::Base)),
    // What Unicode says of a character, from one set of tables at one
    // version: the combining marks, the characters of a word, the small
    // letters, the properties IDNA reads and UTS #46's mapping, which `idna`,
    // `secret`, `codegen`, `locale` and `prose` read characters by. It names
    // nothing.
    core("lunarlight-unicode", Layer::Base),
    // Bytes written as text and read back, in base64, in hexadecimal and in
    // percent-encoding, which every component that writes or reads a key,
    // a digest, a body or a part of a URL does through. It names nothing.
    core("lunarlight-encoding", Layer::Base),
    // A lock whose wait is a future over the standard library's wakers,
    // fair and safe to cancel, and one lock for each key, which a host
    // with one thread and no runtime holds its work apart by. It names
    // nothing.
    core("lunarlight-lock", Layer::Base),
    // The places each client of a process may hold at a time, which every
    // server that clients reach with no proxy in front bounds. It counts a
    // client by `ip`'s ranges, a rank below it.
    at(2, core("lunarlight-places", Layer::Base)),
    // What was said to a person: a message's id, its arguments and its
    // English, which the error of every layer says itself through. It
    // names nothing.
    core("lunarlight-said", Layer::Base),
    // A name put around a text so that nothing of it is seen, and the names
    // a text holds read back. Why one is not marked it says through `said`,
    // a rank below it.
    at(1, core("lunarlight-textmark", Layer::Base)),
];
