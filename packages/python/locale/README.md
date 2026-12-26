# lunarlight-locale

Language tags (RFC 5646), the ranges someone asks for (RFC 4647),
`Accept-Language` (RFC 9110), and how systems spell a language their own
way, in Python, with the engine of the Rust crate `lunarlight-locale`,
reached through `lunarlight-native`.

```python
from lunarlight.locale import AcceptLanguage, Tag

tag = Tag.parse("ZH-hant-tw")
tag.text  # 'zh-Hant-TW'
tag.english_name  # what CLDR calls the language in English
available = [Tag.parse("en"), Tag.parse("nl")]
AcceptLanguage("nl-BE, en;q=0.8").lookup(available)  # the very Tag('nl')
Tag.parse("nl-BE").spelled("posix")  # 'nl_BE'
```

A `Tag` is read from its text or its bytes, as a header or a file hands it
over, and is written in the case RFC 5646 writes each part in; two tags are
equal where they are written alike.

It gives its `parts()`, its `canonical()` form, its `maximize()`d and
`minimize()`d forms by CLDR's likely subtags, its `english_name` and
`own_name`, its `direction`, and `validate()` asks the IANA registry
whether each subtag exists. `Tag.named` finds a language by its English or
its own name.

A `Range` is what someone asks for, and `filter`, `lookup` and
`AcceptLanguage.lookup` choose among the tags you have, answering with the
very objects you handed them; `fallbacks` gives the tags to look for, most
specific first. `Tag.read_spelled` and `Tag.spelled` read and write a
language as POSIX, Android and others spell it, and `Tag.read_any_spelled`
tells the system from the marks only it makes.

`Tag.addressing()` is the words a language addresses its reader with,
formally and informally, as German `Sie` and `du`: or that it has one way
only, or that nothing is known of it. `Tag.address_marks(text)` finds them
in a text, each with whether it is ambiguous and its `start` and `end`,
which count bytes of `text.encode()` as they do in every language.

A refusal raises `TagError`, with the engine's `kind` and the `subtag` it
is refused for. Every answer is the engine's, the answer of the Rust crate,
the PHP extension and the TypeScript package to the cases of
`vectors/locale/`.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components. It is
source-available under the
[Hippocratic License 3.0](../../../LICENSE.md), which is not an open-source
licence; [NOTICE.md](../../../NOTICE.md) says why.
