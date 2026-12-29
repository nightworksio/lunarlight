#!/usr/bin/env python3
"""Runs each job of lunarlight-check's Forgejo and GitLab wrappers, as
their CI would, over the kit's Rust project in examples/ci and over its
twins, so a wrapper whose commands do not run, or that lets what a tier
is meant to catch pass, fails here before a project includes it.

usage: check-wrappers.py [--print] <wrapper>... [--tier <tier>]...
  <wrapper> is forgejo or gitlab. --tier runs those tiers alone. --print
  writes each job's script, in each case, and runs none.

Each job is the shell its CI would run, rendered from the wrapper itself:
GitLab's variables, before_script and script, and Forgejo's steps for each
entry of its matrix. The lines that download the released command are
left out, and the command built from this tree, which must be on the
PATH, stands in for it; tests/wrappers.rs holds those lines to the
archive check-release.sh packs. An expression this cannot render fails
the run, so a wrapper that gains one is not run as something else.

The project is copied out of the tree and made a repository whose first
commit is empty and is its remote's default branch, and every job is run
as a branch's first push, with a commit before it of all zeros: the
mutants job finds its base by the default branch, and mutates the whole
project. The job that reads the event, mutants, is run again as a change
asked to be merged into the default branch: a GitLab merge request, whose
base is its target's commit, and a Forgejo pull request, whose base is
the same. GitLab's pipeline runs where the wrapper's `workflow: rules:`
say it does, read here, so a case those rules pass over runs no job.

Each twin of the project, which kit.yml holds the kit to as well, is laid
over it by examples/ci/prepare.sh and run as a branch's first push: the
job of the tier it breaks must end in the one failing check meant, read
from the report the job writes, SARIF or GitLab's Code Quality, and the
jobs of the tiers it passes must pass.
"""
import json
import os
import pathlib
import re
import shutil
import subprocess
import sys
import tempfile

import yaml

ROOT = pathlib.Path(__file__).resolve().parents[2]
WRAPPERS = ROOT / "crates/lunarlight-check/wrappers"
PROJECT = ROOT / "examples/ci/rust"
ZEROS = "0" * 40
DEFAULT_BRANCH = "main"

# The first and the last line that install the released command, as both
# wrappers write them: the first stops a runner of a machine it is not
# released for.
INSTALL_FIRST = re.compile(r'^if \[ "\$\(uname -m\)" != x86_64 \]')
INSTALL_LAST = "cp /tmp/lunarlight-check/lunarlight-check /usr/local/bin/"

# What stands for the commit of the default branch the change is made
# against, which is the project's first and is known once it is made.
PARENT = "<the default branch's commit>"
FIRST_PUSH = "a branch's first push"
# The tiers whose jobs read the event, which are run in every case; the
# others in the first push alone.
EVENTFUL = ["mutants"]

# Each twin of the Rust project, as kit.yml's EXPECTED holds the kit to it:
# the tier it breaks, the id of the one check of that tier's report that
# fails, what that check says, a piece of evidence it must show or None,
# and the tiers it passes. test_check_wrappers.py holds these to EXPECTED.
TWINS = {
    "mutant": ("mutants", "cargo-mutants", "a mutant the tests do not catch survives", "missed", ["test"]),
    "uncovered": ("coverage", "floor", "the suite runs less than 100% of the lines", None, ["test"]),
    "secret": ("secrets", "gitleaks", "gitleaks finds a secret in a commit", None, []),
    "typo": ("smoke", "typos", "typos finds a misspelling", None, []),
}
# What lays a twin over its project, as kit.yml's jobs lay one.
PREPARE = ROOT / "examples/ci/prepare.sh"
# The report each wrapper's job writes, below the project, as its tier
# command names it.
REPORTS = {"forgejo": "{tier}.sarif", "gitlab": "gl-code-quality.json"}

# What GitLab says of each case, beside the wrapper's own variables.
GITLAB_CASES = {
    FIRST_PUSH: {
        "CI_PIPELINE_SOURCE": "push",
        "CI_COMMIT_BRANCH": "first-push",
        "CI_COMMIT_BEFORE_SHA": ZEROS,
        "CI_DEFAULT_BRANCH": DEFAULT_BRANCH,
    },
    "a merge request": {
        "CI_PIPELINE_SOURCE": "merge_request_event",
        "CI_MERGE_REQUEST_DIFF_BASE_SHA": PARENT,
        "CI_COMMIT_BEFORE_SHA": ZEROS,
        "CI_DEFAULT_BRANCH": DEFAULT_BRANCH,
    },
}

# What each expression of the Forgejo wrapper stands for in each case, and
# the event the case is.
FORGEJO_CASES = {
    FIRST_PUSH: ("push", {
        "github.event.pull_request.base.sha || github.event.before": ZEROS,
        "github.event.repository.default_branch": DEFAULT_BRANCH,
    }),
    "a pull request": ("pull_request", {
        "github.event.pull_request.base.sha || github.event.before": PARENT,
        "github.event.repository.default_branch": DEFAULT_BRANCH,
    }),
}


def without_install(lines):
    """`lines` without the ones that install the released command, which
    must be there, one after another."""
    starts = [index for index, line in enumerate(lines) if INSTALL_FIRST.match(line.strip())]
    if len(starts) != 1:
        raise SystemExit("check-wrappers: a wrapper installs the command in no form this knows")
    start = starts[0]
    end = next((index for index in range(start, len(lines)) if lines[index].strip() == INSTALL_LAST), None)
    if end is None:
        raise SystemExit("check-wrappers: a wrapper installs the command in no form this knows")
    return lines[:start] + lines[end + 1:]


def holds(condition, variables):
    """Whether a rule's `if:` holds of `variables`: each of its terms,
    joined by `&&`, a variable that is set or one compared with a string. A
    condition of any other form fails the run, so a rule that gains one is
    not read as something else."""
    for term in condition.split("&&"):
        found = re.fullmatch(r'\s*\$(\w+)\s*(?:==\s*"([^"]*)"\s*)?', term)
        if found is None:
            raise SystemExit(f"check-wrappers: the GitLab wrapper has a rule this cannot read: {condition}")
        value = variables.get(found.group(1), "")
        if (value != found.group(2)) if found.group(2) is not None else not value:
            return False
    return True


def runs(rules, variables):
    """Whether GitLab runs a pipeline its `workflow: rules:` hold to: the
    first rule whose `if:` holds says, and where none holds it runs none."""
    for rule in rules:
        if holds(rule["if"], variables):
            return rule.get("when", "always") != "never"
    return False


def gitlab(case=FIRST_PUSH):
    """Each job of the GitLab wrapper in `case`: its name, its variables
    and its script; none where its rules run no pipeline."""
    wrapper = yaml.safe_load((WRAPPERS / "gitlab.yml").read_text())
    hidden = wrapper[".lunarlight-check"]
    if not runs(wrapper["workflow"]["rules"], GITLAB_CASES[case]):
        return []
    jobs = []
    for name, job in wrapper.items():
        if not isinstance(job, dict) or job.get("extends") != ".lunarlight-check":
            continue
        variables = {
            **GITLAB_CASES[case],
            **wrapper["variables"],
            **hidden["variables"],
        }
        for key, value in job["variables"].items():
            variables[key] = re.sub(r"\$(\w+)", lambda found: variables.get(found.group(1), ""), str(value))
        lines = without_install(hidden["before_script"]) + job.get("script", hidden["script"])
        jobs.append((variables["TIER"], name, variables, ["set -eu", *lines]))
    return jobs


def rendered(text, entry, case=FIRST_PUSH):
    """`text` with each expression of the Forgejo wrapper put in, as `case`
    has it."""
    expressions = FORGEJO_CASES[case][1]
    def put(found):
        expression = found.group(1).strip()
        if expression.startswith("matrix."):
            return str(entry.get(expression.removeprefix("matrix."), ""))
        if expression in expressions:
            return expressions[expression]
        raise SystemExit(f"check-wrappers: the Forgejo wrapper has an expression this cannot render: {expression}")
    return re.sub(r"\$\{\{(.*?)\}\}", put, text)


def forgejo(case=FIRST_PUSH):
    """Each job of the Forgejo wrapper's matrix in `case`: its name, its
    variables and its steps' scripts, each run by bash, the shell the
    runner takes; none where the wrapper is not started by the case's
    event."""
    wrapper = yaml.safe_load((WRAPPERS / "forgejo.yml").read_text())
    # YAML 1.1, which PyYAML reads, takes the key `on` for true.
    if FORGEJO_CASES[case][0] not in wrapper.get("on", wrapper.get(True)):
        return []
    job = wrapper["jobs"]["check"]
    jobs = []
    for entry in job["strategy"]["matrix"]["include"]:
        variables = {key: rendered(str(value), entry, case) for key, value in wrapper["env"].items()}
        steps = []
        for step in job["steps"]:
            if "run" not in step:
                continue
            lines = step["run"].splitlines()
            if any(INSTALL_FIRST.match(line.strip()) for line in lines):
                lines = without_install(lines)
                if [line for line in lines if line.strip() not in ("", "set -eu")]:
                    raise SystemExit("check-wrappers: the Forgejo step that installs the command does more")
                continue
            env = {key: rendered(str(value), entry, case) for key, value in step.get("env", {}).items()}
            steps.append((env, rendered("\n".join(lines), entry, case)))
        jobs.append((entry["tier"], f"lunarlight-check {entry['tier']}", variables, steps))
    return jobs


def git(directory, *arguments):
    """git in `directory`, as the kit's fixtures run it."""
    return subprocess.run(
        ["git", "-c", "user.name=kit", "-c", "user.email=kit@example.invalid", "-c", "commit.gpgsign=false",
         "-c", "init.defaultBranch=" + DEFAULT_BRANCH, *arguments],
        cwd=directory, check=True, capture_output=True, text=True).stdout.strip()


def project(scratch, twin=""):
    """A copy of the kit's Rust project, or of its `twin` where one is
    named, as a branch's first push: a repository whose first commit is
    empty and is its remote's default branch, and whose second holds the
    project.

    Each file is written at the time of the copy, as a checkout writes it.
    Every job builds into the one target, where cargo-mutants --in-place
    leaves the build of its last mutant, and cargo takes a source no newer
    than its build to be what was built.

    A twin is laid over the copy by prepare.sh, which reads the language
    from the name of the directory it runs in, so the copy keeps the
    project's name; the repository prepare.sh makes is set aside for this
    one."""
    remote = scratch / "remote.git"
    checked = scratch / PROJECT.name
    shutil.copytree(PROJECT, checked, copy_function=shutil.copy)
    if twin:
        subprocess.run(["bash", str(PREPARE), twin], cwd=checked, check=True)
        shutil.rmtree(checked / ".git")
    git(scratch, "init", "--quiet", "--bare", str(remote))
    git(checked, "init", "--quiet")
    git(checked, "commit", "--quiet", "--allow-empty", "--message", "the default branch")
    git(checked, "push", "--quiet", str(remote), f"HEAD:{DEFAULT_BRANCH}")
    git(checked, "remote", "add", "origin", str(remote))
    git(checked, "fetch", "--quiet", "origin")
    git(checked, "switch", "--quiet", "--create", "first-push")
    git(checked, "add", "--all")
    git(checked, "commit", "--quiet", "--message", "the project")
    return checked


def run(script, directory, env):
    """`script` by bash in `directory` with `env`; the code it exited with."""
    return subprocess.run(["bash", "--noprofile", "--norc", "-eo", "pipefail", "-c", script],
                          cwd=directory, env=env).returncode


def printed(wrapper, name, variables, steps):
    """Writes a job's variables and scripts, as --print does."""
    print(f"# {wrapper}: {name}")
    print("".join(f"# {key}={value}\n" for key, value in variables.items()), end="")
    for env, script in steps:
        print("".join(f"# {key}={value}\n" for key, value in env.items()) + script + "\n")


def ran(directory, variables, steps, target, twin=""):
    """Runs a job's steps in a fresh copy of the project, or of its `twin`,
    below `directory`, each with the PATH the steps before it added, until
    one fails; the code the one that failed exited with, or 0, and the
    copy."""
    directory.mkdir(parents=True)
    checked = project(directory, twin)
    parent = git(checked, "rev-parse", DEFAULT_BRANCH)
    variables = {key: value.replace(PARENT, parent) for key, value in variables.items()}
    steps = [({key: value.replace(PARENT, parent) for key, value in env.items()}, script.replace(PARENT, parent))
             for env, script in steps]
    path_file = directory / "path"
    path_file.touch()
    for env, script in steps:
        added = [line for line in path_file.read_text().splitlines() if line]
        environment = {**os.environ, **variables, **env, "GITHUB_PATH": str(path_file),
                       "CARGO_TARGET_DIR": str(target)}
        environment["PATH"] = os.pathsep.join([*reversed(added), environment["PATH"]])
        code = run(script, checked, environment)
        if code != 0:
            return code, checked
    return 0, checked


def failures(report):
    """Each check that failed in `report`, a SARIF log or GitLab's Code
    Quality report, as its id and the lines of its message; None where
    there is no report, or none that can be read. A message's first line
    is what the check says, and each piece of evidence is a line after it
    that starts with its name."""
    try:
        written = json.loads(report.read_text())
        if report.suffix == ".sarif":
            found = [(result["ruleId"], result["message"]["text"])
                     for log in written["runs"] for result in log["results"] if result["level"] == "error"]
        else:
            found = [(issue["check_name"], issue["description"]) for issue in written if issue["severity"] == "major"]
    except (OSError, ValueError, KeyError, TypeError):
        return None
    return [(check, text.split("\n")) for check, text in found]


def verdict(tier, twin, code, report):
    """Why a job of `tier` over the project, or its `twin`, that exited with
    `code` and wrote `report` did not end as it must; None where it did. The
    project passes every tier, and a twin the tiers it passes; the tier a
    twin breaks exits 1, a check that failed, and its report names that one
    check alone, saying what it is meant to, with the evidence it must
    show."""
    if not twin or tier != TWINS[twin][0]:
        return None if code == 0 else f"exited {code}"
    _, check, what, shown, _ = TWINS[twin]
    if code != 1:
        return f"exited {code}, and a check that failed exits 1"
    found = failures(report)
    if found is None:
        return f"wrote no report that can be read at {report.name}"
    said = [(name, lines[0]) for name, lines in found]
    if said != [(check, what)]:
        return f"failed {said}, and {[(check, what)]} is meant"
    if shown is not None and not any(line.startswith(f"{shown}: ") for line in found[0][1]):
        return f"failed as meant, showing no {shown}"
    return None


def asked(arguments):
    """Whether --print is asked, the tiers --tier names, and the wrappers."""
    printing = "--print" in arguments
    arguments = [argument for argument in arguments if argument != "--print"]
    tiers = [arguments[index + 1] for index, argument in enumerate(arguments) if argument == "--tier"]
    wrappers = [argument for index, argument in enumerate(arguments)
                if argument != "--tier" and (index == 0 or arguments[index - 1] != "--tier")]
    return printing, tiers, wrappers


def checked(job, printing, scratch):
    """Writes or runs one job of a wrapper in its case, over the project or
    a twin of it; the job's name and why where it ran and did not end as it
    must, and None otherwise."""
    wrapper, case, tier, name, variables, steps, twin = job
    if wrapper == "gitlab":
        steps = [({}, "\n".join(steps))]
    name = f"{name}, as {case}" + (f", over the twin {twin}" if twin else "")
    if printing:
        printed(wrapper, name, variables, steps)
        return None
    if case != FIRST_PUSH and tier not in EVENTFUL:
        return None
    print(f"::group::{wrapper}: {name}", flush=True)
    directory = scratch / wrapper / case.replace(" ", "-").replace("'", "") / (twin or "as-it-is") / tier
    code, copy = ran(directory, variables, steps, scratch / "target", twin)
    print("::endgroup::", flush=True)
    wrong = verdict(tier, twin, code, copy / REPORTS[wrapper].format(tier=tier))
    if wrong is None:
        return None
    print(f"::error::check-wrappers: the {wrapper} job {name} {wrong}")
    return f"{wrapper}: {name}: {wrong}"


def twinned(jobs):
    """The jobs to run over the twins: for each twin, each job of a
    branch's first push whose tier it breaks or passes."""
    return [(wrapper, case, tier, name, variables, steps, twin)
            for twin, (broken, _, _, _, passes) in TWINS.items()
            for wrapper, case, tier, name, variables, steps, _ in jobs
            if case == FIRST_PUSH and tier in (broken, *passes)]


def main(arguments):
    printing, tiers, wrappers = asked(arguments)
    readers = {"forgejo": (forgejo, FORGEJO_CASES), "gitlab": (gitlab, GITLAB_CASES)}
    if not wrappers or any(wrapper not in readers for wrapper in wrappers):
        raise SystemExit(__doc__.split("\n\n")[1])
    jobs = [(wrapper, case, *job, "") for wrapper in wrappers for case in readers[wrapper][1]
            for job in readers[wrapper][0](case)]
    if not printing:
        jobs += twinned(jobs)
    with tempfile.TemporaryDirectory(prefix="check-wrappers-") as scratch:
        answers = [checked(job, printing, pathlib.Path(scratch)) for job in jobs if not tiers or job[2] in tiers]
    failed = [answer for answer in answers if answer]
    if failed:
        print("check-wrappers: these jobs failed:\n" + "".join(f"  {job}\n" for job in failed), file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
