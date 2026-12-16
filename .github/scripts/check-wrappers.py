#!/usr/bin/env python3
"""Runs each job of lunarlight-check's Forgejo and GitLab wrappers, as
their CI would, over the kit's Rust project in examples/ci, so a wrapper
whose commands do not run fails here before a project includes it.

usage: check-wrappers.py [--print] <wrapper>... [--tier <tier>]...
  <wrapper> is forgejo or gitlab. --tier runs those tiers alone. --print
  writes each job's script and runs none.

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
project.
"""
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

# What each expression of the Forgejo wrapper stands for on a branch's
# first push.
EXPRESSIONS = {
    "github.event.pull_request.base.sha || github.event.before": ZEROS,
    "github.event.repository.default_branch": DEFAULT_BRANCH,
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


def gitlab():
    """Each job of the GitLab wrapper: its name, its variables and its
    script."""
    wrapper = yaml.safe_load((WRAPPERS / "gitlab.yml").read_text())
    hidden = wrapper[".lunarlight-check"]
    jobs = []
    for name, job in wrapper.items():
        if not isinstance(job, dict) or job.get("extends") != ".lunarlight-check":
            continue
        variables = {
            "CI_COMMIT_BEFORE_SHA": ZEROS,
            "CI_DEFAULT_BRANCH": DEFAULT_BRANCH,
            **wrapper["variables"],
            **hidden["variables"],
        }
        for key, value in job["variables"].items():
            variables[key] = re.sub(r"\$(\w+)", lambda found: variables.get(found.group(1), ""), str(value))
        lines = without_install(hidden["before_script"]) + job.get("script", hidden["script"])
        jobs.append((variables["TIER"], name, variables, ["set -eu", *lines]))
    return jobs


def rendered(text, entry):
    """`text` with each expression of the Forgejo wrapper put in."""
    def put(found):
        expression = found.group(1).strip()
        if expression.startswith("matrix."):
            return str(entry.get(expression.removeprefix("matrix."), ""))
        if expression in EXPRESSIONS:
            return EXPRESSIONS[expression]
        raise SystemExit(f"check-wrappers: the Forgejo wrapper has an expression this cannot render: {expression}")
    return re.sub(r"\$\{\{(.*?)\}\}", put, text)


def forgejo():
    """Each job of the Forgejo wrapper's matrix: its name, its variables and
    its steps' scripts, each run by bash, the shell the runner takes."""
    wrapper = yaml.safe_load((WRAPPERS / "forgejo.yml").read_text())
    job = wrapper["jobs"]["check"]
    jobs = []
    for entry in job["strategy"]["matrix"]["include"]:
        variables = {key: rendered(str(value), entry) for key, value in wrapper["env"].items()}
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
            env = {key: rendered(str(value), entry) for key, value in step.get("env", {}).items()}
            steps.append((env, rendered("\n".join(lines), entry)))
        jobs.append((entry["tier"], f"lunarlight-check {entry['tier']}", variables, steps))
    return jobs


def git(directory, *arguments):
    """git in `directory`, as the kit's fixtures run it."""
    return subprocess.run(
        ["git", "-c", "user.name=kit", "-c", "user.email=kit@example.invalid", "-c", "commit.gpgsign=false",
         "-c", "init.defaultBranch=" + DEFAULT_BRANCH, *arguments],
        cwd=directory, check=True, capture_output=True, text=True).stdout.strip()


def project(scratch):
    """A copy of the kit's Rust project as a branch's first push: a
    repository whose first commit is empty and is its remote's default
    branch, and whose second holds the project."""
    remote = scratch / "remote.git"
    checked = scratch / "project"
    shutil.copytree(PROJECT, checked)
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
    """`script` by bash in `directory` with `env`; whether it passed."""
    return subprocess.run(["bash", "--noprofile", "--norc", "-eo", "pipefail", "-c", script],
                          cwd=directory, env=env).returncode == 0


def main(arguments):
    printing = "--print" in arguments
    arguments = [argument for argument in arguments if argument != "--print"]
    tiers = [arguments[index + 1] for index, argument in enumerate(arguments) if argument == "--tier"]
    wrappers = [argument for index, argument in enumerate(arguments)
                if argument != "--tier" and (index == 0 or arguments[index - 1] != "--tier")]
    readers = {"forgejo": forgejo, "gitlab": gitlab}
    if not wrappers or any(wrapper not in readers for wrapper in wrappers):
        raise SystemExit(__doc__.split("\n\n")[1])
    failed = []
    with tempfile.TemporaryDirectory(prefix="check-wrappers-") as scratch:
        scratch = pathlib.Path(scratch)
        target = scratch / "target"
        for wrapper in wrappers:
            for tier, name, variables, steps in readers[wrapper]():
                if tiers and tier not in tiers:
                    continue
                if wrapper == "gitlab":
                    steps = [({}, "\n".join(steps))]
                if printing:
                    print(f"# {wrapper}: {name}")
                    print("".join(f"# {key}={value}\n" for key, value in variables.items()), end="")
                    for env, script in steps:
                        print("".join(f"# {key}={value}\n" for key, value in env.items()) + script + "\n")
                    continue
                print(f"::group::{wrapper}: {name}", flush=True)
                directory = scratch / wrapper / tier
                directory.mkdir(parents=True)
                checked = project(directory)
                path_file = directory / "path"
                path_file.touch()
                passed = True
                for env, script in steps:
                    added = [line for line in path_file.read_text().splitlines() if line]
                    environment = {**os.environ, **variables, **env, "GITHUB_PATH": str(path_file),
                                   "CARGO_TARGET_DIR": str(target)}
                    environment["PATH"] = os.pathsep.join([*reversed(added), environment["PATH"]])
                    if not run(script, checked, environment):
                        passed = False
                        break
                print("::endgroup::", flush=True)
                if not passed:
                    print(f"::error::check-wrappers: the {wrapper} job {name} failed")
                    failed.append(f"{wrapper}: {name}")
    if failed:
        print("check-wrappers: these jobs failed:\n" + "".join(f"  {job}\n" for job in failed), file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
