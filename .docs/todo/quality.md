# Lunarlight — TODO, Q: quality and architecture (agent: per item)

Part of [TODO.md](../../TODO.md), where the open phases are. The rest of
Q14 is in [ci.md](ci.md).

What a review of the committed code asks to change, from the architecture
down to names. Each item gives where (`path:line`), what is wrong and why it
matters, the change, the agent that owns it and a size (S, M or L). An item
marked **(owner)** changes a public API or waits on the owner's choice. Each
group is in order of impact.

## Q14 CI

- [ ] **Q14.15 Work reaches `main` green.** (agent: `lunarlight-architect`,
      M) Batches and Dependabot's updates go to `main`, where `ci`, `php`,
      `python`, `security` and `kit` run on each push, each job held
      against the last commit of `main` it passed, and `red` keeps the
      `ci-red` issue open while a watched workflow is red there. `main`'s
      rulesets ask for `report` and block force pushes and deletion.
      Left: one full pass on `main` before the first version is tagged.
