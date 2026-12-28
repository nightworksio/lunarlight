# lunarlight-textmark

Layer 0, base: a name put around a text so that nothing of it is seen,
and the names a text holds read back with where each is.

A page shows a sentence, and somebody wants to know which entry of a
catalog it is: to take a picture of it for a translator, or to open it
from the page. Between the catalog and the page are an application, its
templates and a browser, none of which keep track.

So the text carries its own name: `mark` puts it around the text
before the application reads it, in characters that are drawn as
nothing, and `read` finds it in whatever the page came to.

```rust
use lunarlight_textmark::{mark, read};

let marked = mark("Sign in failed", "auth.failed")?;
assert_ne!(marked, "Sign in failed");

let page = format!("Error: {marked}.");
let reading = read(&page);
assert_eq!(reading.plain(), "Error: Sign in failed.");
let [found] = reading.marks() else { unreachable!() };
assert_eq!(found.name(), "auth.failed");
assert_eq!(&reading.plain()[found.plain()], "Sign in failed");
assert!(found.is_whole());
```

## How a marker is written

A marker is U+200C, the zero width non-joiner, and then tag characters,
the invisible twins of ASCII from U+E0020 to U+E007E. As ASCII, the
marker before a text is `(`, the name, four characters that check it,
and `|`; the one after it is `)`, the same four, and `|`.

A byte of the name that is no ASCII sign, or is a space or one of `(`,
`)`, `|` and `%`, is `%` and two hexadecimal digits. The check is
`OpenPGP`'s CRC-24 of the name in the alphabet of base64url.

So an end says which start it closes, a marker that was cut or changed
is a `Fault` and never another name, and names nest and cross.

## What becomes of a marked text

- Escaping for HTML, XML, JSON, PHP, PO and YAML and reading it back
  leaves a marker as it was, and so do NFC and NFKC, a change of case, a
  trim and the folding of white space. NFKC's casefolding, which takes
  away what is drawn as nothing, takes it away.
- A marker is put within the white space a text begins and ends with, so
  that a page folds and drops that space as it does without one.
- Neither character is syntax of ICU's messages, MF2, Laravel, `printf`
  or i18next. A message that says one of several texts is marked around
  each by `mark_each`.
- A text of `n` ASCII signs as its name is longer by `2n + 26` units of
  UTF-16, which is what JavaScript's `length` counts, and by `4n + 54`
  bytes of UTF-8. A program that cuts a text at a length cuts a marked
  one sooner.
- A line breaks where it did, and a count of graphemes is one more where
  a marker begins the text or follows a line's end, and the same
  elsewhere.
- A text runs the way it did, from the left or from the right: the
  bidirectional algorithm passes over both characters, and so does
  `dir="auto"` as it looks for the first letter that has a direction.
- A syntax whose placeholder ends where a character is not of a name may
  take a marker into the name, as vue-i18n does after a `@:key` at the
  end of a text. There the part `mark_each` marks ends before it.
- The first letter of a text is not its first character. PHP's `ucfirst`
  and a style sheet's `::first-letter` do nothing to a marked text.

A marker is for a build that is looked at and not one that is shipped: a
screen reader or a font may name what it does not know, and a text that
is copied takes its name along.

## Lunarlight

One of [Lunarlight](../../README.md)'s independent components: take it alone,
and it brings only the components below it. It is open source under the
[MIT licence](../../LICENSE-MIT) or the [Apache License 2.0](../../LICENSE-APACHE),
as you choose.
