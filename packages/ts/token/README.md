# @nightworksio/lunarlight-token

Short signed tokens for a purpose, with an expiry, for a magic link, an
invite or a consent value, as the Rust crate `lunarlight-token` makes and
reads them: the same tokens, byte for byte, the same hashes and the same
refusals by the same names. It signs and checks through the
crypto-rustcrypto package, which asks WebCrypto, and needs nothing of
Node's: it runs in a Worker as it does in Node.

```ts
import { systemClock } from '@nightworksio/lunarlight-clock';
import { SharedKey } from '@nightworksio/lunarlight-crypto';
import { SecretBytes } from '@nightworksio/lunarlight-secret';
import { Keys, Signing } from '@nightworksio/lunarlight-token';

const key = SharedKey.of(new SecretBytes(thirtyTwoRandomBytes, 'TOKEN_KEY'));
const signing = Signing.hmac('2026-12', key);
const keys = Keys.none().hmac('2026-12', key);

const minted = await signing.mint(systemClock, {
    purpose: 'invite',
    lasts: 86_400,
    subject: 'project-7',
});
const link = `https://example.test/join?token=${minted.token.expose()}`;
const kept = minted.hash.toString(); // 'sha256:…', what the store keeps; never the token

const claims = await keys.read(systemClock, presented, { purpose: 'invite' });
claims.subject; // 'project-7'
// Used once: the store writes the hash only where nothing is there yet.
claims.once(await store.addIfAbsent(claims.spend.hash.toString(), claims.spend.until));
```

- A token is a JWT (RFC 7519) held to RFC 8725, which any JWT library
  checks, given the key: its `typ` is the purpose and `+jwt`, so a token of
  one purpose never passes for another's, and it has one text and one
  hash. `vectors/token/README.md` in the repository writes the form whole.
- A purpose of `STANDARD_TYPES`, such as `at` or `logout`, is refused, as
  its token would be a real one of that standard's to whoever takes the
  same key.
- `Signing` is the one key new tokens are signed with: HMAC-SHA-256 under
  a shared key of 32 bytes or more, or Ed25519. `Keys` is every key a
  token is read under, by its id, so a key is rotated by signing with a new
  one while the old one still reads. The algorithm is the key's, and a
  token that names another, `none` among them, is refused.
- `Keys.read` checks what is expected, the form, the key id, the
  algorithm, the signature, the purpose, the claims, the issuer and the
  audience, and the times against the clock with a leeway of a minute by
  default, in that order, and reads nothing a token claims before its
  signature holds.
- Each refusal is a `TokenError` whose `kind` is the same in every
  language: `malformed`, `unknown_key`, `wrong_algorithm`,
  `bad_signature`, `wrong_purpose`, `wrong_issuer`, `wrong_audience`,
  `not_yet_valid`, `expired` and `already_used`, and the kinds of the
  caller's own input. A `TokenError` explains itself as a `Problem`.
- Where more than one application issues or reads tokens, `mint` takes an
  `issuer` and an `audience`, and `Keys.read` the ones it expects. A token
  that says whom it is for is refused where the reader does not say who it
  is.
- A token used once is spent by the caller's store with one
  compare-and-set on its hash, never a read and then a write;
  `Claims.once` takes whether that write was the first.
- A `Token` is a secret: printing, inspecting and encoding it write its
  redaction, and it leaves only through `expose()`. Its owner keeps it as
  a `Hash`, compared in constant time. `Token.random()` makes a token of
  32 random bytes alone, for one looked up by its hash.

One-time codes go beside a link, for the person who types them in from a
mail:

```ts
import { Codes, KeptCode } from '@nightworksio/lunarlight-token';

const codes = Codes.of(SharedKey.of(new SecretBytes(otherThirtyTwoBytes, 'CODE_KEY')));
const { code, kept } = await codes.mint('sign-in', 'ada@example.test');
send(code.expose()); // six digits, written into the mail
store(kept.toString()); // 'hmac-sha256:…', the HMAC of the purpose, the subject and the code

// Each try counts; the store ends the code after a few.
const holds = await codes.holds(KeptCode.read(stored), 'sign-in', 'ada@example.test', typed);
```

- A code is 6 digits unless `digits(n)` asks for 6 to 10, each drawn from
  eight random bytes, a draw in the last short run of the remainders put
  back, so every code is as likely as any other.
- It is kept as the HMAC-SHA-256 under its own shared key of a label, the
  purpose, the code and the subject, so a copy of the store opens nothing
  and a code kept for one person or purpose holds for no other. A
  presented code is compared in constant time, and one that is not as many
  digits holds nothing.
- A code carries no time and no count: its kept form lives in the
  caller's store, which keeps it a few minutes under a time-to-live, takes
  it out at its first hold with one compare-and-delete, and counts the
  tries per purpose and subject across every code minted for them, so a
  new code does not start the count again.
- A token carries its expiry because nothing is looked up to read it. A
  code is only checked against a record the caller looked up, which holds
  its use and its tries too, so its time is kept there as well.

TOTP (RFC 6238) is the second factor an authenticator app shows:

```ts
import { Totp } from '@nightworksio/lunarlight-token';

const totp = Totp.draw(); // 20 random bytes
draw(totp.uri('Notes', 'ada@example.org').expose()); // once, as a QR code an app reads
show(totp.base32().expose()); // and as text, for an app that reads none; keep it sealed

const step = await Totp.fromBase32(kept).check(systemClock, typed, lastStep);
if (step !== undefined) saveLastStep(step); // a code at or before it holds nothing again
```

- A code is the HMAC-SHA-1 under the secret of the 30-second step since
  1970, truncated as RFC 4226 says to 6 digits, or up to 8 with
  `digits(n)`. `check` holds a code of the step now or one either side,
  and answers the latest step it holds at, past `after`: the caller keeps
  that step, so each code is taken once, and counts the wrong tries.
- The secret is 16 to 64 bytes, drawn as 20, read and written in base32:
  in capitals without padding, and read in either case with spaces and a
  trailing `=`. It never prints, and leaves through `base32().expose()`.

The Rust crate, built as `@nightworksio/lunarlight-wasm` with `token`, is the
engine wherever it can be loaded. Hand it over once, started:

```ts
import { requireWasm, useWasm } from '@nightworksio/lunarlight-token';

await useWasm(import('@nightworksio/lunarlight-wasm')); // true where it is used

// Or, where the package's own code must never answer in its place:
await requireWasm(import('@nightworksio/lunarlight-wasm'));
```

- From then on `Signing.mint`, `Keys.read`, `Token.random`, `Hash.of` and
  `holds`, and the `Codes`' `mint`, `kept` and `holds` answer through the
  module, with the same arguments, answers and refusals. Every key, token and
  code crosses beside the request as a secret, named in its JSON by its
  place; the random bytes are drawn here, from the caller's random or the
  host's, and handed beside them.
- `Hash.read` checks how a hash is written, and `equals`
  compares two, with the package's own code.
- A module that is missing, not started, built without `token`, or of
  another version than this package is refused, and the package's own code
  answers: `whyNot()` says which of those it was, in words for a log.
- A module that breaks off where it panicked is asked nothing more: that call
  and every later one throws an error of the kind `fault`, until a module
  started anew is handed over, and `whyNot()` says so.
- `requireWasm(module)`, or `useWasm(module, { required: true })`, requires
  the module for as long as the package is loaded: a module that is refused
  rejects with a `ModuleRequired`, and so does every call that finds no
  module in use. Its `kind` is `module_required`, and its message says why
  no module is in use.
