//! The shared vectors of `vectors/secret/`, run through this crate.
//!
//! They hold the one rule for a setting's name that holds a credential, which
//! the withholder reads a settings line by and `redact` reads an
//! application's settings by.
//!
//! # The shapes
//!
//! - `setting/…`: `input` is `{ "name" }`, a setting's name. `expect` is
//!   `{ "ok": { "secret": <bool> } }`: whether the name holds one of the credential
//!   words or the account words anywhere, or one of the whole words as a
//!   word of its own, without regard to ASCII case. A word of a name is
//!   what stands between characters that are no ASCII letter or digit.
//! - `strict/…`: `input` is `{ "strict" }`, texts a strict reading is made of,
//!   by `Withholder::strict`. `expect` is `{ "ok": [answer] }`, an answer for
//!   each: `withheld`, `credentials` and `path` are what its `withheld`,
//!   `without_credentials` and `path_without_credentials` make of it, `all`
//!   what its `withheld_by` does with a rule that vouches for every name, and
//!   `worded` what one whose marker is `(set, not shown)` does.
//! - `withheld/…`: `input` is `{ "lines" }`, texts another service wrote.
//!   `expect` is `{ "ok": [ … ] }`, one answer for each line, in order:
//!   `withheld`, `text`, `query` and `credentials` are what `withheld`,
//!   `withheld_text`, `without_query` and `without_credentials` make of
//!   it; `none` and `all` what `withheld_by` makes of it with a rule that
//!   takes no setting's name and with one that takes every name; `secret`
//!   whether `is_secret` takes the line as a setting's name; `login` the
//!   login `login` finds in it, or `null`; `worded` what a withholder
//!   whose marker is `(set, not shown)` makes of it; and `marker` whether
//!   the line may be a withholder's marker. `by-hand` holds texts written
//!   one by one, and `swept/…` every line put together from one name and
//!   the separators, values and texts around them that each rule starts
//!   at, stops at or looks past.
//!   `unicode-17` holds names that end in a character Unicode 17.0 or 16.0
//!   added, a capital letter, a small one, a digit and a sign that is none
//!   of them, beside characters every version has: a name is a field's
//!   where it holds a letter that is no small one or a number, and no name
//!   where it holds the sign, so a reader that asks an older Unicode
//!   answers otherwise.
//! - `excerpt/…`: `input` is `{ "said", "most" }`, another system's words
//!   and the most characters kept of them. `expect` is `{ "ok": <text> }`,
//!   what `Quoted::excerpt` keeps: at most `most` characters, withheld
//!   before they are cut, of `said` as far as four times `most`, and 1024
//!   characters at the least, reaches, and the cut withheld again. Where
//!   `said` goes on past that, the last word of what is read is the marker.
//! - `without-secrets/…`: `input` is `{ "text", "secrets", "named" }`, a
//!   text, the secrets known to be in it, each `{ "value", "name" }` with
//!   its name left out where it has none, and whether each is written as it
//!   redacts itself, by its name where it has one, or as the bare marker.
//!   `expect` is `{ "ok": <text> }`, what `without_secrets` makes of it:
//!   values that overlap taken out as one run, named by the longest of
//!   them, counted in UTF-8 bytes, of two as long the first in the list,
//!   values that only touch each on its own, a stand-in never read again,
//!   and an empty value passed over.
//! - `whole/…`: `input` is `{ "pieces" }`, the pieces of a text in their
//!   order: `{ "plain" }`, or a secret as `{ "value", "name", "bound" }`, its
//!   name left out where it has none, bound in turn to each of `bound` as
//!   `bound/sent/` binds one. `expect` is `{ "ok": { "value", "name",
//!   "bound", "printed" } }`, the one secret `SecretText::whole` makes of the
//!   text or, with `derived`, the one of that value `SecretText::derived`
//!   makes from it: its value, its name or `null`, `{ "hosts", "plain" }` or
//!   `null` where it is bound to nothing, and whether its value stands in any
//!   rendering of it, which it never does.
//! - `address/…`: `input` is `{ "address" }`, the pieces of a URL's text in
//!   their order, each as a piece of `whole/` is written. `expect` is
//!   `{ "ok": <text> }`, what `SecretText::without_credentials` shows of it:
//!   each secret as the bare marker, and the query, a login, a fragment of
//!   parameters and a key in the path withheld, plain text as they may be.
//! - `path/…`: `input` is `{ "path" }`, a path held without its address,
//!   such as a request's target. `expect` is `{ "ok": <text> }`, what
//!   `path_without_credentials` shows of it: what `address/` shows of that
//!   path in a whole URL.
//! - `drawn/…`: `input` is `{ "texts" }`, texts put together from a fixed
//!   seed by `tests/drawn.rs`. `expect` is `{ "ok": [ … ] }`, for each in its
//!   order `{ "address", "path" }`: what is shown of it as the plain text of
//!   a URL, as `address/` has it, and as a path.
//! - `repeated/…`: `input` is `{ "repeated", "front", "bytes" }`: pieces, of
//!   each of which two texts are made, as many of it as `bytes` holds whole,
//!   `alone` and `behind` a word of `bytes` times `front`. A text of one piece
//!   is what a reader that begins again at each piece reads the square of.
//!   `expect` is `{ "ok": [ … ] }`, for each piece in its order `{ "alone",
//!   "behind" }`, each `{ "address", "path", "withheld" }`: how many bytes are
//!   shown of the text as the path of a URL, `https://a/` in front of it, as a
//!   path and as lines of prose. Each language reads these pieces for a test
//!   of the time they take as well (`lunarlight-withheld`'s
//!   `tests/repeated.rs`).
//! - `redaction/…`: `input` is `{ "redaction" }`, a secret's name, or
//!   `null` for none. `expect` is `{ "ok": <text> }`, what `redaction`
//!   writes for it: `[REDACTED:NAME]` with the name as it is, or
//!   `[REDACTED]`.
//! - `expired/…`: `input` is `{ "expires", "at" }`: when a secret expires,
//!   an RFC 3339 instant to the millisecond at the finest, or `null` for a
//!   secret issued for no time, and the instant it is asked at. `expect` is
//!   `{ "ok": { "expired": <bool> } }`, what `Secret::expired_at` answers:
//!   whether `at` is its expiry or later, and never for a secret issued for
//!   no time.
//! - `same/…`: `input` is `{ "held", "presented" }`, a secret's value and a
//!   text that came with a request. `expect` is `{ "ok": { "matches":
//!   <bool> } }`, what `Secret::matches` answers of the text's UTF-8:
//!   whether the two are the same bytes.
//! - `bound/read/…`: `input` is `{ "hosts" }`, the hosts a secret is bound
//!   to, as they are written. `expect` is `{ "ok": [ … ] }`, each host once
//!   in the form it is matched in, as `Bound::hosts` lists them: the names
//!   first, in the order of their bytes, then the IPv4 addresses and then
//!   the IPv6 addresses, each by its number, an IPv6 address in brackets as
//!   RFC 5952 writes it. Where an entry is no host, `expect` is
//!   `{ "error": "not_a_host", "place", "reason", "at" }`: where the entry
//!   stands, the first being 1, the name of its fault and the byte of the
//!   entry the fault is at.
//! - `bound/sent/…`: `input` is `{ "bound", "name", "value", "host",
//!   "secure" }`: a secret of that name, `null` for none, and that value,
//!   bound in turn to each of `bound`, a `{ "hosts", "plain" }` that takes
//!   plain `http` where `plain` says so, and to nothing where the list is
//!   empty; and the host of a request's URL as it is written, `null` where
//!   the URL has none, reached over `https` where `secure` says so. With
//!   `derived`, what is asked and shown is the secret `Secret::derived`
//!   makes from that one, its value the value followed by `-derived`.
//!   `expect` is `{ "ok": { "refused", "printed" } }`: `refused` is `null`
//!   where the secret may be sent there, and otherwise `{ "kind", "secret",
//!   "host" }`, what `Secret::misdirected` answers: `hostless`, `unlisted`
//!   or `plain`, the secret's name and the host in the form it is matched
//!   in, each `null` where there is none. `printed` is whether `value`
//!   stands in any rendering of the refusal, of the bound secret or of what
//!   a request keeps of it, which it never does.

#[cfg(test)]
mod runner {
    use jiff::Timestamp;
    use lunarlight_secret::{Bound, REDACTED, Secret, SecretText, redaction, without_secrets};
    use lunarlight_testkit::vectors::Vector;
    use lunarlight_withheld::{
        Quoted, Withholder, is_secret, login, path_without_credentials, withheld, withheld_by,
        withheld_text, without_credentials, without_query,
    };
    use serde::Deserialize;
    use serde_json::{Value as Json, json};

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Drawn {
        texts: Vec<String>,
    }

    fn drawn(input: Json) -> Json {
        let input: Drawn = serde_json::from_value(input).unwrap();
        let shown = |text: &String| {
            json!({
                "address": SecretText::plain(text).without_credentials(),
                "path": path_without_credentials(text),
            })
        };
        json!({ "ok": input.texts.iter().map(shown).collect::<Vec<_>>() })
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Repeated {
        #[serde(rename = "repeated")]
        pieces: Vec<String>,
        front: String,
        bytes: usize,
    }

    fn repeated(input: Json) -> Json {
        let Repeated {
            pieces,
            front,
            bytes,
        } = serde_json::from_value(input).unwrap();
        let shown = |text: &str| {
            json!({
                "address": SecretText::plain(format!("https://a/{text}")).without_credentials().len(),
                "path": path_without_credentials(text).len(),
                "withheld": withheld_text(text).len(),
            })
        };
        let both = |piece: &String| {
            let alone = piece.repeat(bytes / piece.len());
            let behind = format!("{}{alone}", front.repeat(bytes));
            json!({ "alone": shown(&alone), "behind": shown(&behind) })
        };
        json!({ "ok": pieces.iter().map(both).collect::<Vec<_>>() })
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Setting {
        name: String,
    }

    fn setting(input: Json) -> Json {
        let input: Setting = serde_json::from_value(input).unwrap();
        json!({ "ok": { "secret": is_secret(&input.name) } })
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Lines {
        lines: Vec<String>,
    }

    fn lines(input: Json) -> Json {
        let input: Lines = serde_json::from_value(input).unwrap();
        let worded = Withholder::new("(set, not shown)").unwrap();
        let answers: Vec<Json> = input
            .lines
            .iter()
            .map(|line| {
                let line = line.as_str();
                json!({
                    "withheld": withheld(line),
                    "text": withheld_text(line),
                    "query": without_query(line),
                    "credentials": without_credentials(line),
                    "none": withheld_by(line, &|_| false),
                    "all": withheld_by(line, &|_| true),
                    "secret": is_secret(line),
                    "login": login(line),
                    "worded": worded.withheld_text(line),
                    "marker": Withholder::new(line).is_some(),
                })
            })
            .collect();
        json!({ "ok": answers })
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Strict {
        #[serde(rename = "strict")]
        lines: Vec<String>,
    }

    fn strict(input: Json) -> Json {
        let input: Strict = serde_json::from_value(input).unwrap();
        let strict = Withholder::default().strict();
        let worded = Withholder::new("(set, not shown)").unwrap().strict();
        let shown = |line: &String| {
            json!({
                "withheld": strict.withheld(line),
                "all": strict.withheld_by(line, &|_| true),
                "credentials": strict.without_credentials(line),
                "path": strict.path_without_credentials(line),
                "worded": worded.withheld_text(line),
            })
        };
        json!({ "ok": input.lines.iter().map(shown).collect::<Vec<_>>() })
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Said {
        said: String,
        most: usize,
    }

    fn excerpt(input: Json) -> Json {
        let input: Said = serde_json::from_value(input).unwrap();
        json!({ "ok": Quoted::excerpt(&input.said, input.most).as_str() })
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Known {
        value: String,
        name: Option<String>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Holding {
        text: String,
        secrets: Vec<Known>,
        named: bool,
    }

    fn taken_out(input: Json) -> Json {
        let input: Holding = serde_json::from_value(input).unwrap();
        let secrets: Vec<Secret<String>> = input
            .secrets
            .into_iter()
            .map(|known| Secret::named_if(known.name.as_deref(), known.value))
            .collect();
        let taken = without_secrets(&input.text, &secrets, |secret| {
            if input.named {
                secret.redacted()
            } else {
                REDACTED.to_owned()
            }
        });
        json!({ "ok": taken })
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Named {
        redaction: Option<String>,
    }

    fn redacted(input: Json) -> Json {
        let input: Named = serde_json::from_value(input).unwrap();
        json!({ "ok": redaction(input.redaction.as_deref()) })
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Asked {
        expires: Option<String>,
        at: String,
    }

    fn expired(input: Json) -> Json {
        let input: Asked = serde_json::from_value(input).unwrap();
        let secret = Secret::<String>::named("TOKEN", "hunter2");
        let secret = match input.expires {
            Some(expires) => secret.with_expires(expires.parse::<Timestamp>().unwrap()),
            None => secret,
        };
        let at: Timestamp = input.at.parse().unwrap();
        json!({ "ok": { "expired": secret.expired_at(at) } })
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Presented {
        held: String,
        presented: String,
    }

    fn matched(input: Json) -> Json {
        let input: Presented = serde_json::from_value(input).unwrap();
        let held = Secret::<String>::new(input.held);
        json!({ "ok": { "matches": held.matches(input.presented.as_bytes()) } })
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Listed {
        hosts: Vec<String>,
    }

    fn bound_read(input: Json) -> Json {
        let input: Listed = serde_json::from_value(input).unwrap();
        match Bound::new(&input.hosts) {
            Ok(bound) => {
                let hosts: Vec<String> = bound.hosts().map(ToString::to_string).collect();
                json!({ "ok": hosts })
            }
            Err(refused) => json!({
                "error": refused.kind(),
                "place": refused.place(),
                "reason": refused.reason().name(),
                "at": refused.at(),
            }),
        }
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Binding {
        hosts: Vec<String>,
        plain: bool,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Sent {
        bound: Vec<Binding>,
        name: Option<String>,
        value: String,
        #[serde(default)]
        derived: bool,
        host: Option<String>,
        secure: bool,
    }

    fn bound_in_turn(secret: Secret<String>, bindings: &[Binding]) -> Secret<String> {
        bindings.iter().fold(secret, |secret, binding| {
            let bound = Bound::new(&binding.hosts).unwrap();
            secret.bound_to(if binding.plain {
                bound.over_plain()
            } else {
                bound
            })
        })
    }

    #[derive(Deserialize)]
    #[serde(untagged, deny_unknown_fields)]
    enum Piece {
        Plain {
            plain: String,
        },
        Secret {
            value: String,
            name: Option<String>,
            #[serde(default)]
            bound: Vec<Binding>,
        },
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Pieces {
        pieces: Vec<Piece>,
        derived: Option<String>,
    }

    fn text_of(pieces: Vec<Piece>) -> SecretText {
        pieces
            .into_iter()
            .fold(SecretText::default(), |text, piece| match piece {
                Piece::Plain { plain } => text.and(plain),
                Piece::Secret { value, name, bound } => {
                    let secret = Secret::named_if(name.as_deref(), value);
                    text.and_secret(bound_in_turn(secret, &bound))
                }
            })
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Address {
        address: Vec<Piece>,
    }

    fn address(input: Json) -> Json {
        let input: Address = serde_json::from_value(input).unwrap();
        json!({ "ok": text_of(input.address).without_credentials() })
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Path {
        path: String,
    }

    fn path(input: Json) -> Json {
        let input: Path = serde_json::from_value(input).unwrap();
        json!({ "ok": path_without_credentials(&input.path) })
    }

    fn whole(input: Json) -> Json {
        let input: Pieces = serde_json::from_value(input).unwrap();
        let text = text_of(input.pieces);
        let whole = match input.derived {
            Some(value) => text.derived(value),
            None => text.whole(),
        };
        let bound = whole.bound().map(|bound| {
            let hosts: Vec<String> = bound.hosts().map(ToString::to_string).collect();
            json!({ "hosts": hosts, "plain": bound.takes_plain() })
        });
        let shown = format!(
            "{whole} {whole:?} {}",
            serde_json::to_string(&whole).unwrap()
        );
        json!({ "ok": {
            "value": whole.expose(),
            "name": whole.name(),
            "bound": bound,
            "printed": shown.contains(whole.expose().as_str()),
        } })
    }

    fn bound_sent(input: Json) -> Json {
        let input: Sent = serde_json::from_value(input).unwrap();
        let secret = Secret::named_if(input.name.as_deref(), input.value.clone());
        let mut secret = bound_in_turn(secret, &input.bound);
        if input.derived {
            secret = secret.derived(format!("{}-derived", input.value));
        }
        let refused = secret.misdirected(input.host.as_deref(), input.secure);
        let shown = [
            format!(
                "{secret} {secret:?} {:?} {:?}",
                secret.bound(),
                secret.carried()
            ),
            serde_json::to_string(&secret).unwrap(),
            refused
                .as_ref()
                .map(|refused| format!("{refused} {refused:?} {refused:#?}"))
                .unwrap_or_default(),
        ];
        let refused = refused.map(|refused| {
            json!({
                "kind": refused.kind(),
                "secret": refused.secret(),
                "host": refused.host(),
            })
        });
        let printed = shown.iter().any(|shown| shown.contains(&input.value));
        json!({ "ok": { "refused": refused, "printed": printed } })
    }

    fn answer_case(case: &str, input: Json) -> Json {
        if let Some(case) = case.strip_prefix("bound/") {
            return match case.split('/').next() {
                Some("read") => bound_read(input),
                Some("sent") => bound_sent(input),
                _ => panic!("bound/{case}: no such kind of case"),
            };
        }
        match case.split('/').next() {
            Some("setting") => setting(input),
            Some("strict") => strict(input),
            Some("withheld") => lines(input),
            Some("excerpt") => excerpt(input),
            Some("without-secrets") => taken_out(input),
            Some("whole") => whole(input),
            Some("address") => address(input),
            Some("path") => path(input),
            Some("drawn") => drawn(input),
            Some("repeated") => repeated(input),
            Some("redaction") => redacted(input),
            Some("expired") => expired(input),
            Some("same") => matched(input),
            _ => panic!("{case}: no such kind of case"),
        }
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/secret"),
            "secret",
            |vector: Vector| {
                let answer = answer_case(&vector.case, vector.input);
                (vector.expect, answer)
            },
        )
        .unwrap();
    }
}
