# Publishing

Every release from 0.1.0 puts each package on its registry, and nothing
is published before it. `release.yml` does it, a job of its own for each
registry, in an environment of its own, for the registries the train
names (`train.yml`'s `registries`, which names every one).

A job's gate (`publishes.sh`) reads the version its packages say, refuses a
tag of another, and publishes nothing at 0.0. Every job leaves what its
registry holds already, so "Re-run failed jobs" goes on where one stopped.

## What goes where

| Registry | What it holds | Environment | Its secrets |
|---|---|---|---|
| crates.io, `crates` | every crate but `lunarlight-arch`, `lunarlight-check`, `lunarlight-testkit` and the bindings', with the three Fastly crates under `standalone/` | `crates` | `CARGO_REGISTRY_TOKEN`, only while a crate is new |
| npm, `npm` | every package under `packages/ts`, `@nightworksio/lunarlight-<name>` | `npm` | `NPM_TOKEN`, only while a package is new |
| Packagist, `packagist` | `nightworksio/lunarlight` from `nightworksio/lunarlight-php`, `nightworksio/ext-lunarlight` from `nightworksio/ext-lunarlight` | `packagist` | `PHP_LIBRARY_DEPLOY_KEY`, `PHP_EXTENSION_DEPLOY_KEY`, `EXT_LUNARLIGHT_RELEASE_TOKEN` |
| PyPI, `pypi` | `lunarlight-native` and a package per component | `pypi-<package>` | none |
| Go, `go` | `nightworksio/lunarlight-go`, tagged `v<version>` | `go` | `GO_MODULE_DEPLOY_KEY` |
| SwiftPM, `swift` | `nightworksio/lunarlight-swift`, tagged `<version>` | `swift` | `SWIFT_PACKAGE_DEPLOY_KEY` |
| Maven Central, `maven` | `io.nightworks.lunarlight` | `maven` | `MAVEN_SIGNING_KEY`, `MAVEN_SIGNING_PASSPHRASE`, `MAVEN_CENTRAL_USERNAME`, `MAVEN_CENTRAL_PASSWORD` |

Each environment takes the tag rule `v*` alone, under "Deployment branches
and tags". A secret is given to the one step that uses it.

To see what a release would publish, start `release.yml` by hand with no
tag. `crates-verify` lists the crates in the order they go and builds each
from its package; `npm-package`, `packagist-package`, `go-module`,
`swift-package` and `maven-package` pack the rest. None holds a secret.

## How each is published

- **crates.io.** `crates-verify` builds every package, with no secret and no
  OIDC token, as building runs the code of dependencies.
  `crates-publish` then uploads each crate in dependency order with
  `--no-verify` (`crates.py`), by trusted publishing, or by
  `CARGO_REGISTRY_TOKEN` where it is set.
- **The Fastly crates.** Each workspace under `standalone/` keeps a
  lockfile of its own, so its crate is packed and uploaded from inside it,
  after the crates it takes. `crates-verify` builds it against their
  packages, which crates.io does not hold yet.
- **npm.** `npm-package` builds and packs each package with pnpm, which
  writes each `workspace:` range as a version. `npm-publish` publishes
  each tarball with provenance (`npm.py`), by trusted publishing, or by
  `NPM_TOKEN` where it is set.
- **Packagist and PIE.** Packagist reads a `composer.json` at a
  repository's root, so each PHP package has a repository of its own,
  written as one commit and its tag (`packagist.sh`, `mirror.sh`). PIE
  downloads the extension's archives from that tag's release of
  `nightworksio/ext-lunarlight`. `pie.sh` makes the release from this
  run's archives, each held to its attestation.
- **PyPI.** Each distribution is a job of its own, in `pypi-<package>`,
  by trusted publishing (`uv publish`).
- **Go, SwiftPM and Maven Central.** As below.

## The first release

crates.io and npm set a trusted publisher only on what they hold, and PyPI
holds three pending publishers at a time. So 0.1.0 is published in rounds.

1. **crates.io.** Set `CARGO_REGISTRY_TOKEN` (below). crates.io creates five
   new crates at once and one more each ten minutes
   ([rate limits](https://crates.io/docs/rate-limits)), so some 160 crates
   take about a day. `crates-publish` waits as long as crates.io asks and
   stops before its limit: run the failed job again until it passes. Or
   ask `help@crates.io` to raise the limit before the release.
2. **npm.** Set `NPM_TOKEN` (below). Every package is published by it.
3. **PyPI.** Three pending publishers are set, for `native`, `cassette`
   and `cloudevents`. Add the next three, run the failed `pypi` jobs
   again, and so on.
4. **Packagist.** Once `packagist-publish` passed, submit both
   repositories (below).
5. **Then trusted publishing.** Run `trust.py` for crates.io and npm, as
   below, delete both secrets and revoke both tokens. A later release that
   brings a new crate or package sets its token again for that run.

### Setting up crates.io

1. In `nightworksio/lunarlight`, under Settings, Environments, create
   `crates` with the tag rule `v*`.
2. At [crates.io/settings/tokens/new](https://crates.io/settings/tokens/new)
   make a token with the scopes `publish-new` and `publish-update`, for the
   crates `lunarlight*`, ending in a week.
3. `gh secret set CARGO_REGISTRY_TOKEN --env crates -R nightworksio/lunarlight`
   asks for it.
4. After the release, make a token with the scope `trusted-publishing` for
   `lunarlight*`, and from a clone at the tag run:

   ```sh
   read -rs CRATES_IO_TOKEN && export CRATES_IO_TOKEN
   python3 .github/scripts/trust.py crates
   ```

   It sets `release.yml` in the environment `crates` as each crate's
   trusted publisher, through crates.io's API.
5. `gh secret delete CARGO_REGISTRY_TOKEN --env crates -R nightworksio/lunarlight`,
   and revoke both tokens on crates.io.

### Setting up npm

1. Create the organization `nightworksio` on npmjs.com, if it is not
   there, and the environment `npm` with the tag rule `v*`.
2. Under Access Tokens, generate a granular token with read and write on
   the scope `@nightworksio`, which may bypass two-factor
   authentication, ending in a week.
3. `gh secret set NPM_TOKEN --env npm -R nightworksio/lunarlight` asks for it.
4. After the release, with npm 11.15.0 or later and `npm login`, run
   `python3 .github/scripts/trust.py npm` from a clone. It runs
   `npm trust github <package> --repo nightworksio/lunarlight --file
   release.yml --env npm --allow-publish` for each package; npm asks for
   a second factor once.
5. `gh secret delete NPM_TOKEN --env npm -R nightworksio/lunarlight`, and
   delete the token on npmjs.com.

### Setting up Packagist and PIE

1. Create the public repositories `nightworksio/lunarlight-php` and
   `nightworksio/ext-lunarlight`, with nothing in them.
2. For each, make a key, as for Swift below, and add it as a deploy key
   with write access:
   `ssh-keygen -t ed25519 -N '' -C lunarlight-php -f php-key` and
   `ssh-keygen -t ed25519 -N '' -C ext-lunarlight -f ext-key`.
3. Create the environment `packagist` with the tag rule `v*`, and give it
   both keys:

   ```sh
   gh secret set PHP_LIBRARY_DEPLOY_KEY --env packagist -R nightworksio/lunarlight < php-key
   gh secret set PHP_EXTENSION_DEPLOY_KEY --env packagist -R nightworksio/lunarlight < ext-key
   ```

4. A deploy key makes no release, so make a fine-grained token at
   [github.com/settings/personal-access-tokens/new](https://github.com/settings/personal-access-tokens/new),
   owned by `nightworksio`, for `nightworksio/ext-lunarlight` alone, with
   Contents read and write. Then
   `gh secret set EXT_LUNARLIGHT_RELEASE_TOKEN --env packagist -R nightworksio/lunarlight`.
   Note when it ends.
5. Delete the key files.
6. After the first `packagist-publish`, submit
   `https://github.com/nightworksio/lunarlight-php` and
   `https://github.com/nightworksio/ext-lunarlight` at
   [packagist.org/packages/submit](https://packagist.org/packages/submit).
   With the Packagist account joined to GitHub, Packagist hears of each
   tag after that.

### Setting up PyPI

PyPI takes a pending publisher at
[pypi.org/manage/account/publishing](https://pypi.org/manage/account/publishing/),
three at a time. For each package of `pypi`'s matrix, `<package>`:

| Field | Value |
|---|---|
| PyPI project name | `lunarlight-<package>` |
| Owner | `nightworksio` |
| Repository name | `lunarlight` |
| Workflow name | `release.yml` |
| Environment name | `pypi-<package>` |

A pending publisher becomes the project's publisher once the project is
uploaded, which frees its place for the next.

### Setting up Go

As for Swift below, with the repository `nightworksio/lunarlight-go`, the
environment `go` and the secret `GO_MODULE_DEPLOY_KEY`.

### Setting up Swift

1. Create the public repository `nightworksio/lunarlight-swift`, with
   nothing in it: no README, no licence.
2. Make a key for it: `ssh-keygen -t ed25519 -N '' -C lunarlight-swift -f swift-key`.
3. In that repository, under Settings, Deploy keys, add `swift-key.pub` and
   tick "Allow write access".
4. In `nightworksio/lunarlight`, under Settings, Environments, create `swift`.
   Under "Deployment branches and tags" choose "Selected branches and tags"
   and add the tag rule `v*`.
5. Give it the key:
   `gh secret set SWIFT_PACKAGE_DEPLOY_KEY --env swift -R nightworksio/lunarlight < swift-key`.
6. Delete `swift-key` and `swift-key.pub`.

A deploy key pushes and attaches nothing, so the engine's two zips are
attached to Lunarlight's own release, and the package names them there.

### Setting up Maven Central

1. Sign in at [central.sonatype.com](https://central.sonatype.com), and under
   "View Namespaces" add `io.nightworks`. Copy its verification key.
2. Add a DNS `TXT` record on `nightworks.io` itself, on no name under it, whose
   value is that key. Wait until `dig +short TXT nightworks.io` shows it.
3. Only then press "Verify Namespace". An earlier try is remembered as a
   failure for as long as the DNS keeps it. Every group under `io.nightworks`
   is then yours.
4. Make a signing key with a passphrase:
   `gpg --quick-generate-key '<name> <address>' rsa4096 sign 2y`. Its name and
   address are public.
5. Publish it: `gpg --keyserver keyserver.ubuntu.com --send-keys <fingerprint>`.
6. At [central.sonatype.com/usertoken](https://central.sonatype.com/usertoken)
   generate a token. Its username and password are shown once.
7. Create the environment `maven` in `nightworksio/lunarlight`, with the tag
   rule `v*`, as for Swift.
8. Give it its four secrets. Each command but the first asks for the value:

   ```sh
   gpg --armor --export-secret-keys <fingerprint> | gh secret set MAVEN_SIGNING_KEY --env maven -R nightworksio/lunarlight
   gh secret set MAVEN_SIGNING_PASSPHRASE --env maven -R nightworksio/lunarlight
   gh secret set MAVEN_CENTRAL_USERNAME --env maven -R nightworksio/lunarlight
   gh secret set MAVEN_CENTRAL_PASSWORD --env maven -R nightworksio/lunarlight
   ```

9. Keep the signing key and its revocation certificate somewhere safe, and
   note when the key and the token end. A key is extended with
   `gpg --quick-set-expire`, and sent and set again.

A version on Maven Central is never replaced or taken back.
