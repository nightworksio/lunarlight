# nightworksio/lunarlight-token

Short signed tokens for a purpose, with an expiry, for a magic link, an
invite or a consent value, as the Rust crate `lunarlight-token` makes and
reads them: the same tokens, byte for byte, the same hashes and the same
refusals by the same names. PHP 8.4, and sodium for an Ed25519 key.

```php
use Lunarlight\Clock\SystemClock;
use Lunarlight\Crypto\SharedKey;
use Lunarlight\Secret\Secret;
use Lunarlight\Token\Expect;
use Lunarlight\Token\Hash;
use Lunarlight\Token\Keys;
use Lunarlight\Token\Mint;
use Lunarlight\Token\Signing;

$key = SharedKey::of(Secret::named('TOKEN_KEY', $thirtyTwoRandomBytes));
$signing = Signing::hmac('2026-12', $key);
$keys = Keys::none()->hmac('2026-12', $key);
$clock = new SystemClock();

$minted = $signing->mint($clock, new Mint('invite', 86_400)->subject('project-7'));
$link = 'https://example.test/join?token=' . $minted->token->expose();
$kept = (string) $minted->hash; // 'sha256:…', what the store keeps; never the token

$claims = $keys->read($clock, $presented, new Expect('invite'));
$claims->subject; // 'project-7'
// Used once: the store writes the hash only where nothing is there yet.
$claims = $claims->once($store->addIfAbsent((string) $claims->spend->hash, $claims->spend->until));
```

- A token is `llt1.<key id>.<purpose>.<issued>.<expires>.<nonce>.<subject>.<signature>`,
  URL-safe ASCII, each part written one way, so a token has one hash.
  `vectors/token/README.md` in the repository writes the form whole.
- `Signing` is the one key new tokens are signed with: HMAC-SHA-256 under
  a shared key of 32 bytes or more, or Ed25519. `Keys` is every key a
  token is read under, by its id, so a key is rotated by signing with a new
  one while the old one still reads. A token names no algorithm; its key
  does.
- `Keys::read` checks the purpose expected, the form, the version, the key
  id, the signature, the purpose and the times against the clock with a
  leeway of a minute by default, in that order, and believes nothing a
  token claims before its signature holds. Each refusal is a `TokenError`
  whose `kind()` is the same in every language: `malformed`,
  `unknown_version`, `unknown_key`, `bad_signature`, `wrong_purpose`,
  `not_yet_valid`, `expired` and `already_used`, and the kinds of the
  caller's own input. A `TokenError` explains itself as a `Problem`.
- A token used once is spent by the caller's store with one
  compare-and-set on its hash, never a read and then a write;
  `Claims::once` takes whether that write was the first.
- A `Token` is a secret: printing, dumping and encoding it write its
  redaction, and it leaves only through `expose()`. Its owner keeps it as
  a `Hash`, compared in constant time. `Token::random()` makes a token of
  32 random bytes alone, for one looked up by its hash.
