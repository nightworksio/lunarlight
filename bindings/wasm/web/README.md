# @nightworksio/lunarlight-web

What the web sends an application and what it pushes back, in one
package: webhooks verified and signed for a catalogue of vendors, ID
tokens checked against their rules, Web Push requests, IP addresses and
their ranges, and URLs.

It holds the wasm module built with webhook whole and its glue, the five
packages and everything they depend on, bundled, and their declarations,
so it needs no Rust, no checkout of Lunarlight and no other package.

```ts
import { clock, crypto, ip, requireModule, secret, url, webhook, webpush } from '@nightworksio/lunarlight-web';

await requireModule(); // once, before the first delivery is verified

const known = webhook.vendors.includes(vendor); // the catalogue's names: 'stripe', 'github', …
const client = ip.Range.key(ip.Address.read(request.headers.get('cf-connecting-ip') ?? ''));
const target = url.Url.parse(given);

const key = crypto.VapidKey.fromBase64url(publicKey, secret.Secret.named('VAPID_PRIVATE_KEY', privateKey));
const sender = new webpush.Sender(clock.systemClock, key, crypto.Subject.of('https://example.org'));
const push = await sender.request(webpush.Subscription.fromJson(stored), webpush.Message.wake(3600));
```

- `webhook`, `openid`, `webpush`, `ip` and `url` are the packages
  `@nightworksio/lunarlight-webhook`, `-openid`, `-webpush`, `-ip` and
  `-url`, each
  whole, under its own name. Their READMEs say what each does.
  `webhook.vendors` names the catalogue's vendors, which
  [webhook-vendors.md](https://github.com/nightworksio/lunarlight/blob/main/.docs/webhook-vendors.md)
  lists.
- `shared`, `encoding`, `clock`, `crypto`, `http` and `secret` are the
  packages the values they take and give are made of: bytes and the texts
  that write them, a clock, a key, a request with its answer, and a
  secret. `signing` holds `sign`, `verify`,
  `sealPush`, `publicOf` and `drawn`, from
  `@nightworksio/lunarlight-crypto-rustcrypto`: what a `webpush.Sender`
  signs and seals with where it is handed nothing else, a private key's
  public half, and a key made of bytes the caller has.
- webhook and openid are the ones of the five with an engine in the
  module. `requireModule()` starts the module that ships beside the
  package and requires it of both: from then on they verify, check an ID
  token and sign with none of their own code, for as long as they are
  loaded, and a call that finds no module in use throws a
  `ModuleRequired`. Later calls answer the first. `whyNot()` says why
  webhook or openid, or a part of webhook, has no module, and nothing
  where all of them have one.
- webpush, ip and url are pure TypeScript, held to their crates' answers by
  the shared vectors. They answer before the module is started and
  whether or not it is; webpush signs and seals with WebCrypto.
- In Node, 22 or later, the module is read from beside the package. In
  Cloudflare Workers the package's `workerd` entry imports it as a
  `WebAssembly.Module`, which the Worker's bundler uploads beside the
  script.
- Installed beside `@nightworksio/lunarlight-auth`, each package carries a
  module and a `webhook` of its own: what one is required of says nothing
  of the other, and a delivery `once` has seen through one is not seen by
  the other.

## A VAPID key kept as a seed

A `crypto.VapidKey` is a private scalar on P-256 with its public point
beside it, and `crypto` never works the point out. An application that
keeps one secret and derives its scalar from it, 32 bytes read big-endian,
has `signing.drawn` make the key of those bytes, as it makes one of
random ones: WebCrypto works out the point, and the key is written with
it.

```ts
const key = crypto.VapidKey.of(await signing.drawn('ec_p256', (bytes) => bytes.set(scalar)));
```

`key.applicationServerKey()` is the same text for the same scalar, in
every Worker and after every deploy, so a browser's subscription made
with it stays good. Bytes that are no scalar of the curve, zero or not
below its order, make no key: `drawn` throws a `signing.DrawError` of
`out_of_range`, and the application derives the next.

`SHA256SUMS` holds the SHA-256 of every file the package ships, as
`sha256sum -c` reads it. `bindings/wasm/web.sh` builds the package.

Each release carries it at the release's version, built from the
release's tag by `release.yml` and attested by the run that built it, as
`nightworksio-lunarlight-web-<version>.tgz`. An application installs that
tarball by its address on the release, and its lockfile keeps the
integrity:

```sh
npm install https://github.com/nightworksio/lunarlight/releases/download/v<version>/nightworksio-lunarlight-web-<version>.tgz
```

The tarball's attestation is checked against the workflow that built it,
at the release's tag:

```sh
gh attestation verify <tarball> --repo nightworksio/lunarlight \
  --signer-workflow nightworksio/lunarlight/.github/workflows/release.yml \
  --source-ref refs/tags/v<version>
```

The earlier tag `web-v0.1.0-pre.1` holds a package built outside CI,
which nothing attests: install a release's tarball instead.
