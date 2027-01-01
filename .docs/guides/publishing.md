# Publishing

Every release from 0.1.0 puts each package on its registry, and nothing
is published before it. `release.yml` does it, a job of its own for each
registry, in an environment of its own, for the registries the train
names: `train.yml`'s `registries`, which names every one but
[Maven Central](#maven-central-is-held).

A job's gate (`publishes.sh`) reads the version its packages say, refuses a
tag of another, and publishes nothing at 0.0. Every registry's environment
waits for the owner's approval, so a run asks for it where each job starts.
crates.io is approved once, for [all its jobs](#one-approval-for-cratesio).

[What is left to the owner](#the-owners-checklist) is at the end.

## What goes where

| Registry | What it holds | Environment | Its secrets |
|---|---|---|---|
| crates.io, `crates` | every crate but `lunarlight-arch`, `lunarlight-check` and the bindings', with the three Fastly crates under `standalone/` | `crates`, and `crates-more` for the jobs that go on | `CARGO_REGISTRY_TOKEN`, one in each, only while a crate is new |
| npm, `npm` | every package under `packages/ts`, `@nightworksio/lunarlight-<name>`, and the module, `@nightworksio/lunarlight-wasm` | `npm` | `NPM_TOKEN`, only while a package is new |
| Packagist, `packagist` | `nightworksio/lunarlight` from `nightworksio/lunarlight-php`, `nightworksio/ext-lunarlight` from `nightworksio/ext-lunarlight` | `packagist` | `PHP_LIBRARY_DEPLOY_KEY`, `PHP_EXTENSION_DEPLOY_KEY`, `EXT_LUNARLIGHT_RELEASE_TOKEN` |
| PyPI, `pypi` | `lunarlight-native` and a package per component | `pypi-<package>` | none |
| Go, `go` | `nightworksio/lunarlight-go`, tagged `v<version>` | `go` | `GO_MODULE_DEPLOY_KEY` |
| SwiftPM, `swift` | `nightworksio/lunarlight-swift`, tagged `<version>` | `swift` | `SWIFT_PACKAGE_DEPLOY_KEY` |
| Maven Central, `maven` | `io.nightworks.lunarlight` | `maven` | `MAVEN_SIGNING_KEY`, `MAVEN_SIGNING_PASSPHRASE`, `MAVEN_CENTRAL_USERNAME`, `MAVEN_CENTRAL_PASSWORD` |

Each environment takes the tag rule `v*` alone, under "Deployment branches
and tags". A secret is given to the one step that uses it.

[The settings a release rests on](#the-settings-a-release-rests-on) are asked of
GitHub every week.

To see what a release would publish, start `release.yml` by hand with no
tag. `crates-verify` lists the crates in the order they go and builds each
from its package; `npm-package`, `wasm`, `packagist-package`, `go-module`,
`swift-package` and `maven-package` pack the rest. None holds a secret.

A release candidate, `v0.1.0-rc.1`, goes to each registry as its release will.
npm gives it the dist-tag `next`, PyPI calls it `0.1.0rc1`, and the others take
the version as it is written. None offers it to who asks for no version, but
npm where a package has no other.

## In what order

1. **Everything is built first.** The job `built` needs every build and proof,
   so one that fails leaves no registry with a part of a release.
2. **What can be taken back.** npm, where a version is only staged until the
   owner approves it, Packagist, Swift and PyPI.
3. **crates.io**, once npm, Packagist and Swift took the release. A version can
   be yanked there, and its name and number are taken for good.
4. **Go and Maven Central**, which keep a version for good, once every registry
   before them took it (the job `lasting`). Neither waits for the other.

A registry the run was not asked for is passed over. Where one fails, what
comes after it waits: mend the cause and press "Re-run failed jobs", which
goes on where each stopped.

### What is there already

Every job leaves a version its registry holds, only where it is this release's:

- **npm** and **crates.io:** its digest is that of what is packed here.
- **PyPI:** `uv publish` compares the hash of each file of the same name.
- **Maven Central:** the sum beside each file is the build's.
- **Packagist, Go and Swift:** the tag holds the very files. Swift's two zips
  are on Lunarlight's release, and are never replaced, as the package names
  their checksums.
- **A release's own files:** the same bytes, or ones `release.yml` attested it
  built at that tag.

One that is not stops the run, which names it. Where no run of the release put
it there, find out who did before anything else is published.

## How each is published

- **crates.io.** `crates-verify` builds every package, with no secret and no
  OIDC token, as building runs the code of dependencies.
  `crates-publish` then uploads each crate in dependency order with
  `--no-verify` (`crates.py`), by trusted publishing, or by
  `CARGO_REGISTRY_TOKEN` where it is set.
- **The test kit.** `lunarlight-testkit` goes last of the root's crates, as it
  depends on those it tests. Each takes it by its path alone, which cargo drops
  from what it publishes.
- **The Fastly crates.** Each workspace under `standalone/` keeps a
  lockfile of its own, so its crate is packed and uploaded from inside it,
  after the crates it takes. `crates-verify` builds it against their
  packages, which crates.io does not hold yet.
- **npm.** `npm-package` builds and packs each package with pnpm, which
  writes each `workspace:` range as a version, and `wasm` the module.
  `npm-publish` stages each tarball with provenance (`npm stage publish`,
  `npm.py`), by trusted publishing, or by `NPM_TOKEN` where it is set.
- **npm's approval.** A staged version is on npm once the owner approves it on
  npmjs.com with a second factor, up to 100 at once. Neither the token nor the
  trusted publisher may do more than stage. Approve a version only where its
  integrity is the one `npm-publish` printed.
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

crates.io and npm set a trusted publisher only on what they hold, PyPI holds
three pending publishers at a time, and nothing here has run for real before. So
`0.1.0-rc.1` goes to each registry the train names first, and `0.1.0` after it.

### 0.1.0-rc.1

1. Start the train with `version` set to `0.1.0-rc.1`, and merge its pull
   request by `land.py`. Its notes say "Initial release".
2. Approve each environment as the run asks for it: `npm`, `packagist`, `swift`
   and the 20 of PyPI, then `crates`, then `go`.
3. **npm.** Approve what is staged, after comparing each integrity.
4. **PyPI.** Three pending publishers are set, for `native`, `cassette` and
   `cloudevents`. Where those jobs passed, add the next three and press "Re-run
   failed jobs": seven rounds in all, over two days where an organisation owns
   the projects, as PyPI makes ten new ones of those a day.
5. **Packagist.** Submit both repositories (below).
6. **crates.io** takes five new crates at once and one more each ten minutes
   ([rate limits](https://crates.io/docs/rate-limits)), so 181 take some 29
   hours. The run goes on by itself: `crates-publish` stops before a job's
   limit, and `crates-second` to `crates-sixth` go on, asking for nothing.
7. Once the run is green, install from each registry, and mend what is wrong in
   an `-rc.2`.

### 0.1.0

1. **On the day it is cut**, set the trusted publishers: `trust.py crates` and
   `trust.py npm` (below). npm drops one that published nothing within two
   days.
2. Delete `CARGO_REGISTRY_TOKEN` from `crates` and `crates-more`, and
   `NPM_TOKEN`, and revoke the tokens.
3. Start the train with no `version`. It releases `0.1.0`, or a later version
   where a breaking change has landed since; set `version` to say which.
4. Approve as before. crates.io takes new versions of crates it holds far
   sooner: thirty at once and one more each minute.

Where npm refuses a trusted publisher that expired, run `trust.py npm again` and
press "Re-run failed jobs". A later release that brings a new crate or package
sets its token again for that run.

### Maven Central is held

The JVM packages are not on Maven Central. Sonatype
[asks a paid plan](https://central.sonatype.org/publish/maven-central-publishing-limits/)
of a package that supports an organisation's commercial product, however little
it publishes, and settles on asking what counts as one. Until it has answered
for this project, no release names `maven`.

`maven-package` builds, tests and checks the packages every night and in every
release all the same, so what would be published is known to work.

Once the owner decides to publish there:

1. Set up [the environment](#setting-up-maven-central).
2. Add `maven` to `registries` in `.github/workflows/train.yml`, and every later
   release goes there. `test_publish.py` names each text that says it is held.
3. For a version that is out already, start `release.yml` at its tag, with `tag`
   set to it and `registries` to `maven`. Everything is built again, and no
   other registry is asked.

### Where Maven Central's limit is met

Sonatype counts an organisation's files, their size and its releases by the
calendar month, and its
[limits](https://central.sonatype.org/publish/maven-central-publishing-limits/)
are at the top tenth of publishers, seven releases among them. A first month
over one starts thirty days of grace, in which everything is taken. The Usage
Center shows where the organisation stands.

The JVM packages go in one bundle, which the Portal takes whole or not at all,
after every registry but Go's. So where it refuses one, no part of the release
is there, and the others keep theirs. `maven-publish` says so, with the Portal's
words and whether they name a limit.

To go on for Maven alone once the limit allows it, press "Re-run failed jobs".
GitHub offers that for thirty days; after them, start `release.yml` at the tag
for `maven`, [as above](#maven-central-is-held).

### One approval for crates.io

`crates-publish` runs in the environment `crates`, which waits for the owner.
The jobs that go on with it run in `crates-more`, which asks nobody. Before any
of them is given a secret, `approved.py` asks GitHub, and not the run, that:

- the run is `release.yml`'s, started at the release's tag, of its commit;
- a reviewer of `crates` approved this very run there;
- `crates-publish` ended well in this run, as it does at its deadline.

A run started by hand so waits for an approval of its own, and a failed job of
an approved one may be started again. An approval is given, not bypassed: a run
an administrator forced past the rule has none, and is refused.

**Who could misuse it.** A tag may carry a `release.yml` without that check, and
`crates-more` would give it the secret. It takes the tags `v*` alone, which the
owner and the train's App alone make. Whoever can read the App's key, a secret
of the repository, is as good as the App: anyone who may push a branch to it
could, by a workflow there. Before someone else is given write access, move the
key out of their reach or delete `crates-more`'s secret.

**What its token can do** is narrowed by crates.io: only make new crates named
`lunarlight*`, for three days. It can publish no version of a crate that is
there. Trusted publishing is not set for `crates-more`, and its jobs may ask for
no OIDC token, so once its secret is deleted they can publish nothing. A release
without new crates ends in the first job.

### Setting up crates.io

1. In `nightworksio/lunarlight`, under Settings, Environments, create two:

   | Setting | `crates` | `crates-more` |
   |---|---|---|
   | Required reviewers | the owner | none |
   | Wait timer | none | none |
   | Allow administrators to bypass | off | off |
   | Deployment branches and tags | selected: the tag rule `v*` alone | the same |
   | Secret `CARGO_REGISTRY_TOKEN` | the first token below | the second |

2. At [crates.io/settings/tokens/new](https://crates.io/settings/tokens/new)
   make two tokens for the crates `lunarlight*`, each ending in three days: one
   with the scopes `publish-new` and `publish-update`, and one with
   `publish-new` alone.
3. Each of these asks for its token:

   ```sh
   gh secret set CARGO_REGISTRY_TOKEN --env crates -R nightworksio/lunarlight
   gh secret set CARGO_REGISTRY_TOKEN --env crates-more -R nightworksio/lunarlight
   ```

4. Once the candidate is there, make a token with the scope `trusted-publishing` for
   `lunarlight*`, and from a clone at the tag run:

   ```sh
   read -rs CRATES_IO_TOKEN && export CRATES_IO_TOKEN
   python3 .github/scripts/trust.py crates
   ```

   It sets `release.yml` in the environment `crates` as each crate's
   trusted publisher, through crates.io's API.
5. Delete `CARGO_REGISTRY_TOKEN` from both environments, with
   `gh secret delete CARGO_REGISTRY_TOKEN --env <environment> -R nightworksio/lunarlight`,
   and revoke all three tokens on crates.io.

### Setting up npm

1. Create the organization `nightworksio` on npmjs.com, if it is not
   there, and the environment `npm` with the tag rule `v*`.
2. Under Access Tokens, generate a granular token for the scope
   `@nightworksio` with the permission "Read and write (stage only)", ending in
   a week. One that may publish directly is not needed, and
   [npm ends it on 2027-02-28](https://github.blog/changelog/2026-12-14-npm-ending-bypass-2fa-direct-publishing-feb-28-2027-whats-next-ga/).
3. `gh secret set NPM_TOKEN --env npm -R nightworksio/lunarlight` asks for it.
4. Approve what is staged on npmjs.com, or with `npm stage list` and
   `npm stage approve <id>`. npm holds a new package's place with a public
   version `0.0.0-stage` until then
   ([staged publishing](https://docs.npmjs.com/staged-publishing)).
5. On the day `0.1.0` is cut, with npm 11.15.0 or later and `npm login`, run
   `python3 .github/scripts/trust.py npm` from a clone. It sets `release.yml` in
   the environment `npm` as each package's trusted publisher, which may stage
   and no more; npm asks for a second factor once.
6. `gh secret delete NPM_TOKEN --env npm -R nightworksio/lunarlight`, and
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

## Packages before a release

`packages-publish.yml` puts the TypeScript packages the site's explorer takes,
and every one they depend on, on GitHub Packages as pre-releases of `main`. It
is started by hand with a version such as `0.1.0-pre.1`, which the registry
takes once.

With `publish` off it says what would go, with no secret. With it on, it
attests each tarball, waits for the approval of the environment `publish`, and
publishes them under `next` (`pre_release.py`). An application reads them with
`@nightworksio:registry=https://npm.pkg.github.com` in its `.npmrc`.

Set up the environment `publish` for the branch `main` alone, with the owner as
its reviewer, and give it a token that may write packages:
`gh secret set PACKAGES_PUBLISH_TOKEN --env publish -R nightworksio/lunarlight`.

## The settings a release rests on

`release.yml` runs from the tag it releases, so its jobs run that tag's own
scripts with the registries' secrets. What keeps those secrets is who may make
such a tag and who approves the environment, which are settings and no file.

`settings.py` asks GitHub for each, every week in `pins.yml`, and the run is red
while one is missing:

| Setting | What it is |
|---|---|
| Each environment a workflow names | is there: GitHub makes a missing one, with no rule, for the first job that asks for it |
| Its required reviewers | the owner; none for `crates-more`, [whose jobs ask another way](#one-approval-for-cratesio) |
| Its deployment branches and tags | the tag rule `v*` alone; the branch `main` alone for `publish` |
| Administrators may bypass | off for `crates` and `crates-more` |
| A ruleset on the tags `v*`, `check-v*`, `auth-v*` and `web-v*` | restricts who makes, moves and deletes them |
| The rules of `main` | signed commits, no deletion and no force push |

GitHub tells only an administrator the rest, so look at it by hand before a
release: who may bypass each ruleset (the owner, and the train's App for `v*`),
and that no environment or repository holds a secret nothing uses.

An approval holds off whoever is not its reviewer. With one person who both
starts a release and approves it, it is a second look and no second person.

## The owner's checklist

Set already: a ruleset lets the owner and the train's App alone make `v*` tags,
and every registry's environment that is there waits for the owner's approval.
`crates-more` is the one that does not.

Before `0.1.0-rc.1`:

- [ ] The train's App, with contents and pull requests write, its id in the
      variable `TRAIN_APP_ID` and its key in the secret `TRAIN_APP_KEY`. Without
      it the ruleset refuses the tag.
- [ ] Each environment of [the table](#what-goes-where), with the tag rule `v*`
      and the owner as its reviewer, one of PyPI's for each package of its
      matrix.
- [ ] A ruleset on the tags `check-v*`, which `check-release.yml` releases from.
- [ ] `python3 .github/scripts/settings.py`, run from a clone with
      `GITHUB_REPOSITORY=nightworksio/lunarlight`, names nothing.
- [ ] crates.io: `crates-more` [as set out](#setting-up-cratesio), and a token in
      each environment, made the day the train leaves: both for `lunarlight*`
      and three days, and `crates-more`'s with `publish-new` alone.
- [ ] npm: the organization `nightworksio`, and `NPM_TOKEN`, which may only
      stage.
- [ ] Packagist and PIE: both repositories, both deploy keys and
      `EXT_LUNARLIGHT_RELEASE_TOKEN`.
- [ ] PyPI: the first three pending publishers.
- [ ] Go and Swift: a repository and a deploy key each.
- [ ] `release.yml` started by hand with no tag, green: every build, and no
      registry.
- [ ] `fuzz-hour.yml` started by hand, green: an hour for each target.

For `0.1.0-rc.1`:

- [ ] The train, with `version` set to `0.1.0-rc.1`.
- [ ] The approval of each environment, once for `crates`.
- [ ] npm's staged versions compared and approved.
- [ ] PyPI's other seventeen pending publishers, three at a time.
- [ ] Packagist's two submissions.
- [ ] An install from each registry.

For `0.1.0`:

- [ ] `trust.py crates` and `trust.py npm`, on the day itself.
- [ ] The tokens deleted from `crates`, `crates-more` and `npm`, and revoked.
- [ ] The train, with no `version`, and the same approvals.
- [ ] npm's staged versions compared and approved within two days of
      `trust.py npm`.

For Maven Central, which holds up nothing else:

- [ ] A mail to `central-support@sonatype.com` that asks whether the packages
      count as commercial under its publishing rules.
- [ ] The answer, and the owner's decision on it.
- [ ] Then the steps of [Maven Central is held](#maven-central-is-held).
