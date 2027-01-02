---
section: contribute
---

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

### A release candidate

Start the train with `version` set to a candidate, such as `0.1.0-rc.1`. It
is released as any version is, to every registry, from a commit that passed
every gate, and GitHub marks it a pre-release that is never the latest.

The next train, started with no `version`, releases what it was a candidate
of: `0.1.0`, or a later version where a breaking change has landed since. A
candidate's section in each CHANGELOG gives way to its release's. Another
candidate is `-rc.2`; the train takes no other kind of pre-release.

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
| `version` | none | the version released, in place of git-cliff's: `X.Y.Z`, or a candidate, `X.Y.Z-rc.N` |
| `push-runs` | `all` | the push runs a commit must have passed: `all`, workflow files, or `none` |
| `sweeps` | `scheduled` | the scheduled runs it must have passed: each workflow with a `schedule`, workflow files, or `none`; `file[input=0..6]` is a sweep in shards |
| `hold-label` | none | the label of an issue that holds the train: no commit leaves, and none is tagged, while one is open |
| `version-rule` | `breaking-minor` | below 1.0 a breaking change bumps the minor and anything else the patch; `semver`; or `cliff`, the project's own `[bump]` |
| `first-version` | `0.1.0` | the first release's version, and the least the train releases |
| `first-notes` | none | the one line each CHANGELOG and the notes say of the first release, in place of its commits and of whatever was tagged before it |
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
| `app-id` | none | a GitHub App whose token makes the release pull request, the tag and the release |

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

It has no `release: published` trigger beside that. A release made with a
run's own token starts no workflow, so the trigger would never fire, and one
made with the App's token does, so it would run a second time.

## What the owner sets up

- **A GitHub App** with contents and pull requests write, installed on the
  repository, whose id is passed as `app-id` and key as `app-key`. Its token
  makes the tag too, so a ruleset may let the App alone make `v*` tags. Without
  one, the setting that lets GitHub Actions create pull requests must be
  on, and the release pull request's checks start when it is closed and
  reopened.
- **A ruleset** on the default branch that requires linear history,
  signed commits and the checks a pull request must pass, with no merge
  button needed. A pull request lands by
  `.github/scripts/land.py <number>`, which pushes main to its head once
  each required check succeeded, every other passed, and the head stands
  on main. A ruleset on tags lets the App make them, or whoever tags by hand.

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
- **A guard on whatever publishes at the tag.** A workflow started at a tag
  runs the tag's own files, with the secrets of each environment it names. Keep
  each publishing secret in an environment that has a required reviewer and
  takes the tags `v*` alone, and let a ruleset restrict who makes, moves and
  deletes those tags.

  GitHub makes an environment that is not there, with no rule, for the first job
  that names it, so make each before its workflow lands. Keep the App's key out
  of reach of whoever may push a branch, as it makes the tags.

## Where Lunarlight publishes

Lunarlight's train names every registry but Maven Central, which is
[held](publishing.md#maven-central-is-held): `crates npm packagist pypi go
swift`. [Publishing](publishing.md) says what goes where, what each
environment holds, and how the first release is set up.
