# The release train

The release train releases a whole repository at one version, from the
newest commit that passed its push runs and its nightly sweeps. It is
`.github/workflows/kit-train.yml`, a reusable workflow of the kit, and
[ADR-0014](../adr/0014-the-release-train-is-a-kit-workflow.md) says why it
is shaped as it is.

Lunarlight calls it from `.github/workflows/train.yml`. `kit.yml` holds it
to the Rust project in `examples/ci`, in a dry run over four histories.

## How a train runs

1. **Each sweep the head lacks** is started on the head of the default
   branch, once the head passed its push runs, so it gathers every gate.
2. **Started by hand**, it walks the default branch from its head and takes
   the newest commit that passed every gate.
3. **git-cliff** works out the version from the conventional commits since
   the last tag, and writes each CHANGELOG from the commits that touched
   its directory.
4. **The project's `set-version` commands** write the version into its
   manifests and lockfiles.
5. **The release pull request** holds one commit on the gated commit, with
   the version, the gated commit and the release notes in its body.
6. **Landing it** by fast-forward, main pushed to its head once its checks
   pass, tags that commit, publishes the GitHub release with the notes,
   and starts the release workflow for the tag.

To release another version than git-cliff's, start the train again with
`version`; it rewrites the branch and the pull request. The notes in the
pull request's body may be edited before merging, and the release takes
them as they are.

## Calling it

Pin the kit by a commit of Lunarlight, as for the tiers, and grant the
permissions its five jobs, `kit`, `fill`, `plan`, `propose` and `tag`, ask
for between them:

```yaml
name: train

on:
  workflow_dispatch:
  pull_request:
    types: [closed]
    branches: [main]

jobs:
  train:
    if: github.event_name != 'pull_request' || github.event.pull_request.head.ref == 'release'
    permissions:
      contents: write
      pull-requests: write
      actions: write
      issues: read
    uses: nightworksio/lunarlight/.github/workflows/kit-train.yml@<commit>
    with:
      set-version: ./scripts/set-version "$VERSION"
```

The `pull_request` trigger is what tags a merged release pull request; the
`if` keeps every other closed pull request from starting a run.

A `schedule` beside `workflow_dispatch` makes the train leave, or with
`dry-run` fill the head, on a cadence; Lunarlight's has none, and fills
only when someone starts it.

A dry run that finds no green commit while sweeps run on the head ends
well and says what it waits for, as `filled: …; waiting for N runs on
<sha>`. Any other run that finds none fails.

Only `plan` runs the project's commands, and its token only reads.
`fill` starts workflows, `propose` writes the branch and the pull request,
and `tag` the tag, the release and the dispatch; none of them runs code of
the project's.

## Inputs

| Input | Default | What it is |
|---|---|---|
| `working-directory` | `.` | the project's directory, where its commands run |
| `before` | none | commands run before the train reads the history |
| `setup` | none | what `plan` sets up, of `php`, `composer`, `node` and `node-modules` |
| `tools` | none | tools `plan` installs beside git-cliff, of those `.github/tools.json` pins |
| `dry-run` | `false` | plan alone, say what would be proposed, write nothing |
| `fill` | `true` | start each sweep, or share of one, the head of the default branch lacks, a dry run's too |
| `sha` | none | the commit to leave from; it must pass every gate |
| `version` | none | the version released, in place of git-cliff's |
| `push-runs` | `all` | the push runs a commit must have passed: `all`, workflow files, or `none` |
| `sweeps` | `scheduled` | the scheduled runs it must have passed: each workflow with a `schedule`, workflow files, or `none`; `file[input=0..6]` is a sweep in shards |
| `hold-label` | none | the label of an issue that holds the train: no commit leaves, and none is tagged, while one is open |
| `version-rule` | `breaking-minor` | below 1.0 a breaking change bumps the minor and anything else the patch; `semver`; or `cliff`, the project's own `[bump]` |
| `first-version` | `0.1.0` | the first release's version, and the least the train releases |
| `tag-prefix` | `v` | what a tag starts with before `X.Y.Z` |
| `changelogs` | `.` | the directories a `CHANGELOG.md` is written in, by glob; `!` leaves one out |
| `cliff-config` | none | the git-cliff configuration; by default the project's `cliff.toml`, or the kit's |
| `set-version` | none | commands that write `VERSION` into the manifests and lockfiles |
| `branch` | `release` | the release pull request's branch |
| `merge` | `fast-forward` | how the release pull request lands: `fast-forward` (main pushed to its head), `rebase`, `squash` or `merge` |
| `tag` | `true` | whether CI tags the merged commit; `false` leaves it to a person |
| `github-release` | `true` | whether the tag is published as a GitHub release |
| `release-workflow` | `release.yml` | the workflow started for the tag, or none |
| `registries` | none | handed to the release workflow: where it publishes |
| `credentials` | `oidc` | handed to the release workflow: how it proves itself |
| `app-id` | none | a GitHub App whose token makes the release pull request |

The secret `app-key` is that App's private key.

## When a commit is green

A commit passed its push runs when every workflow a push ran for it
ended `success` or `skipped`, the newest run of each, and at least one
ran. It passed a sweep when the newest run of that workflow on the
default branch, on a schedule or started by hand, for that very commit,
ended `success`. A sweep started by hand must sweep as its night does.

A sweep that runs a share each night, as `whole.yml[day=0..6]`, passed
when every share's newest run on that commit, scheduled or started by
hand, ended `success`. A run says its share in its `run-name`, as
`whole, day 3`. `fill` starts the shares a night missed, so the sweep
lets shares of different values run at once: in one concurrency group, a
share left waiting is cancelled by the next.

A run still going is not green. Where no commit of the newest 100 is
green, the train says which gate each failed and proposes nothing.

## The release workflow

The `tag` job starts `release-workflow` by dispatch at the tag, with the
inputs `tag`, `registries` and `credentials`, so the workflow declares
them under `workflow_dispatch`. It runs as a workflow of its own, which a
registry's trusted publisher names.

A tag and a release made with a run's own token start no workflow, so a
`release: published` trigger alone would never run.

## What the owner sets up

- **A GitHub App** with contents and pull requests write, installed on the
  repository, whose id is passed as `app-id` and key as `app-key`. Without
  one, the setting that lets GitHub Actions create pull requests must be
  on, and the release pull request's checks start when it is closed and
  reopened.
- **A ruleset** on the default branch that requires linear history,
  signed commits and the checks a pull request must pass, with no merge
  button needed. A pull request lands by
  `.github/scripts/land.py <number>`, which pushes main to its head once
  each required check succeeded, every other passed, and the head stands
  on main. The ruleset lets the `tag` job make tags.

  It lands nothing on a `main` that is not steady: where the newest push
  run of any workflow is red or has not ended, it names each and stops, so
  one pull request lands at a time. The one that mends `main` lands with
  `--repairs "<what it repairs>"`, held to its own checks as any other.

  A cancelled run is set aside where a run of the same check, by the same
  app and on the same commit, started later, as GitHub cancels a run when
  a newer one starts. A check whose only run was cancelled is named, to be
  run again. A run that failed holds the head back whatever ran after it.
- **A ruleset on the release branch** that lets the App alone push to it,
  or `github-actions[bot]` where there is no App. The `tag` job takes a
  release commit only from that bot, signed as GitHub signs the train's.

## Where Lunarlight publishes

Lunarlight's train names `swift` and `maven` as its registries, and
`release.yml` has a job for `pypi` and for `go` too. Nothing is published
before 0.1.0, whatever is named.

| Registry | Written to | Environment | Its secrets |
|---|---|---|---|
| PyPI, `pypi` | its packages, by trusted publishing | `pypi` | none |
| Go, `go` | `nightworksio/lunarlight-go`, tagged `v<version>` | `go` | `GO_MODULE_DEPLOY_KEY` |
| SwiftPM, `swift` | `nightworksio/lunarlight-swift`, tagged `<version>` | `swift` | `SWIFT_PACKAGE_DEPLOY_KEY` |
| Maven Central, `maven` | `io.nightworks.lunarlight` | `maven` | `MAVEN_SIGNING_KEY`, `MAVEN_SIGNING_PASSPHRASE`, `MAVEN_CENTRAL_USERNAME`, `MAVEN_CENTRAL_PASSWORD` |

A registry that is named before its environment holds its secrets fails its
own job and no other. Once they are there, "Re-run failed jobs" publishes
that release: each job leaves what is published already as it is.

To see what a release would publish, start `release.yml` by hand with no
tag. Its jobs `go-module`, `swift-package` and `maven-package` list every
file, and hold no secret.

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
