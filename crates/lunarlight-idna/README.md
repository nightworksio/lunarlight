# lunarlight-idna

Layer 0, base: a domain name in any script, as IDNA reads it.

A name a person types in their own script reaches DNS written in
ASCII, each label that holds more than ASCII written in Punycode after
`xn--`. Two standards say which names may be written so and how. A
reader that checks a name against one and a client that sends it by the
other disagree on what the name is, so both are written here once, over
one set of Unicode's tables:

- IDNA2008 (RFC 5890 to 5893), which says what a registered name holds:
  `u_label`, a label in any script as RFC 5891 takes one; `a_label`,
  the U-label an `xn--` label writes; and `bidi_domain`, the Bidi rule
  a name with a label written right to left holds each label to.
- UTS #46, which says how a name a person typed is read: `to_ascii`
  and `to_unicode` map it, fold its case and width, normalise it and
  check each label by the `Options` a caller asks, as a browser reads
  a URL's host.
- `host`, a host name as DNS writes it in ASCII, RFC 1123's grammar
  with the root's dot or a wildcard where a caller's standard takes
  one: the one check of a host's name every component holds a name to.
  Its answers are in `vectors/idna/host/`, for every implementation of
  the grammar that reads them.
- `punycode`, RFC 3492's encoding, which both read.

The vectors of `vectors/idna/` ask all of it, the tests Unicode publishes
for UTS #46 and for the normalization of a label among them.

Every property is read at Unicode 17.0.0, from the tables of
`lunarlight-unicode`, which are written from the Unicode Character
Database and UTS #46's mapping table of that version.

Every sum is checked, and a label is held to `MOST_LABEL_CHARACTERS`
before a rule that reads the whole label for each of its characters
reads it.

## Lunarlight

One of [Lunarlight](../../README.md)'s independent components: take it alone,
and it brings only the components below it. It is open source under the
[MIT licence](../../LICENSE-MIT) or the [Apache License 2.0](../../LICENSE-APACHE),
as you choose.
