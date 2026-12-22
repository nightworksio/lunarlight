# @nightworksio/lunarlight-web

What the web sends an application and what it pushes back, in one
package: webhooks verified and signed for a catalogue of vendors, Web
Push requests, IP addresses and their ranges, and URLs.

It holds the wasm module built with webhook whole and its glue, the four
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

- `webhook`, `webpush`, `ip` and `url` are the packages
  `@nightworksio/lunarlight-webhook`, `-webpush`, `-ip` and `-url`, each
  whole, under its own name. Their READMEs say what each does.
  `webhook.vendors` names the catalogue's vendors, which
  [webhook-vendors.md](https://github.com/nightworksio/lunarlight/blob/main/.docs/webhook-vendors.md)
  lists.
- `bytes`, `clock`, `crypto`, `http` and `secret` are the packages the
  values they take and give are made of: bytes, a clock, a key, a request
  with its answer, and a secret. `signing` holds `sign`, `verify`,
  `sealPush`, `publicOf` and `drawn`, from
  `@nightworksio/lunarlight-crypto-rustcrypto`: what a `webpush.Sender`
  signs and seals with where it is handed nothing else, a private key's
  public half, and a key made of bytes the caller has.
- webhook is the one of the four with an engine in the module.
  `requireModule()` starts the module that ships beside the package and
  requires it of webhook: from then on it verifies, checks an ID token and
  signs with none of its own code, for as long as it is loaded, and a call
  that finds no module in use throws a `ModuleRequired`. Later calls
  answer the first. `whyNot()` says why webhook, or a part of it, has no
  module, and nothing where all of it has one.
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
`sha256sum -c` reads it. `bindings/wasm/web.sh` builds the package, and
with `--commit <tag>` commits it, alone, as a commit of its own and tags
it `web-v<version>`.

`bindings/wasm/web-publish.sh` publishes such a tag's package, its bytes
as the tag holds them, to GitHub Packages at that exact version
(`web-publish.yml` runs it with an attestation of the tarball, from main
alone, of a tag and a commit signed by a key `.github/allowed_signers`
names).

It is installed with the scope's registry set:
`@nightworksio:registry=https://npm.pkg.github.com`, and a token that may
read the packages of nightworksio in `NODE_AUTH_TOKEN`.

The tarball's attestation is checked against the workflow that made it,
as main has it:

```sh
gh attestation verify <tarball> --repo nightworksio/lunarlight \
  --signer-workflow nightworksio/lunarlight/.github/workflows/web-publish.yml \
  --source-ref refs/heads/main
```
