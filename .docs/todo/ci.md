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
- [ ] **Q14.22 A night's find is an issue.** (M) Run 51775282983: fuzzing
      found an input `markdown_chat` fails on, a real bug that no push had
      brought. The night opens one issue for each target and crash, labelled
      `night-find`, with the input and the command that runs it again
      (`night_finds.py`), and stays green. The train takes no commit while
      one is open (`hold-label`). Ticked once a night has opened one and a
      train started by hand has refused for it.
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
- [ ] **Q14.28 A schedule that is new is not late.** (S) A workflow no
      scheduled run has answered is late once its window has passed since the
      commit that gave it the schedule (`red.py`). Ticked once the hourly
      `red` run has passed on it.
- [ ] **Q14.29 A CodeQL query added on a day of its own.** (S) A pull request
      and a push fail for an alert in a file the change touches or of a query
      the base was asked, by the rules its analysis lists, and the weekly run
      for all (`codeql.py`). Ticked once a pull request's and a push's
      `alerts` job have passed on it.
- [ ] **Q14.31 A night of fuzzing ends within its time.** (S) Runs 52096686350
      and 52295255721 were cancelled at the job's limit, which lost the
      night's corpus and hid a find in `toml_edit`. Six shards run their
      targets within a deadline, a night that misses one is red, and each
      step has a time of its own. `test_fuzz.py` fails once a shard has more
      targets than fit. Ticked once a night has passed on it.
