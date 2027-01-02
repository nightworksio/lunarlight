---
section: contribute
---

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

Once `main` is moved, it deletes the branch it landed, where that is a
branch of the repository and still points at the head that landed. A fork's
branch, and one pushed to since, are kept and named.

The pull request that mends a red `main` lands with `--repairs "<what it
repairs>"`. Its own checks are held as any other's.

## Preflight

A branch pushed as `preflight/<name>` runs `ci.yml`, `php.yml`, `python.yml`
and, where it changes their paths, `mutants.yml` as its pull request would,
before it is opened. Each is held against the branch's merge base with
`main`, as a pull request is against its base, and the kit's tiers take that
commit as `pull-request-base`.

A preflight run keeps going: a check of a job runs where one before it
failed (`KEEP_GOING`), so one run names every fault. A run started by hand
does the same with its `keep-going` input.

`gh workflow run ci.yml --ref <branch> -f jobs=compile` asks a branch whether
every workspace compiles, every target and feature, past each crate that does
not, and nothing else. One crate that does not compile hides what the rest
would say, so it is asked before a whole run.

It is the same workflow a pull request runs, so nothing is copied to drift
from it. `land.py` deletes a branch it lands, and a preflight branch is
deleted by hand once its pull request is opened.

## What a push asks

A push that lands a commit a pull request's run passed on asks no suite
again (`landed.py`). Where the run of `main` before it failed, the suites of
the jobs that failed are asked again, over the whole workspace, and no
other. After a run that was cancelled or has not ended, everything is.

The checks that take seconds, the advisories, SonarCloud and CodeQL run on
every push. The nightly run asks everything of everything.

`kit.yml` asks everything on every run, so the pull request's run that
passed on a commit answers for all of it, whatever `main` left red before.
The push that lands it calls nothing.

## Mutants

A push tests at most what 128 shards take in their time, and carries the
rest, which is red until it is proven. The run's summary and the `ci-red`
issue say how many are carried, and a ledger larger than one push can
prove is an error of its own. What a pull request's run proved of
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

A release waits seven days before a lockfile takes it, so a version pulled
soon after it was published is one somebody else has already run. A fix of
an advisory waits for nothing:

| Where the wait is held | How a fix passes it |
| --- | --- |
| Dependabot's `cooldown` (`.github/dependabot.yml`) | a security update is never held by one |
| `package-age.py`, on every change to a lockfile | a young version is taken where it fixes an advisory, and so is one the fix resolves to and cannot do without: no older version is within its range |
| pnpm's `minimumReleaseAge` (`pnpm-workspace.yaml`) | the fixed version is named in `minimumReleaseAgeExclude`, by its name and version, until it is seven days old |

## What is found by chance

Fuzzing finds an input by chance, and a link dies on a day of its own. The
nights look for both. A pull request fuzzes what it changed for a minute a
target and asks the links it adds, and the push that lands it does neither
again.

A dead link the nightly run finds is told by the `ci-red` issue. A crash
its fuzzing finds is an issue of its own, labelled `night-find`, with the
input and the command that runs it again (`night_finds.py`), and the night
stays green. Either holds the release train. Neither holds a landing, since
no landing brought it.

## What a scheduled run is asked instead

Each of these changes with no commit, so it fails a run that is there to
look for it. Nothing is waived: each ends a run red, and the `ci-red` issue
names it within the hour.

| What | Fails a change where | Fails for all of it | Within |
| --- | --- | --- | --- |
| a dead link (`links.sh`) | the change adds the link, or breaks one to a file | `ci`, nightly | a day |
| an advisory of an action, or a tag that moved (`kit-zizmor.sh`) | the change touches a workflow, an action or zizmor's own files | `ci`, nightly | a day |
| a nightly compiler that is broken (`nightly.sh`) | the change moves the pin: Miri runs, every fuzz target builds | none: no run takes another nightly | |
| a pinned nightly that is old (`pins.py`) | never | `pins`, weekly, from six weeks on | seven weeks |
| a CodeQL alert only `main` can raise (`codeql.py`) | never: a push names it in its summary | `codeql`, weekly | a week |
| a CodeQL alert `main` had already | a pull request's merge still has it; never a push, which names it | `codeql`, weekly | a week |
| a CodeQL alert of a query the base was not asked | it is in a file the change touches | `codeql`, weekly | a week |
| a kit that breaks with no change to it (`landed.py`) | the change touches the kit | `kit`, weekly | a week |

A push that no pull request's run answered for is held against the last
push where the same job passed. So a link, an action or an alert that such
a push brings fails it, and each push after it until it is gone.

A fix is shown before the next scheduled run by one started by hand, which
asks what the schedule does and answers for it in the `ci-red` issue.

## The network

What a job fetches is asked for again where it is not given: the tools by
`install-tool.sh`, GitHub's API by the kit's scripts and `codeql.py`,
SonarCloud by `sonar-open.sh`, and the advisories by `advisories.sh`. An
answer nobody gave still fails, as a check that read nothing has not passed.
