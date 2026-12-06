# nightworksio/lunarlight-locale

Language tags, and the best match between the languages someone asked for
and the ones there are. It answers as the Rust crate `lunarlight-locale`
does, and the shared vectors in `vectors/locale` hold both to that. PHP 8.4
and `nightworksio/lunarlight-bytes`, the helpers the Lunarlight packages
share, with no `intl`.

```php
use Lunarlight\Locale\AcceptLanguage;
use Lunarlight\Locale\Spelling;
use Lunarlight\Locale\Tag;

$available = [Tag::parse('en'), Tag::parse('nl')];
$chosen = AcceptLanguage::read($_SERVER['HTTP_ACCEPT_LANGUAGE'] ?? '')->lookup($available);

(string) Tag::parse('ZH-hant-tw'); // 'zh-Hant-TW'
(string) Tag::parse('iw')->canonical(); // 'he'
Tag::parse('en-UK')->validate(); // throws a TagError: unregistered
(string) Spelling::Posix->read('pt_BR.UTF-8'); // 'pt-BR'
(string) Tag::parse('zh-TW')->maximize(); // 'zh-Hant-TW'
```

- `Tag` reads a tag as RFC 5646 (BCP 47) defines it, writes it in the case
  the RFC recommends, gives its canonical form and asks the IANA registry
  whether its subtags exist.
- `Languages::lookup` chooses one tag for a list of `Range`s and
  `Languages::filter` all that match (RFC 4647). `Languages::fallbacks` is
  where to look for a text that may not be translated.
- `AcceptLanguage` reads the header, which a stranger wrote: what cannot be
  read is passed over.
- `Spelling` reads a language as another system writes it and writes a tag
  back the same way: `Spelling::Posix` (`sr_RS@latin`),
  `Spelling::Android` (`pt-rBR`, `b+sr+Latn`) and
  `Spelling::Underscored` (`zh_Hant_TW`). A part that cannot be said on
  both sides is refused rather than left out.
- `Tag::maximize` adds the script and region a tag leaves out, as CLDR
  finds them likely, and `Tag::minimize` takes away what it would add
  (UTS #35, Likely Subtags).

A `TagError` carries a `Fault`, whose value is the kind the error has in
every language: `too_long`, `malformed`, `repeated`, `unregistered`,
`unspellable` or `no_likely_subtags`.

## With ext-lunarlight

Where `ext-lunarlight` is loaded and carries `locale` at this package's
version, the extension reads, matches and spells, and this package's classes
hold its objects. Anywhere else, as on NativePHP mobile, the package's own
PHP answers the same. Nothing in an application changes between the two.

## Data

The data is that of `crates/lunarlight-locale/data/`, built into the
package: the IANA language subtag registry, which IANA releases under
CC0 1.0, and CLDR's likely subtags and aliases, which Unicode releases under
the Unicode License v3.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components: take it
alone. It is source-available under the
[Hippocratic License 3.0](../../../LICENSE.md), which is not an open-source
licence; [NOTICE.md](../../../NOTICE.md) says why.
