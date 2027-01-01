# @nightworksio/lunarlight-auth

Sign-in, whole, in one package: passkeys, short signed tokens, one-time
codes and TOTP (RFC 6238) codes of an authenticator app, sessions and the
cross-site check, the signing and checking of a request, and the check of
an ID token, each
answered by Lunarlight's wasm module built with `auth` (ADR-0015).

It holds the module and its glue, the packages of sign-in and everything
they depend on, bundled, and their declarations, so it needs no Rust, no
checkout of Lunarlight and no other package.

```ts
import { requireModule, session, token, webauthn, webhook } from '@nightworksio/lunarlight-auth';

await requireModule(); // once, before the first request is answered

const id = session.SessionId.draw();
const codes = token.Codes.of(key);
const totp = token.Totp.fromBase32(kept); // the secret an authenticator app was given
const step = await totp.check(clock, typed, lastStep); // the step it holds at, once
const party = webauthn.RelyingParty.of({ id: 'example.org', name: 'Example', origins: ['https://example.org'] });
```

- `session`, `token`, `webauthn` and `webhook` are the packages
  `@nightworksio/lunarlight-session`, `-token`, `-webauthn` and `-webhook`,
  each whole, under its own name. Their READMEs say what each does.
  `shared`, `encoding`, `clock`, `crypto` and `secret` are the packages the
  values they take are made of: random bytes, bytes written as text, a
  clock, a key and a secret.
  `signing` holds the ports `crypto`'s `sign` and `verify` take, and
  `publicOf`, from `@nightworksio/lunarlight-crypto-rustcrypto`: with them
  `crypto`'s JWS, JWT and JWK sign a JWT, such as an OpenID Connect id
  token, and publish the key it is checked with.
- `requireModule()` starts the module that ships beside the package and
  requires it of every one of them: from then on none answers with its own
  code what the module carries, for as long as it is loaded, and a call that
  finds no module in use throws a `ModuleRequired`. It rejects with one where a package refuses
  the module. Later calls answer the first.
- In Node, 22 or later, the module is read from beside the package. In
  Cloudflare Workers the package's `workerd` entry imports it as a
  `WebAssembly.Module`, which the Worker's bundler uploads beside the
  script.
- `whyNot()` says, for each package or part of one that answers with its
  own code, why it has no module, and nothing where every one has one:
  `webhook-id-token` and `webhook-sign` are the parts of `webhook`.

`SHA256SUMS` holds the SHA-256 of every file the package ships, as
`sha256sum -c` reads it. `bindings/wasm/auth.sh` builds the package.

Each release carries it at the release's version, built from the
release's tag by `release.yml` and attested by the run that built it, as
`nightworksio-lunarlight-auth-<version>.tgz`. An application installs that
tarball by its address on the release, and its lockfile keeps the
integrity:

```sh
npm install https://github.com/nightworksio/lunarlight/releases/download/v<version>/nightworksio-lunarlight-auth-<version>.tgz
```

The tarball's attestation is checked against the workflow that built it,
at the release's tag:

```sh
gh attestation verify <tarball> --repo nightworksio/lunarlight \
  --signer-workflow nightworksio/lunarlight/.github/workflows/release.yml \
  --source-ref refs/tags/v<version>
```

The earlier tags `auth-v0.1.0-pre.1` to `auth-v0.1.0-pre.4` hold packages
built outside CI, which nothing attests: install a release's tarball
instead.
