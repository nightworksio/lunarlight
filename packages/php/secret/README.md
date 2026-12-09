# nightworksio/lunarlight-secret

Secret values that cannot be printed, dumped or serialised. A secret shows
as the same marker as in the Rust crate `lunarlight-secret`. PHP 8.4, and
no other package.

```php
use Lunarlight\Secret\Secret;
use Lunarlight\Secret\SecretText;

$password = Secret::named('CACHE_PASSWORD', getenv('CACHE_PASSWORD') ?: '');
$url = SecretText::of('redis://cache:')->thenSecret($password)->then('@cache.example');

echo $url; // redis://cache:[REDACTED:CACHE_PASSWORD]@cache.example
connect($url->expose()); // the one place the password is written out
```

- A `Secret` is one value, with the name its configuration gives it where
  it has one. Printing it, `var_dump`, `print_r`, `var_export` and
  `json_encode` write its redaction, `[REDACTED]` or `[REDACTED:NAME]`,
  and it cannot be serialised. `expose()` is the only way out.
- A `SecretText` is a text that may carry secrets, such as a URL or a
  header value, kept as its pieces so that showing it never has to find the
  secret in it again. `expose()` writes it with its values, and
  `redacted()` without.
- `HoldsSecret` is what a value made from a secret uses to be shown only as
  that secret, as every key of `nightworksio/lunarlight-crypto` does:
  printing it, dumping it and `json_encode` write the secret's redaction,
  and it cannot be serialised.
- `sameAs` compares two secrets by their name and every byte of their
  values, whatever the first difference.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components: take it
alone. It is source-available under the
[Hippocratic License 3.0](../../../LICENSE.md), which is not an open-source
licence; [NOTICE.md](../../../NOTICE.md) says why.
