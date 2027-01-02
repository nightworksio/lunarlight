# @nightworksio/lunarlight-secret

Secret values that cannot be printed. A secret shows as the same marker as in
the Rust crate `lunarlight-secret`, and the package runs in Node, in a browser
and in a Cloudflare Worker.

```ts
import { Secret, SecretText } from '@nightworksio/lunarlight-secret';

const password = Secret.named('CACHE_PASSWORD', process.env.CACHE_PASSWORD ?? '');
const url = SecretText.of('redis://cache:').andSecret(password).and('@cache.example');

console.log(`${url}`); // redis://cache:[REDACTED:CACHE_PASSWORD]@cache.example
await connect(url.expose()); // the one place the password is written out
```

- A `Secret` is one value, with the name its configuration gives it where it
  has one. Its string, its JSON and what Node's inspector prints are its
  redaction, `[REDACTED]` or `[REDACTED:NAME]`. The value is held in a private
  field, so `Object.entries`, `structuredClone` and the inspector told to show
  what is hidden do not reach it. `expose()` is the only way out.
  `Secret.standIn(name)` holds the place of a secret in a request written and
  never sent, a dry run's: its value, `STAND_IN`, is one every header takes
  and no credential, and it shows the name as the real secret would.
- A `SecretText` is a text that may carry secrets, such as a URL or a header
  value, kept as its pieces so that showing it never has to find the secret in
  it again. `expose()` writes it with its values, `secrets()` hands over its
  secrets and `holdsSecret()` says whether it has any.
- `withoutSecrets` takes the values of known secrets out of a text that was
  never held in pieces, such as a client's account of a failure that quotes
  the URL it failed on, with what its caller writes for each in its place.
  Values that overlap are taken out as one run, named by the longest.
- `Secrets` is the port a component asks for a secret by name through, an
  interface alone: each host writes its own over what it has.
- `secret.onlyTo(['api.example'])` binds a secret to the only hosts it may
  be sent to, and to `https`; `boundTo(Bound.of(hosts).overPlain())` lets it
  go over plain `http` too. A host is a name or an address, matched exactly:
  no wildcard, any port. Bound again, a secret is narrowed, never widened.
- `misdirected(host, secure)` says why a bound secret may not go to a host,
  as a `Misdirected`: `hostless`, `unlisted` or `plain`, with the secret's
  name and the host, and never the value. `Bound.admits` judges a host alone.
- `derived(value)` makes a secret from another, which keeps its name and its
  hosts. `carried()` is what a request keeps of a bound secret written into
  its body, a `Carried`: the name and the hosts, without the value.
  `SecretText.carried()` lists those of a text, and `bound()` is where the
  whole text may go.
- `SecretText.withoutCredentials()` is a URL as a log shows it: no secret, no
  login, no query, whether a piece was called plain or not.
  `pathWithoutCredentials` shows a path held without its address the same way.
- `SecretText.whole()` is a whole text as one secret, and `derived(value)` a
  secret of another value made from one, such as a URL spelled again. Either
  goes where the text may, under the name of the one bound secret in it, or of
  its one secret where none is bound.
- `Host.read` is the one reading of a host on a list. It refuses an entry by
  a `HostError`, and `Bound.of` by a `BoundError` that names the entry's
  place, its fault and the byte, and never the entry. An A-label is taken
  where UTS #46 gives the name back as written, which `idna` reads over the
  Rust crate's tables, on every platform alike.
- A `SecretBytes` is a secret that is bytes, such as a key, shown as a
  `Secret` is. Its bytes are copied in when it is made and out by `expose()`,
  so nothing outside it changes what it holds.
- A `SecretBytes` is bound to hosts as a `Secret` is, with the same
  `onlyTo`, `boundTo`, `bound`, `derived`, `carried` and `misdirected`.
  `derivedText` and `SecretBytes.derivedFrom` make a text from bytes and
  bytes from a text, and keep the name and the hosts.
- `HoldsSecret` is what a value made from secret bytes extends, as every key
  of `@nightworksio/lunarlight-crypto` does: it is shown as the secret it
  holds, and its bytes leave only through a method of its own whose name
  starts with `expose`. Its `bound()` is the hosts that secret is bound to.
- `REDACTED` is the marker. One spelling for the whole of Lunarlight, so a scan
  for `REDACTED_PREFIX`, `[REDACTED`, finds every place a value was taken out.
  `redaction(name)` is what a secret of that name shows, for a redactor that
  writes one by a name it holds no secret of.
- `withExpires(at)` gives a secret issued for a time, such as a token minted
  for an hour, the instant it stops being good, which is no secret: `expires`
  answers it, and `expiredAt(now)` says whether it has passed at the instant
  the caller's clock tells, that instant included. A secret issued for no time
  never expires. A `SecretBytes` carries one the same way.
- `Withholder`, with `withheld`, `withheldBy`, `withheldText`, `withoutQuery`
  and `withoutCredentials`, takes credentials out of another service's words
  before an operator is shown them, by the rules of the Rust crate's
  `withheld` module; `login` finds the login an address carries.
  `@nightworksio/lunarlight-problem` re-exports them. A word is read by
  Unicode's letters, small letters and numbers as the crate
  `lunarlight-unicode` has them, read through
  `@nightworksio/lunarlight-unicode`, so it is read alike in every
  runtime.
  `strict()` withholds what only may be a credential as well: what follows a
  path segment that holds such a word anywhere (`/rsskey/x`), and every run of
  20 letters and digits or more that holds both.
- `sameAs` compares two secrets, or two secrets' bytes, by their name, a
  secret's expiry, the hosts a `Secret` is bound to and every byte of their
  values, whatever the first difference. `matches(presented)` tells whether bytes a request presented
  are a secret's value, and `same(held, presented)` whether any two are, in
  time that follows the length presented alone and tells neither where they
  differ nor how long the held one is, as the Rust crate compares them.

## What is the crate's alone

- `EnvSecrets`, which finds the secrets an operator gave in the environment, a
  file or a directory of them, and refuses one given in two ways. An
  application here hands the values over by a `Secrets` of its own.
- `SecretError`, why one was not found, which that reading answers.
