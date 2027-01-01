#!/usr/bin/env python3
"""Holds the repository's settings to what guards the secrets a release is
published with (.docs/guides/publishing.md, "The settings a release rests on"):

    python3 .github/scripts/settings.py

A release's jobs run from the tag it releases, so they run that tag's own
scripts with the registries' secrets. What keeps those from whoever can push a
tag is no file of the tree: it is who may make the tag, and who approves the
environment the secret is in. So each is asked of GitHub, and it says where

- an environment a workflow names is not there, as GitHub makes one that no
  rule guards the first time a job asks for it;
- it asks nobody's approval, but where UNASKED says why;
- it takes another tag or branch than `v*`, or than BRANCHES says of it;
- an administrator may pass over the approval of one of HELD;
- nothing keeps the tags of TAGS from being made, moved or deleted;
- `main` takes a commit that is not signed, or its history can be rewritten.

It reads alone, with a token that may read the repository's actions in
GH_TOKEN. Who may pass over a ruleset and which secrets there are it cannot
see, as GitHub tells an administrator alone. It exits 0 where all of it holds,
1 naming what does not, and 2 where GitHub did not answer."""
import pathlib
import re
import sys

import approved

WORKFLOWS = pathlib.Path(__file__).resolve().parents[1] / "workflows"
# The tags something is released from, or an application was handed a package
# by.
TAGS = ("v*", "check-v*", "auth-v*", "web-v*")
# What a tag is kept from by the rules of a ruleset.
KEPT = {"creation", "update", "deletion"}
# What the default branch is held to, whoever pushes.
MAIN = {"deletion", "non_fast_forward", "required_signatures"}
# The environments that wait for nobody, each with what is asked instead.
UNASKED = {"crates-more": "approved.py asks for the run's approval in `crates`"}
# The environments of a branch, as all others are of the tag `v*`.
BRANCHES = {"publish": "main"}
# The environments whose approval is asked of an administrator too.
HELD = {"crates", "crates-more"}
PAGE = 100


def environments(workflow: str) -> set[str]:
    """The environments the jobs of a workflow's text name, one for each name
    of the matrix where a job's is of its matrix."""
    found: set[str] = set()
    for job in re.split(r"(?m)^  (?=[\w-]+:\n)", workflow):
        for name in re.findall(r"(?m)^    environment: (.+)$", job):
            matrix = re.search(r"\$\{\{ matrix\.([\w-]+) \}\}", name)
            if matrix is None:
                found.add(name.strip())
                continue
            listed = re.search(rf"(?m)^        {matrix.group(1)}:\s*\[([^\]]*)\]", job)
            values = re.findall(r"[\w.-]+", listed.group(1)) if listed else []
            if not values:
                raise ValueError(f"the values of {matrix.group(0)} are not read from the job")
            found |= {name.replace(matrix.group(0), value).strip() for value in values}
    return found


def unguarded(name: str, held: dict | None, policies: list[dict]) -> list[str]:
    """What is wrong with the environment `name`, as GitHub has it, with the
    branches and tags it takes."""
    if held is None:
        return [f"the environment `{name}` is not there, and a job that asks for it makes it, with no rule"]
    wrong = []
    asks = any(rule.get("type") == "required_reviewers" and rule.get("reviewers")
               for rule in held.get("protection_rules", []))
    if not asks and name not in UNASKED:
        wrong.append(f"the environment `{name}` waits for nobody's approval")
    wanted = ("branch", BRANCHES[name]) if name in BRANCHES else ("tag", "v*")
    takes = {(each.get("type"), each.get("name")) for each in policies}
    if takes != {wanted}:
        said = ", ".join(f"the {kind} `{each}`" for kind, each in sorted(takes, key=str)) or "no list of its own"
        wrong.append(f"the environment `{name}` takes {said}, and not the {wanted[0]} `{wanted[1]}` alone")
    if name in HELD and held.get("can_admins_bypass") is not False:
        wrong.append(f"an administrator may pass over the rules of the environment `{name}`")
    return wrong


def loose(rulesets: list[dict]) -> list[str]:
    """The tags of TAGS that no active one of `rulesets` keeps whole."""
    kept: dict[str, set[str]] = {tag: set() for tag in TAGS}
    for ruleset in rulesets:
        named = ruleset.get("conditions", {}).get("ref_name", {})
        if ruleset.get("target") != "tag" or ruleset.get("enforcement") != "active" or named.get("exclude"):
            continue
        for tag, rules in kept.items():
            if {f"refs/tags/{tag}", "~ALL"} & set(named.get("include", [])):
                rules |= {rule["type"] for rule in ruleset.get("rules", [])}
    return [f"no ruleset keeps the tags `{tag}` from {', '.join(sorted(KEPT - rules))}"
            for tag, rules in kept.items() if KEPT - rules]


def paged(path: str, key: str) -> list[dict]:
    """Every one of the list `key` GitHub answers `path` with."""
    found: list[dict] = []
    while True:
        answer = approved.asked(f"{path}?per_page={PAGE}&page={len(found) // PAGE + 1}")[key]
        found += answer
        if len(answer) < PAGE:
            return found


def faults(named: set[str]) -> list[str]:
    """What is wrong with the settings, where the workflows name the
    environments `named`."""
    held = {each["name"]: each for each in paged("environments", "environments")}
    wrong = []
    for name in sorted(named):
        # GitHub keeps no list for an environment that takes every branch and
        # tag, or every protected branch.
        custom = ((held.get(name) or {}).get("deployment_branch_policy") or {}).get("custom_branch_policies")
        policies = paged(f"environments/{name}/deployment-branch-policies", "branch_policies") if custom else []
        wrong += unguarded(name, held.get(name), policies)
    wrong += loose([approved.asked(f"rulesets/{each['id']}") for each in approved.asked(f"rulesets?per_page={PAGE}")
                    if each.get("target") == "tag"])
    rules = {rule["type"] for rule in approved.asked(f"rules/branches/main?per_page={PAGE}")}
    return wrong + [f"`main` is not held to {rule}" for rule in sorted(MAIN - rules)]


def main() -> int:
    named = set().union(*(environments(path.read_text()) for path in sorted(WORKFLOWS.glob("*.yml"))))
    try:
        wrong = faults(named)
    except approved.Refused as refused:
        print(f"::error::settings: {refused}")
        return 2
    print("".join(f"::error::settings: {each}\n" for each in wrong), end="")
    if not wrong:
        print(f"settings: {len(named)} environments, {len(TAGS)} kinds of tags and `main` are guarded")
    return 1 if wrong else 0


if __name__ == "__main__":
    sys.exit(main())
