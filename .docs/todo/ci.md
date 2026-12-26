# Lunarlight — TODO, Q14: main stays green (agent: `lunarlight-architect`)

Part of [TODO.md](../../TODO.md), and the rest of Q14 in
[quality.md](quality.md). [How main stays green](../guides/main-stays-green.md)
says what holds.

## Built

- [ ] **Q14.17 A pull request's mutants count on the push that lands it.**
      (M) Run 51991295045 carried 2,154 mutants that pull requests' runs had
      proven. Ticked once a push over a red `main` has taken a proof off.
- [ ] **Q14.18 One red job on `main` is asked again alone.** (S) Ticked once
      a push after a red one asked that job's suites and no other.
- [ ] **Q14.19 An advisory is judged by the change.** (M) Run 51979504522.
      Ticked once a pull request's run has read its base's tree.
- [ ] **Q14.20 `land.py` lands on a steady `main` alone.** (S) Ticked once it
      has landed one and refused one.
- [ ] **Q14.21 A landed push asks neither fuzzing nor links again.** (S)
      Ticked once one has passed them over.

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

- [ ] **Q14.23 A link that dies.** (S) It fails every pull request at once, as
      an advisory did. Recommended: a pull request fails for a link its
      change adds, and the nightly run for every one.
- [ ] **Q14.24 An advisory of an action.** (S) zizmor asks GitHub for the
      advisories of the actions the workflows use, in the smoke tier of every
      run. Recommended: offline on a pull request and a push that change no
      workflow, online on the nightly run.
- [ ] **Q14.25 The nightly compiler of the day.** (S) Miri and the fuzz
      targets build on whatever nightly came out, so one that is broken fails
      a pull request, a push or a night. Recommended: a dated nightly in
      `.github/tools.json`, which `pins.py` says is old.
- [ ] **Q14.26 CodeQL's alerts of `main` alone.** (S) Runs 51196090837 and
      51375989101: an alert about the default branch's cache is raised on
      `main` and on no pull request. Recommended: such a query's alert is
      told by the weekly run, and a push fails for the alerts it opened.
- [ ] **Q14.27 `kit.yml` on a landed push.** (S) It runs whole again, over the
      network, what its pull request passed. Recommended: `landed.py` answers
      for it too.
