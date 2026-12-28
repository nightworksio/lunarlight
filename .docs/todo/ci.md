# Lunarlight — TODO, Q14: main stays green (agent: `lunarlight-architect`)

Part of [TODO.md](../../TODO.md), and the rest of Q14 in
[quality.md](quality.md). [How main stays green](../guides/main-stays-green.md)
says what holds.

## Built

- [x] **Q14.17 A pull request's mutants count on the push that lands it.**
      (M) Run 51991295045 carried 2,154 mutants that pull requests' runs had
      proven. Ticked once a push over a red `main` has taken a proof off.
- [x] **Q14.18 One red job on `main` is asked again alone.** (S) Ticked once
      a push after a red one asked that job's suites and no other.
- [ ] **Q14.19 An advisory is judged by the change.** (M) Run 51979504522.
      Ticked once a pull request's run has read its base's tree. Left: that
      run, which takes an advisory in what a pull request leaves alone.
- [x] **Q14.20 `land.py` lands on a steady `main` alone.** (S) Ticked once it
      has landed one and refused one.
- [x] **Q14.21 A landed push asks neither fuzzing nor links again.** (S)
      Ticked once one has passed them over.
- [x] **Q14.23 A link that dies fails who adds it.** (S) `links.sh --since`
      asks the links to a host a change adds, and every link to a file. The
      nightly `ci` run asks every link. Ticked once a pull request's `links`
      job has named the links it asked and the night after has asked all.
- [x] **Q14.24 An advisory of an action is the night's.** (S)
      `kit-zizmor.sh` asks GitHub where a change touches what zizmor reads,
      and on the nightly `ci` run. Ticked once `rust / smoke` has read a
      push offline and the night after has asked GitHub.
- [ ] **Q14.25 One nightly compiler, pinned.** (S) Miri and the fuzz targets
      build on the day `.github/tools.json` pins (`nightly.sh`), and
      `pins.py` fails once it is six weeks old. Ticked once the nightly `ci`
      and `fuzz` runs have passed on it. Left: `fuzz`.
- [ ] **Q14.26 CodeQL's alerts of `main` alone.** (S) Runs 51196090837 and
      51375989101. A push fails for the alerts it opened, and the weekly
      `codeql` run for every one (`codeql.py`). Ticked once a push has been
      held against the last that passed and the weekly run has passed. Left:
      the weekly run.
- [x] **Q14.27 A landed push runs no kit again.** (S) `landed.py` answers for
      `kit.yml`, whose weekly run asks all of it. Ticked once a push that
      changes the kit's paths has passed its calls over.
- [ ] **Q14.31 A night of fuzzing ends within its time.** (S) Runs 52096686350
      and 52295255721 were cancelled at the job's limit, which lost the
      night's corpus and hid a find in `toml_edit`. Six shards run their
      targets within a deadline, a night that misses one is red, and each
      step has a time of its own. `test_fuzz.py` fails once a shard has more
      targets than fit. Ticked once a night has passed on it.

## For the owner to choose

- [ ] **Q14.22 Who is told of a night's find, and how.** (M) Run 51775282983:
      fuzzing found an input `markdown_chat` fails on, a real bug that no
      push had brought.
  - **A. As it is.** The night's `fuzz` run is red, the `ci-red` issue names
    it, the train waits. Nobody owns the bug, and the input is in an artifact
    that is gone after 30 days.
  - **B. An issue for each find.** The night opens one issue for each target
    and crash, with the input, its command and the run, labelled
    `night-find`, and the night's run stays green. The train refuses while
    one is open. A find is owned, and nothing holds it to a test.
  - **C. B, and a pull request with it.** The night also pushes a branch that
    adds the input to the target's regression inputs and opens a pull
    request, red until the fix is pushed to that branch, so the fix cannot
    land without its test.

  Recommended: **C**, in two steps, B first. B alone takes the find off the
  run's colour and gives it an owner. The pull request needs a token that
  starts workflows (the train's App) and a job, apart from the one that
  fuzzed, that may write. The find must be the same after a second run of
  the input, so a slow runner opens nothing, and an input of a target that
  reads untrusted bytes in a published version goes to a private security
  advisory and not to an issue.
- [ ] **Q14.28 A schedule that is new is late at once.** (S) `red.py` calls a
      workflow late that has had no scheduled run in its window, so one given
      its first schedule is red in the `ci-red` issue until that comes round,
      up to a week for a weekly one, with nothing wrong. Recommended: a
      workflow with no scheduled run at all is late only once its window has
      passed since the commit that gave it the schedule.
- [ ] **Q14.29 A CodeQL query added on a day of its own.** (S) A pull request
      fails for every alert open on its merge, and a push for each its base's
      analysis lacks, so one of a query GitHub adds fails both in code the
      change leaves alone. Recommended: both fail for an alert in a file the
      change touches or of a query the base was asked, and the weekly run
      for all.
- [ ] **Q14.30 Python's tests run on the oldest version it supports.** (S)
      The `python` job runs 3.13 alone, and 3.11 runs in the wheels' jobs
      only, so a fault that shows there is found late and beside a build.
      Recommended: the `python` job runs both, the gate on the newest and the
      packages' tests on each.
