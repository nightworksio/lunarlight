# ADR-0014: The release train is a workflow of the kit, configured by its inputs

**Status:** Accepted
**Date:** 2026-12-18

## Context

Lunarlight releases every crate and package at one version during 0.x
(SPEC 1.5). A release is cut at a commit that passed the push runs and the
nightly sweeps, from a pull request that shows the version and each
component's CHANGELOG. `release.yml` builds, attests and attaches what a
release holds once the release exists.

A project that builds on the kit needs the same steps, with its own
answers: another cadence, another version rule, other runs that gate it,
registries of its own. The gate is already the kit's reusable workflows
(SPEC 4), each configured by its inputs, so the train is one more.

Two limits of GitHub shape it. A tag pushed, a release published or a pull
request opened with a run's own `GITHUB_TOKEN` starts no other workflow;
only `workflow_dispatch` and `repository_dispatch` are exempt. And a
reusable workflow's jobs may not ask for more permissions than the job
that calls it grants, whichever of them runs.

## Decision

1. **The train is `.github/workflows/kit-train.yml`, a reusable
   workflow.** A project calls it from a workflow of its own, pinned by
   commit as it calls the tiers, and finds the kit's scripts the same way:
   the `kit` job reads where the run called it. Its logic is
   `.github/scripts/kit-train.py`, and git-cliff is pinned in
   `.github/tools.json`. Lunarlight calls it from `train.yml`.

2. **It has four jobs, one for each thing it may do.**
   - `fill`, with `contents: read` and `actions: write`, starts each
     sweep, or share of one, that the head of the default branch lacks.
     It runs no code of the project's.
   - `plan`, with `contents: read` and `actions: read`, picks the commit,
     works out the version and writes the CHANGELOGs and the versions in a
     checkout. It runs the project's own commands, so it holds no write
     token. With `dry-run` it ends here and says what it would propose.
   - `propose`, with `contents: write` and `pull-requests: write`, makes the
     release commit on the release branch and opens or updates the release
     pull request. It runs no code of the project's.
   - `tag`, with `contents: write`, `actions: write` and
     `pull-requests: read`, runs when the release pull request is
     merged. It tags the merged commit, publishes the GitHub release and
     starts the release workflow.

   Which job runs is told by the event: a merged pull request from the
   release branch tags, and any other event fills and plans.

3. **Every answer of the owner is a default, and each is an input.**

   | Input | Default | What it is |
   |---|---|---|
   | the caller's `on:` | `workflow_dispatch` | when a train leaves; a `schedule` works as well |
   | `push-runs` | `all` | the push runs a commit must have passed: `all` that ran for it, a list of workflow files, or `none` |
   | `sweeps` | `scheduled` | the scheduled runs it must have passed: each workflow that has a `schedule`, a list, or `none`; `file[input=0..6]` is a sweep in shards |
   | `fill` | `true` | whether the sweeps the head of the default branch lacks are started on it |
   | `hold-label` | none | the label of an issue that holds the train while one is open |
   | `version-rule` | `breaking-minor` | during 0.x a breaking change bumps the minor and anything else the patch; `semver`; or `cliff`, the project's own `[bump]` |
   | `first-version` | `0.1.0` | the first release's version, and the least one after tags made by hand |
   | `first-notes` | none | the one line said of the first release, in place of the history before it |
   | `tag-prefix` | `v` | a tag is `<prefix>X.Y.Z` |
   | `changelogs` | `.` | each directory, by glob, that a CHANGELOG is written for; `!` leaves one out |
   | `cliff-config` | the project's `cliff.toml`, else the kit's | the git-cliff configuration |
   | `set-version` | none | the project's commands that write `VERSION` into its manifests |
   | `branch` | `release` | the release pull request's branch |
   | `merge` | `fast-forward` | how the release pull request lands: main pushed to its head, or `rebase`, `squash` or `merge` |
   | `tag` | `true` | whether CI tags the merged commit; `false` leaves it to a person |
   | `github-release` | `true` | whether the tag is published as a GitHub release |
   | `release-workflow` | `release.yml` | the workflow started for the tag, or none |
   | `registries` | none | handed to the release workflow: where it publishes |
   | `credentials` | `oidc` | handed to the release workflow: how it proves itself to a registry |
   | `app-id`, `app-key` | none | a GitHub App the release pull request, the tag and the release are made by |

   A run started by hand may name its `sha` and its `version`, and ask
   for a `dry-run`.

4. **A commit is green when the API says so.** The push runs of a commit
   are the workflow runs of event `push` whose head is the commit, read
   from `actions/runs?head_sha=`. With `all`, every one of them, the
   newest of each workflow, ended `success` or `skipped`, and at least one
   ran. A sweep is green for a commit when its newest run on the default
   branch, on a schedule or started by hand, whose head is that commit
   ended `success`. A run still going is not green. A sweep started by
   hand must sweep as its scheduled run does, as ci, whole and fuzz do.

   A sweep too big for one night runs in shards, a share each night, and
   is named `whole.yml[day=0..6]`: the input that picks a share, and its
   values. It is green for a commit when, for every value, the newest run
   on the default branch, scheduled or started by hand, whose head is that
   commit and whose run-name says `day <value>`, ended `success`.

5. **The head gathers its gates without a person.** A night sweeps
   the head it finds, a share of a sharded sweep each night, so a commit
   would rarely hold every gate. With `fill`, the train starts by
   dispatch each sweep, or share, that the head of the default branch
   lacks, once the head passed its push runs. A dispatched run runs on
   the branch's head, so the head is the commit it fills.

   A part that ran and failed is red, and is not started again; one that
   was cancelled is. A sharded sweep lets its shares run at once, as a
   share left waiting in one concurrency group is cancelled by the next.

   Fill runs when someone starts a train, a dry run's too, and never on a
   schedule of Lunarlight's, as the owner chose on 2026-12-19; a caller
   may give the train a schedule of its own. `plan` runs after `fill`. A
   dry run that finds no green commit while sweeps run on the head ends
   well, saying what it started and how many runs it waits for on which
   commit. Any other run that finds none fails.

6. **The commit is the newest green one.** Without a `sha`, the train
   walks the default branch's first parents from its head, the newest 100,
   and takes the first that is green in every gate. A commit is only ever
   one a push or a night ran on as it was; nothing is inferred from a
   commit before or after it. Where none is green, the train says which
   gate each candidate failed, and proposes nothing.

7. **git-cliff works out the version, and writes each CHANGELOG.** The
   last release is the newest tag `^<prefix>X.Y.Z$` reachable from the
   commit, so another tag, as `check-v` is, is never read as one. The
   version is git-cliff's `--bumped-version` over the commits since it,
   with the rule set through git-cliff's own `[bump]` keys. Where no
   commit git-cliff keeps has landed since, there is nothing to release.
   The version is one for the whole repository. git-cliff walks the
   history once into its `--context`, and each CHANGELOG is written whole
   from it by `--from-context`, with only the commits that touched its
   directory.

   A release candidate, `X.Y.Z-rc.N`, is released only where `version` asks
   for it, as a GitHub pre-release. It is no release git-cliff bumps from: the
   train after it releases what it was a candidate of, and the CHANGELOG
   lists every change since the release before both.

8. **The release pull request is one commit on the gated commit.** The
   train points the branch at the gated commit and adds the release
   commit, `chore(release): <tag>`, through the GraphQL
   `createCommitOnBranch`, which GitHub signs. Its body names the gated
   commit in a `Train-Gated:` trailer, each path it changes in a
   `Train-Writes:` one, and is signed off by the bot. The pull request
   shows the version, the gated commit and the release notes. To change
   the version, the train is started again with `version`, which rewrites
   the branch and the pull request.

9. **A pull request lands by fast-forward, and that makes CI tag it.**
   GitHub's rebase-merge writes every commit anew and drops its
   signature, which a ruleset that requires signed commits refuses. So a
   pull request's branch is rebased onto main and signed again by its
   owner, and once the checks on its head pass, main is pushed to that
   very head (`.github/scripts/land.py`); GitHub then marks it merged.
   The release commit, signed by GitHub as it was made, lands unchanged.

   The `tag` job checks what landed before it writes anything: the pull
   request holds the one release commit, its parent is the gated commit,
   and it landed as `merge` expects. Anything else, such as a main that
   moved under it, is refused, and the train is started again.

   Its subject, trailers and author prove nothing alone: anyone who may
   push the release branch can write them, and a verified signature
   vouches for the committer alone. So the release commit must be
   committed and signed by GitHub, as `createCommitOnBranch` commits, and
   authored by the train's bot, the App's or `github-actions[bot]`. The
   release branch is pushed to by the App alone, which a ruleset holds.

   The commit names each path it changes in a `Train-Writes:` trailer,
   from the plan. GitHub's compare of it against the gated commit must
   change those paths alone, and none under `.github/`, which `collect`
   refuses to write too. The gated commit is held to every gate again,
   through the API, with the gate `plan` used.

   A fast-forward lands the release commit itself. Each other merge lands
   a commit with the release commit's tree: one parent for `rebase` and
   `squash`, with the release commit's message for `rebase`, and two for
   `merge`.

10. **The release workflow is started by dispatch.** The tag and the
   release are made with the run's `GITHUB_TOKEN`, so no `release`
   event follows them. The `tag` job dispatches `release-workflow` at the
   tag with the inputs `tag`, `registries` and `credentials`, which a
   dispatch by that token may do. The release workflow runs as a workflow
   of its own, so a registry's trusted publisher sees its own file, as
   OIDC asks. A project that publishes its releases by hand sets `tag` to
   `false`; its release workflow then runs on `release: published`.

11. **Least privilege, and one token that can open a pull request.**
    Each job asks only for what it uses, and the caller grants the union.
    A pull request opened with `GITHUB_TOKEN` starts none of its checks,
    so a ruleset that requires them would never let it merge. Given a
    GitHub App's `app-id` and `app-key`, `propose` makes the branch, the
    commit and the pull request with the App's token, and the checks run.
    Without one, the run's own token opens it, which the repository's
    setting that lets GitHub Actions create pull requests must allow, and
    the pull request says that its checks start when a maintainer closes
    and reopens it.

## Out of scope

- Publishing to a registry. The release workflow publishes; the train hands
  it `registries` and `credentials`, and each of its publishing jobs runs
  only for a registry `registries` names. So one that is held is left out of
  Lunarlight's train by one word of `train.yml`.
- PyPI takes a release by trusted publishing (OIDC). Go and SwiftPM have no
  registry: each reads a package from the repository that holds it. So the
  release pushes each to a repository of its own, with a deploy key of that
  repository alone. Maven Central takes a token of its Portal's and files
  signed with OpenPGP, and has no trusted publishing.
- Such a key or token is a secret of its registry's environment, which only a
  release's tag may use, and reaches the one step that uses it. The jobs that
  build, and every run of a pull request, have none.
- A version per package. The train is lockstep; a project that versions
  each package apart needs another train.
- Signed tags. A tag made through the API is lightweight; the release
  commit under it is signed by GitHub.
- A release held back for approval after the merge. The merge is the
  approval.
- Changing the repository's settings or rulesets. They are the owner's.

## Alternatives considered

- **Create the release and let `release: published` start the release
  workflow.** With `GITHUB_TOKEN` no workflow starts. A long-lived token
  that could start it is what the owner's credentials rule rules out.
- **Call the release workflow with `workflow_call` from the train.** A
  called workflow takes the caller's identity, so a registry's trusted
  publisher would have to name the train, and the release workflow could
  not run on its own for a release made by hand.
- **A version file the owner edits in the pull request.** Every manifest,
  lockfile and CHANGELOG would have to follow by hand, and the checks would
  run on an edit no tool made.
- **One job with every permission.** The project's own commands would
  run with a token that can push.
- **release-please or semantic-release.** Each owns the version and the
  CHANGELOG in its own format, versions per package, and does not read
  the nightly sweeps.
