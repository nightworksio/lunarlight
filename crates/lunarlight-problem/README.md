# lunarlight-problem

Layer 1, values: a problem that says what happened, what it means and what
to do about it.

An error that only names itself sends its reader to the source code. A
`Problem` cannot be built without its three explanations, so one that
explains nothing does not exist.

Its code comes from a registry the calling project declares: Lunarlight
registers no codes of its own, so no project's code space is decided
here. It is always opt-in. A component converts its own error into a
`Problem` only behind a feature that is off by default.

What is here:

- `Problem`, which serialises as an RFC 9457 problem document, and
  writes one as the text a surface answers with, `Problem::document`.
  It carries the `Severity` and the exit code its code is declared
  with, a wait before asking again where one is known, and the problem
  that caused it.
- `Problem::with_member`, an extension member of RFC 9457: a name
  and a JSON value, written into the document after its own members.
  Names and values are bounded, and a `MemberError` says why one is
  refused. A problem shows a member by its name alone.
- `Problem::saying`, a problem whose texts are sentences of a
  catalog: its document holds each one's id and arguments beside
  the English, in the member `message`, so whoever reads it can say it
  in another language. `Sentences` are what was said.
- What a problem says beyond its explanation, where there is more:
  where it stands, a `State`; each other `Remedy` to try, and where
  it is done; and each `Step` of the work it ended part-way, with what
  it `Came` to. A document of a problem that says none holds none.
- `Wire`, the form a problem is written in for whoever called. An
  application chooses it: `Rfc9457`, the problem document, or one of
  its own.
- `codes!`, which declares a project's codes, each a `Code` with
  everything that is published about it.
- `folded`, which says the same problem once, with how many times it
  happened.
- `Explain`, which a component's typed error implements to become a
  problem under the code the caller gives it. The errors of the base
  layer implement it here, because that layer is below this crate and
  cannot name it: `SecretError`, `lunarlight_lines::Error`,
  `DecodeError` and a reader's `Refusal`, the last as its kind explains
  itself, and a reader's `ByteRefusal`, as its kind says in `Unread`
  and whether it is a limit, always, `lunarlight_glob::Error` with the `glob` feature,
  `lunarlight_rand::RandomError` with the `rand` feature,
  `lunarlight_ip::Error` with the `ip` feature,
  `lunarlight_idna::Error` with the `idna` feature,
  `lunarlight_cbor::Error` with the `cbor` feature,
  `lunarlight_units::Error` and `lunarlight_units::time::Error` with the
  `units` feature, `lunarlight_bytes::Error` with the `bytes` feature,
  `lunarlight_clock::NoTimeout` with the `clock` feature,
  `lunarlight_lock::TooManyKeys` with the `lock` feature and
  `lunarlight_textmark::Error` with the `textmark` feature, each off by
  default.
- What every problem's wording passes through: `lunarlight-secret`'s
  `withheld`, which keeps a credential out
  of it, and `still_failing`, for a failure that survived being tried
  again.
- `Retry`, how often to try and how long to wait in between, each wait
  twice the one before as `lunarlight-backoff` works it out. Nothing here
  waits: the caller does, and hands over how many attempts it made. `file` has the
  sentences every reader of a file says when it cannot read or change one.
- `index`, behind the feature of that name: the error index, and the check
  that no published code is removed, reused, moved to another `type` or
  answered with another status, and that each `type` points at its code's
  heading on the page.

## Lunarlight

One of [Lunarlight](../../README.md)'s independent components: take it alone,
and it brings only the components below it. It is open source under the
[MIT licence](../../LICENSE-MIT) or the [Apache License 2.0](../../LICENSE-APACHE),
as you choose.
