# How main stays green

Work lands on `main` through a pull request whose checks passed, as the
very commits they ran on. So a push to `main` is red for one of three
reasons: the change, something a push asks that its pull request did not,
or the world. This page says how the last two are kept out of it, and
where each thing they would have found is found.

## Landing

`.github/scripts/land.py <number>` moves `main` to a pull request's head. It
refuses where a check on that head has not passed, and where `main` is not
steady: where the newest push run of any workflow is red or has not ended.
It names each. So one pull request lands at a time, on a `main` whose answer
is known.

The pull request that mends a red `main` lands with `--repairs "<what it
repairs>"`. Its own checks are held as any other's.

## What a push asks

A push that lands a commit a pull request's run passed on asks no suite
again (`landed.py`). Where the run of `main` before it failed, the suites of
the jobs that failed are asked again, over the whole workspace, and no
other. After a run that was cancelled or has not ended, everything is.

The checks that take seconds, the advisories, SonarCloud and CodeQL run on
every push. The nightly run asks everything of everything.

## Mutants

A push tests at most what 16 shards take in their time, and carries the
rest, which is red until it is proven. What a pull request's run proved of
its head comes off first, so a push that lands checked work carries none of
it: [the kit's page](ci-baseline.md#mutants) says when such a proof counts.

The TypeScript mutants carry nothing: a push tests every one of its change,
in as many shards as hold a line of it.

## Advisories

An advisory published today is no fault of the change it is read beside.
Each case is caught in one place:

| The advisory | Fails | Told by |
| --- | --- | --- |
| brought by a pull request | the pull request | its check |
| brought by a push, whoever let it land | that push and each after it, until it is gone | the `ci-red` issue |
| published against what `main` has | the nightly run | the `ci-red` issue, and the summary of each run until then |
| still open when a release is cut | the release train, which takes no commit the nightly run did not pass on | the train's log |

[The kit's page](ci-baseline.md#advisories) says how the two are told apart.

## What is found by chance

Fuzzing finds an input by chance, and a link dies on a day of its own. The
nights look for both. A pull request fuzzes what it changed for a minute a
target and asks its links, and the push that lands it does neither again.

A find of the nightly run is told by the `ci-red` issue and holds the
release train. It holds no landing, since no landing brought it.

## The network

What a job fetches is asked for again where it is not given: the tools by
`install-tool.sh`, GitHub's API by the kit's scripts and `codeql.py`,
SonarCloud by `sonar-open.sh`, and the advisories by `advisories.sh`. An
answer nobody gave still fails, as a check that read nothing has not passed.
