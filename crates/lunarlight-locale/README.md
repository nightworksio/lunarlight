# lunarlight-locale

Layer 1, values: language tags, and the best match between the languages
someone asked for and the ones there are.

- `Tag` reads a language tag as RFC 5646 (BCP 47) defines it.
  `Tag::canonical` gives the one form of the tags that mean the same,
  and `Tag::validate` asks the IANA registry whether its subtags exist.
- `lookup` chooses one tag for a list of `Range`s, and `filter` all
  that match (RFC 4647). `fallbacks` is where to look for a text that
  may not be translated, and `shortened` what a lookup tries for one
  range, a subtag shorter each time.
- `AcceptLanguage` reads the header, which a stranger wrote.
- `Tag::maximize` adds the script and region a tag leaves out, as
  CLDR finds them likely, and `Tag::minimize` takes away what it would
  add.
- `Spelling` reads a language as another system writes it, such as
  `pt_BR` in a POSIX locale or `pt-rBR` in an Android resource, and
  writes a tag back the same way, or says that it cannot.

The data is the IANA registry, and CLDR's likely subtags and aliases,
each in its own file, so that what is not used is not carried.

With the `problem` feature, which is off by default, a `TagError`
explains itself as a `lunarlight_problem::Problem`.

The PHP and TypeScript implementations answer the same cases, in
`vectors/locale/`.

## Lunarlight

One of [Lunarlight](../../README.md)'s independent components: take it alone,
and it brings only the components below it. It is source-available under the
[Hippocratic License 3.0](../../LICENSE.md), which is not an open-source
licence; [NOTICE.md](../../NOTICE.md) says why.
