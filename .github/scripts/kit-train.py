#!/usr/bin/env python3
"""The release train's steps (ADR-0014), each a command kit-train.yml runs:

  kit-train.py fill        each sweep, or share of one, the head of the
                           default branch lacks, started on it
  kit-train.py pick        the commit the train leaves from, the newest that
                           passed every gate, checked out
  kit-train.py version     the version git-cliff works out since the last tag
  kit-train.py changelogs  each CHANGELOG, written whole by git-cliff, and
                           the release notes, into PLAN
  kit-train.py collect     what the release commit holds and its message,
                           into PLAN
  kit-train.py propose     the release commit on the release branch, and the
                           release pull request, from PLAN
  kit-train.py tag         the merged release pull request's commit tagged,
                           released and handed to the release workflow

Each reads what it is asked from the environment, as the workflow sets it
from its inputs, writes its answers to GITHUB_OUTPUT, and exits 1 saying
why where it cannot go on. The API is asked through `gh api`, or the
command TRAIN_API names, with GH_TOKEN and GITHUB_REPOSITORY; git-cliff is
the command CLIFF names, `git-cliff` by default.

pick, version, changelogs and collect run the project's history alone and
write nothing outside the checkout and PLAN, so the plan job holds no token
that can write. fill, propose and tag run no code of the project's."""
import base64
import json
import os
import pathlib
import re
import shlex
import subprocess
import sys
import urllib.parse
from typing import Any

# How far back from the head of the default branch a train looks for a
# commit that passed every gate.
CANDIDATES = 100
# What a push run may have ended as and still be green: a workflow whose
# every job was skipped ran nothing that failed.
GREEN = {"success", "skipped"}
# The bot whose token is a run's own, and its address GitHub gives it.
ACTIONS_BOT = "github-actions[bot] <41898282+github-actions[bot]@users.noreply.github.com>"
# The rules a version is worked out by, as git-cliff's `[bump]` keys:
# whether a feature bumps the minor and a breaking change the major even
# below 1.0. `cliff` sets neither and leaves them to the project's file.
RULES = {
    "breaking-minor": {"FEATURES_ALWAYS_BUMP_MINOR": "false", "BREAKING_ALWAYS_BUMP_MAJOR": "false"},
    "semver": {"FEATURES_ALWAYS_BUMP_MINOR": "true", "BREAKING_ALWAYS_BUMP_MAJOR": "true"},
    "cliff": {},
}
MERGES = {"fast-forward", "rebase", "squash", "merge"}
# A release's version, and that of a release candidate of one, X.Y.Z-rc.N.
VERSION = re.compile(r"(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)", re.ASCII)
CANDIDATE = re.compile(VERSION.pattern + r"-rc\.([1-9]\d*)", re.ASCII)
SHA = re.compile(r"[0-9a-f]{40}")
# A workflow's file, as a gate or the release workflow names one.
WORKFLOW_FILE = re.compile(r"[\w.-]+\.ya?ml")
GATED = re.compile(r"^Train-Gated: ([0-9a-f]{40})$", re.M)
# Each path the release commit changes, as the plan wrote it.
WRITES = re.compile(r"^Train-Writes: (.+)$", re.M)
# Who commits what createCommitOnBranch makes: GitHub itself, whose key
# signs it. A commit pushed by a person is committed by that person.
GITHUB_COMMITTER = ("web-flow", "noreply@github.com")
# The most files GitHub's compare lists; a release that changes more
# cannot be checked whole.
COMPARED = 300
# Where the release notes sit in the pull request's body, which a
# maintainer may edit before merging and the release takes as they are.
NOTES = re.compile(r"<!-- notes -->\n(.*?)\n<!-- /notes -->", re.S)
# The most a pull request's body may hold, and what is left for the notes.
BODY = 65536
TRIMMED = "\n\nThe notes are cut short here; each CHANGELOG holds them whole."


class Stop(Exception):
    """The train cannot go on, and says why."""


def env(name: str, default: str = "") -> str:
    return os.environ.get(name, default).strip()


def output(**values: str) -> None:
    """Each value written to the step's outputs, and said."""
    path = os.environ.get("GITHUB_OUTPUT")
    for name, value in values.items():
        print(f"train: {name} = {value}")
        if path:
            with open(path, "a", encoding="utf-8") as file:
                file.write(f"{name}={value}\n")


def planned() -> pathlib.Path:
    """The directory PLAN names, where the plan is kept outside the
    checkout: a plan written into the checkout would be part of the
    release commit."""
    found = env("PLAN")
    if not found:
        raise Stop("PLAN names no directory to keep the plan in")
    return pathlib.Path(found)


def run(*command: str, cwd: pathlib.Path | None = None, extra: dict[str, str] | None = None) -> str:
    done = subprocess.run(command, cwd=cwd, capture_output=True, text=True, check=False,
                          env={**os.environ, **(extra or {})})
    if done.returncode != 0:
        raise Stop(f"{shlex.join(command)} failed: {done.stderr.strip() or done.stdout.strip()}")
    return done.stdout


def git(*arguments: str) -> str:
    return run("git", *arguments).strip()


def top() -> pathlib.Path:
    return pathlib.Path(git("rev-parse", "--show-toplevel"))


def api(method: str, path: str, body: object = None, missing: bool = False, token: str = "") -> Any:
    """What the API answers `method` on `path`, the JSON `body` sent. Where
    `missing` is set, a path the API does not know is None, not a stop. It is
    asked with `token` where one is given, and else with GH_TOKEN."""
    command = [*shlex.split(env("TRAIN_API", "gh api")), "--method", method, path]
    if body is not None:
        command += ["--input", "-"]
    done = subprocess.run(command, input=json.dumps(body) if body is not None else None, capture_output=True,
                          text=True, check=False, env={**os.environ, "GH_TOKEN": token} if token else None)
    if done.returncode != 0:
        said = done.stderr.strip() or done.stdout.strip()
        if missing and "404" in said:
            return None
        raise Stop(f"the API answered {method} {path} with: {said}")
    return json.loads(done.stdout) if done.stdout.strip() else None


def repository() -> str:
    name = env("GITHUB_REPOSITORY")
    if not re.fullmatch(r"[\w.-]+/[\w.-]+", name):
        raise Stop("GITHUB_REPOSITORY names no repository")
    return name


def prefix() -> str:
    found = env("TAG_PREFIX", "v")
    if not re.fullmatch(r"[\w./-]*", found):
        raise Stop(f"the tag prefix {found!r} is no part of a tag")
    return found


def ordered(version: str) -> tuple[int, ...] | None:
    """A version as versions are ordered, each candidate before the release
    it is of, or None for what is no version the train releases."""
    if found := VERSION.fullmatch(version):
        return *map(int, found.groups()), 1, 0
    if found := CANDIDATE.fullmatch(version):
        return *map(int, found.groups()[:3]), 0, int(found.group(4))
    return None


def released(tag: str) -> tuple[int, ...] | None:
    """The version a tag of the train's is, or None for any other tag."""
    return ordered(tag.removeprefix(prefix())) if tag.startswith(prefix()) else None


def last_tag() -> str:
    """The newest tag of the train's that HEAD holds, or nothing."""
    tags = [tag for tag in git("tag", "--merged", "HEAD").splitlines() if released(tag)]
    return max(tags, key=released, default="")


# pick


SCHEDULED = re.compile(r"(?m)^\s+schedule:\s*$")


def scheduled(root: pathlib.Path) -> list[str]:
    """Each workflow of the repository that runs on a schedule."""
    directory = root / ".github/workflows"
    files = sorted([*directory.glob("*.yml"), *directory.glob("*.yaml")]) if directory.is_dir() else []
    return [path.name for path in files if SCHEDULED.search(path.read_text())]


def scheduled_at(sha: str) -> list[str]:
    """Each workflow that runs on a schedule in commit `sha`, read through
    the API, for a job that checks nothing out."""
    name = repository()
    listing = api("GET", f"repos/{name}/contents/.github/workflows?ref={sha}", missing=True) or []
    found = []
    for entry in sorted(listing, key=lambda entry: entry.get("name", "")):
        if entry.get("type") != "file" or not WORKFLOW_FILE.fullmatch(entry.get("name", "")):
            continue
        file = api("GET", f"repos/{name}/contents/.github/workflows/{entry['name']}?ref={sha}")
        if SCHEDULED.search(base64.b64decode(file.get("content", "")).decode("utf-8", "replace")):
            found.append(entry["name"])
    return found


def listed(value: str, default: str) -> list[str] | None:
    """The workflows a gate names: None for every one there is, an empty
    list for none."""
    value = value or default
    if value in {"all", "scheduled"}:
        return None
    if value == "none":
        return []
    names = value.split()
    for name in names:
        if not WORKFLOW_FILE.fullmatch(name):
            raise Stop(f"{name} is no workflow's file")
    return names


def values(text: str) -> list[str]:
    """The shards `a..b` or `a,b,c` names."""
    span = re.fullmatch(r"(\d+)\.\.(\d+)", text)
    if span and int(span.group(1)) <= int(span.group(2)):
        return [str(value) for value in range(int(span.group(1)), int(span.group(2)) + 1)]
    found = text.split(",")
    if span or not all(re.fullmatch(r"[\w.-]+", value) and ".." not in value for value in found):
        raise Stop(f"{text} names no shards: give a..b or a,b,c")
    return found


# A sweep run in shards, `file[input=values]`.
SHARDED = re.compile(rf"({WORKFLOW_FILE.pattern})\[([A-Za-z_][\w-]*)=([^]]+)\]")


def sweeps(value: str) -> list[tuple[str, str, list[str]]] | None:
    """The sweeps a gate names, each a workflow's file with the input its
    shards are told apart by and their values, `whole.yml[day=0..6]`, or
    no input where one run sweeps it all; None for every scheduled one."""
    value = value or "scheduled"
    if value in {"all", "scheduled"}:
        return None
    if value == "none":
        return []
    found = []
    for name in value.split():
        sharded = SHARDED.fullmatch(name)
        if sharded:
            found.append((sharded.group(1), sharded.group(2), values(sharded.group(3))))
        elif WORKFLOW_FILE.fullmatch(name):
            found.append((name, "", []))
        else:
            raise Stop(f"{name} is no workflow's file")
    return found


def newest(runs: list[dict], key: str) -> dict[str, dict]:
    """The newest run of each `key`, the API listing the newest first."""
    found: dict[str, dict] = {}
    for item in sorted(runs, key=lambda item: item.get("id", 0), reverse=True):
        found.setdefault(item[key], item)
    return found


def runs_of(name: str, branch: str, event: str) -> list[dict]:
    answer = api("GET", f"repos/{repository()}/actions/workflows/{name}/runs?event={event}&branch={branch}"
                        "&per_page=100")
    return answer.get("workflow_runs", [])


def label(sweep: tuple[str, str, list[str]], value: str) -> str:
    """How a part of a sweep is named: its file, and its shard's value."""
    name, given, _ = sweep
    return f"{name}[{given}={value}]" if given else name


def nights(sweep: tuple[str, str, list[str]], branch: str) -> dict[str, dict[str, dict]]:
    """The newest run of each commit, for each part of a sweep, of its runs
    on the default branch on a schedule or started by hand, which sweep
    alike: every run where one run sweeps it all, or for each shard those
    whose name says `<input> <value>`, as its run-name gives them."""
    name, given, shards = sweep
    runs = runs_of(name, branch, "schedule") + runs_of(name, branch, "workflow_dispatch")
    if not given:
        return {name: newest(runs, "head_sha")}
    said = re.compile(rf"(?<![\w-]){re.escape(given)} ([\w.-]+?)(?![\w.-])")
    parts: dict[str, list[dict]] = {value: [] for value in shards}
    for item in runs:
        found = said.search(item.get("display_title") or "")
        if found and found.group(1) in parts:
            parts[found.group(1)].append(item)
    return {label(sweep, value): newest(items, "head_sha") for value, items in parts.items()}


def ended(item: dict) -> str:
    return item.get("conclusion") or item.get("status") or "nothing"


def push_problems(sha: str, wanted: list[str] | None) -> list[str]:
    """Why the push runs of `sha` are not green, or nothing where they are."""
    answer = api("GET", f"repos/{repository()}/actions/runs?head_sha={sha}&event=push&per_page=100")
    runs = [dict(item, file=pathlib.PurePosixPath(item.get("path", "")).name)
            for item in answer.get("workflow_runs", [])]
    found = newest(runs, "file")
    if wanted is None:
        if not found:
            return ["no push ran it"]
        wanted = sorted(found)
    problems = []
    for name in wanted:
        if name not in found:
            problems.append(f"no push run of {name}")
        elif found[name].get("status") != "completed" or found[name].get("conclusion") not in GREEN:
            problems.append(f"its push run of {name} ended {ended(found[name])}")
    return problems


def gate(branch: str, scheduled_ones: list[str]) -> tuple[dict[str, dict[str, dict]], list[str] | None]:
    """What a commit is held to: the runs of each sweep, by the commit
    they ran, and the push runs it must have passed."""
    named = sweeps(env("SWEEPS"))
    if named is None:
        named = [(name, "", []) for name in scheduled_ones]
    found: dict[str, dict[str, dict]] = {}
    for sweep in named:
        found.update(nights(sweep, branch))
    return found, listed(env("PUSH_RUNS"), "all")


def problems(sha: str, held: tuple[dict[str, dict[str, dict]], list[str] | None]) -> list[str]:
    """Why `sha` did not pass every gate, or nothing where it did."""
    runs, pushes = held
    found = []
    for name, ran in runs.items():
        if sha not in ran:
            found.append(f"no night of {name} ran it")
        elif ran[sha].get("status") != "completed" or ran[sha].get("conclusion") != "success":
            found.append(f"its night of {name} ended {ended(ran[sha])}")
    if not found and pushes != []:
        found = push_problems(sha, pushes)
    return found


def unheld() -> None:
    """Stops where an issue that holds the train is open: one labelled
    HOLD_LABEL, of which none holds it where that is empty. Who labels an
    issue may write to the repository, so its title is not repeated."""
    label = env("HOLD_LABEL")
    if not label:
        return
    asked = urllib.parse.urlencode({"labels": label, "state": "open", "per_page": 100})
    # The API lists a pull request as an issue too.
    found = [issue["html_url"] for issue in api("GET", f"repos/{repository()}/issues?{asked}")
             if "pull_request" not in issue]
    if found:
        raise Stop(f"an open issue labelled {label} holds the train, so none leaves until it is closed: "
                   f"{', '.join(found)}")


def start(sweep: tuple[str, str, list[str]], value: str, branch: str, head: str) -> None:
    """A part of a sweep started by dispatch on the head of `branch`."""
    file, given, _ = sweep
    body = {"ref": branch, "inputs": {given: value}} if given else {"ref": branch}
    api("POST", f"repos/{repository()}/actions/workflows/{file}/dispatches", body)
    print(f"train: started {label(sweep, value)} on {head[:12]}, the head of {branch}")


def fill_sweep(sweep: tuple[str, str, list[str]], branch: str, head: str,
               started: list[str], waiting: list[str]) -> None:
    """Each part of `sweep` that `head` lacks, started, and named in
    `started`; each part that has not ended, the ones started included,
    named in `waiting`."""
    ran = nights(sweep, branch)
    for value in sweep[2] or [""]:
        part = label(sweep, value)
        if head in ran[part] and ended(ran[part][head]) != "cancelled":
            if ran[part][head].get("status") != "completed":
                waiting.append(part)
            continue
        start(sweep, value, branch, head)
        started.append(part)
        waiting.append(part)


def fill() -> None:
    """Each sweep, or share of one, the head of the default branch lacks,
    started on it by dispatch. A run started so runs on the branch's head,
    so the head is the commit filled, once its push runs passed; a commit
    behind it can never be. A part that ran and failed is not started
    again, as it is red; one that was cancelled never ran, and is."""
    name = repository()
    branch = env("DEFAULT_BRANCH", "main")
    head = api("GET", f"repos/{name}/branches/{branch}")["commit"]["sha"]
    if not SHA.fullmatch(head):
        raise Stop(f"{branch} names no head commit")
    pushes = listed(env("PUSH_RUNS"), "all")
    failed = push_problems(head, pushes) if pushes != [] else []
    if failed:
        print(f"train: {head[:12]}, the head of {branch}, is not green on push, so no sweep is started on it: "
              f"{'; '.join(failed)}")
        output(sha=head, filled="0", started="", waiting="0")
        return
    named = sweeps(env("SWEEPS"))
    if named is None:
        named = [(file, "", []) for file in scheduled_at(head)]
    started: list[str] = []
    waiting: list[str] = []
    for sweep in named:
        fill_sweep(sweep, branch, head, started, waiting)
    if not started:
        print(f"train: no sweep is missing on {head[:12]}, the head of {branch}")
    output(sha=head, filled=str(len(started)), started=" ".join(started), waiting=str(len(waiting)))


def candidates_on(branch: str) -> list[str]:
    """The commits the train may leave from: the one SHA asks for, or the
    newest of the branch."""
    asked = env("SHA")
    if not asked:
        return git("rev-list", "--first-parent", f"--max-count={CANDIDATES}", "HEAD").splitlines()
    if not re.fullmatch(r"[0-9a-f]{7,40}", asked):
        raise Stop(f"{asked} is no commit")
    sha = git("rev-parse", "--verify", f"{asked}^{{commit}}")
    if subprocess.run(["git", "merge-base", "--is-ancestor", sha, "HEAD"], check=False).returncode != 0:
        raise Stop(f"{sha} is not on {branch}")
    return [sha]


def wait(branch: str, looked: int, waiting: str) -> None:
    """A dry run that found no green commit while the sweeps it started
    run says what it waits for, and plans nothing."""
    said = f"filled: {env('FILLED') or 'nothing new'}; waiting for {waiting} runs on {env('FILL_SHA')}"
    print(f"train: no commit of the newest {looked} on {branch} is green yet; {said}")
    summary = os.environ.get("GITHUB_STEP_SUMMARY")
    if summary:
        with open(summary, "a", encoding="utf-8") as file:
            file.write(f"No commit on {branch} is green yet; {said}.\n")
    output(sha="")


def pick() -> None:
    root = top()
    branch = env("DEFAULT_BRANCH", "main")
    ref = env("REF_NAME")
    if env("DRY_RUN") != "true" and ref and ref != branch:
        raise Stop(f"a train leaves from {branch}, and this run is on {ref}; start it there, or ask for a dry run")
    unheld()
    candidates = candidates_on(branch)
    held = gate(branch, scheduled(root) if sweeps(env("SWEEPS")) is None else [])
    for sha in candidates:
        found = problems(sha, held)
        if not found:
            git("checkout", "--quiet", "--detach", sha)
            output(sha=sha)
            return
        print(f"train: {sha[:12]} is not green: {'; '.join(found)}")
    waiting = env("WAITING")
    if env("DRY_RUN") == "true" and waiting not in {"", "0"}:
        # The head is on its way to green, which is what a dry run that
        # fills is for; a train that would leave fails, as it has nothing
        # to leave from.
        wait(branch, len(candidates), waiting)
        return
    raise Stop(f"no commit of the newest {len(candidates)} on {branch} passed every gate, so no train leaves")


# version


def cliff(*arguments: str) -> str:
    """What git-cliff answers, with the configuration, the tags and the
    rule the train is given."""
    root = top()
    rule = env("VERSION_RULE", "breaking-minor")
    if rule not in RULES:
        raise Stop(f"{rule} is no version rule; name one of {', '.join(sorted(RULES))}")
    first = env("FIRST_VERSION", "0.1.0")
    if not VERSION.fullmatch(first):
        raise Stop(f"{first} is no first version X.Y.Z")
    # git-cliff runs at the top of the repository, so the configuration is
    # named from where the project is before it is handed over.
    config = env("CLIFF_CONFIG")
    if config and not pathlib.Path(config).is_file():
        raise Stop(f"there is no git-cliff configuration {config}")
    if not config:
        own = pathlib.Path("cliff.toml")
        config = str(own if own.is_file() else pathlib.Path(env("KIT", ".")) / ".github/scripts/kit-train.toml")
    config = str(pathlib.Path(config).resolve())
    pattern = f"^{re.escape(prefix())}[0-9]+\\.[0-9]+\\.[0-9]+$"
    extra = {f"GIT_CLIFF__BUMP__{key}": value for key, value in RULES[rule].items()}
    extra["GIT_CLIFF__BUMP__INITIAL_TAG"] = prefix() + first
    return run(*shlex.split(env("CLIFF", "git-cliff")), "--config", config, "--repository", str(root),
               "--tag-pattern", pattern, *arguments, cwd=root, extra=extra)


def version() -> None:
    last = last_tag()
    asked = env("VERSION").removeprefix(prefix())
    if asked:
        if not ordered(asked):
            raise Stop(f"{asked} is no version X.Y.Z, nor a candidate X.Y.Z-rc.N")
        found = asked
    else:
        found = cliff("--bumped-version").strip().removeprefix(prefix())
        if not VERSION.fullmatch(found):
            raise Stop(f"git-cliff worked out {found!r}, which is no version X.Y.Z")
        # git-cliff counts from the last release, so what follows a candidate
        # is the release it was of, or a later one where more has landed.
        candidate = CANDIDATE.fullmatch(last.removeprefix(prefix()))
        if candidate and ordered(found) < ordered(candidate.group(0)):
            found = ".".join(candidate.groups()[:3])
    if last and released(prefix() + found) <= released(last):
        if not asked:
            print(f"train: nothing git-cliff keeps has landed since {last}, so there is nothing to release")
            output(version="", tag="", last=last)
            return
        raise Stop(f"{found} is not after {last}")
    # Tags made by hand before the first train, a pre-release for a
    # consumer such as v0.0.2, are releases git-cliff bumps from, and the
    # patch it bumps below 0.1 would leave the train under its first version.
    first = env("FIRST_VERSION", "0.1.0")
    if not asked and VERSION.fullmatch(first) and released(prefix() + found) < released(prefix() + first):
        print(f"train: git-cliff worked out {found}, which is before the first version, {first}")
        found = first
    output(version=found, tag=prefix() + found, last=last)


# changelogs


def directories(lines: str, here: pathlib.Path) -> list[pathlib.Path]:
    """Each directory the globs of `lines` name below `here`, less those a
    line that starts with `!` names."""
    taken: dict[pathlib.Path, None] = {}
    left: set[pathlib.Path] = set()
    for line in lines.split():
        exclude = line.startswith("!")
        pattern = line.removeprefix("!")
        if pattern.startswith("/") or ".." in pathlib.PurePosixPath(pattern).parts:
            raise Stop(f"{pattern} is not below the project")
        found = [here] if pattern in {".", ""} else sorted(path for path in here.glob(pattern) if path.is_dir())
        for path in found:
            (left.add(path) if exclude else taken.setdefault(path, None))
    return [path for path in taken if path not in left]


def touched(root: pathlib.Path, within: list[str]) -> dict[str, set[str]]:
    """The commits that touched each directory of `within`, from one walk of
    the history: `.` is touched by every commit."""
    found: dict[str, set[str]] = {directory: set() for directory in within}
    for entry in run("git", "log", "--format=%x00%H", "--name-only", "HEAD", cwd=root).split("\0"):
        lines = [line for line in entry.splitlines() if line]
        if not lines:
            continue
        commit, files = lines[0], lines[1:]
        for directory in within:
            if directory == "." or any(file.startswith(f"{directory}/") for file in files):
                found[directory].add(commit)
    return found


def tidy(text: str) -> str:
    """Markdown as linters ask for it: no run of blank lines, and one line
    end at the end, whatever a template leaves."""
    return re.sub(r"\n{3,}", "\n\n", text).strip("\n") + "\n"


def render(releases: list[dict], scratch: pathlib.Path, *arguments: str) -> str:
    """What git-cliff writes of `releases`, a context it made."""
    path = scratch / "context.json"
    path.write_text(json.dumps(releases))
    return tidy(cliff("--from-context", str(path), *arguments))


def initial(releases: list[dict], said: str) -> list[dict]:
    """`releases` with the first of the train's, the oldest at FIRST_VERSION
    or after, said in the one line `said` in place of its commits, and none
    before it: what came before a first release is no change of it, and a
    history of thousands of commits says nothing to who reads its notes."""
    first = ordered(env("FIRST_VERSION", "0.1.0"))[:3]
    own = [release for release in releases if (found := released(release.get("version") or "")) and found[:3] >= first]
    if not own:
        return releases
    oldest = min(own, key=lambda release: released(release["version"]))
    commits = [commit for release in releases if release not in own or release is oldest
               for commit in release.get("commits", [])]
    # One of its own commits is written over, which holds every field the
    # context asks of a commit, and a line for each directory is kept by the
    # ids of them all.
    line = [commits[0] | {"message": said, "raw_message": said, "scope": None, "breaking": False, "group": "<!-- 1 -->Added",
                          "ids": {commit.get("id") for commit in commits}}] if commits else []
    return [dict(release, commits=line) if release is oldest else release for release in own]


def of(release: dict, touching: set[str]) -> dict:
    """`release` with the commits alone that `touching` holds."""
    return dict(release, commits=[{name: value for name, value in commit.items() if name != "ids"}
                                  for commit in release.get("commits", [])
                                  if commit.get("ids", {commit.get("id")}) & touching])


def changelogs() -> None:
    """Each CHANGELOG, and the release notes. git-cliff walks the history
    once, for every release and its commits, and each CHANGELOG is written
    from that walk with the commits that touched its directory alone:
    walking it again for each directory takes a minute each over a long
    history."""
    root = top()
    here = pathlib.Path.cwd()
    tag = env("TAG")
    plan = planned()
    if not released(tag):
        raise Stop(f"{tag!r} is no tag of the train's")
    found = directories(env("CHANGELOGS", "."), here)
    if not found:
        raise Stop("the changelogs input names no directory")
    plan.mkdir(parents=True, exist_ok=True)
    releases = json.loads(cliff("--tag", tag, "--context"))
    if said := env("FIRST_NOTES"):
        releases = initial(releases, said)
    scratch = pathlib.Path(env("RUNNER_TEMP", str(plan.parent)))
    within = {directory: directory.resolve().relative_to(root.resolve()).as_posix() for directory in found}
    commits = touched(root, sorted(set(within.values())))
    for directory, path in within.items():
        own = [of(release, commits[path]) for release in releases]
        (directory / "CHANGELOG.md").write_text(render([release for release in own if release["commits"]], scratch))
        print(f"train: wrote {(directory / 'CHANGELOG.md').resolve().relative_to(root.resolve())}")
    everything = {commit.get("id") for release in releases for commit in release.get("commits", [])}
    this = [of(release, everything) for release in releases if release.get("version") == tag]
    notes = render(this, scratch, "--strip", "all") if this and this[0].get("commits") else ""
    (plan / "notes.md").write_text(notes)


# collect


def changed(root: pathlib.Path) -> tuple[list[str], list[str]]:
    """The files the checkout changed or added, and those it deleted."""
    status = run("git", "status", "--porcelain=v1", "-z", "--untracked-files=all", cwd=root)
    written, deleted = [], []
    entries = iter(status.split("\0"))
    for entry in entries:
        if not entry:
            continue
        code, path = entry[:2], entry[3:]
        if "R" in code or "C" in code:
            deleted.append(next(entries))
        (deleted if "D" in code else written).append(path)
    return sorted(written), sorted(deleted)


def workflows(path: str) -> bool:
    """Whether `path` is under .github/, which holds what runs with the
    repository's tokens."""
    return path == ".github" or path.startswith(".github/")


def collect() -> None:
    root = top()
    plan = planned()
    tag, sha = env("TAG"), env("GATED")
    if not released(tag) or not SHA.fullmatch(sha):
        raise Stop("collect needs the TAG and the GATED commit pick and version found")
    written, deleted = changed(root)
    if not written and not deleted:
        raise Stop("the release changes no file")
    for path in [*written, *deleted]:
        if workflows(path):
            raise Stop(f"the release would change {path}, under .github/, which a release never changes")
    for path in written:
        target = plan / "files" / path
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes((root / path).read_bytes())
    message = (f"chore(release): {tag}\n\n"
               f"Every package of the repository at {tag.removeprefix(prefix())}, with the CHANGELOG of each\n"
               f"directory the train writes one for.\n\nTrain-Gated: {sha}\n"
               + "".join(f"Train-Writes: {path}\n" for path in [*written, *deleted]))
    (plan / "plan.json").write_text(json.dumps({"tag": tag, "sha": sha, "written": written, "deleted": deleted}))
    (plan / "message").write_text(message)
    for path in written:
        print(f"train: the release writes {path}")
    for path in deleted:
        print(f"train: the release deletes {path}")
    output(files=str(len(written) + len(deleted)))


# propose


def body(plan: dict, notes: str, app: bool) -> str:
    sha, tag = plan["sha"], plan["tag"]
    checks = "" if app else (
        "\nThis pull request was opened with the run's own token, which starts no workflow: "
        "close and reopen it to start its checks.\n")
    head = (f"The release {tag}, from {sha}, which passed every gate the train holds a commit to.\n\n"
            "Merging it by the merge the train expects tags the merged commit and starts the release. To "
            "release another version, start the train again with `version`; to change the notes, edit them "
            f"below.\n{checks}\n## Release notes\n\n<!-- notes -->\n")
    tail = "\n<!-- /notes -->\n"
    room = BODY - len(head) - len(tail)
    if len(notes) > room:
        notes = notes[:room - len(TRIMMED)] + TRIMMED
    return head + notes + tail


def relative(path: object) -> str:
    """`path` as the plan names it, refused where it is not a path below
    the repository's top: the plan comes from a job that ran the
    project's commands, and the commit is made with a token that writes."""
    if not isinstance(path, str) or not path or "\\" in path or "\0" in path:
        raise Stop(f"the plan names {path!r}, which is no path in the repository")
    parts = pathlib.PurePosixPath(path).parts
    if path.startswith("/") or any(part in {"..", "."} for part in parts) or path != "/".join(parts):
        raise Stop(f"the plan names {path}, which is no path below the repository's top")
    return path


def read_plan(plan_dir: pathlib.Path) -> dict:
    """The plan collect kept, each path it names checked to be below the
    repository's top."""
    plan = json.loads((plan_dir / "plan.json").read_text())
    if not released(plan["tag"]) or not SHA.fullmatch(plan["sha"]):
        raise Stop("the plan names no tag or no gated commit")
    files = (plan_dir / "files").resolve()
    plan["written"] = {relative(path): copy_of(files, path) for path in plan["written"]}
    plan["deleted"] = [relative(path) for path in plan["deleted"]]
    return plan


def copy_of(files: pathlib.Path, path: object) -> pathlib.Path:
    """The plan's copy of `path`, refused where it leaves the plan's files."""
    found = (files / relative(path)).resolve()
    if not found.is_relative_to(files):
        raise Stop(f"the plan's copy of {path} leaves its files")
    return found


def release_branch() -> str:
    branch = env("BRANCH", "release")
    if not re.fullmatch(r"[\w./-]+", branch) or branch == env("DEFAULT_BRANCH", "main"):
        raise Stop(f"{branch} cannot be the release branch")
    return branch


def signer(slug: str) -> str:
    """Who signs the release commit off: the App APP_SLUG names, or the
    run's own bot."""
    if not slug:
        return ACTIONS_BOT
    if not re.fullmatch(r"[\w-]+", slug):
        raise Stop(f"{slug} is no App's name")
    user = api("GET", f"users/{slug}[bot]")
    return f"{slug}[bot] <{user['id']}+{slug}[bot]@users.noreply.github.com>"


def point(name: str, branch: str, sha: str) -> None:
    """The release branch, made or moved to the gated commit."""
    refs = api("GET", f"repos/{name}/git/matching-refs/heads/{branch}") or []
    if any(ref.get("ref") == f"refs/heads/{branch}" for ref in refs):
        api("PATCH", f"repos/{name}/git/refs/heads/{branch}", {"sha": sha, "force": True})
    else:
        api("POST", f"repos/{name}/git/refs", {"ref": f"refs/heads/{branch}", "sha": sha})


def release_commit(name: str, branch: str, plan: dict, message: str) -> str:
    """The release commit, made on the release branch through the API,
    which GitHub commits and signs."""
    headline, _, rest = message.partition("\n\n")
    additions = [{"path": path, "contents": base64.b64encode(copy.read_bytes()).decode()}
                 for path, copy in plan["written"].items()]
    query = ("mutation($input: CreateCommitOnBranchInput!) "
             "{ createCommitOnBranch(input: $input) { commit { oid } } }")
    answer = api("POST", "graphql", {"query": query, "variables": {"input": {
        "branch": {"repositoryNameWithOwner": name, "branchName": branch},
        "expectedHeadOid": plan["sha"],
        "message": {"headline": headline, "body": rest},
        "fileChanges": {"additions": additions, "deletions": [{"path": path} for path in plan["deleted"]]},
    }}})
    if not isinstance(answer, dict) or answer.get("errors") or not answer.get("data"):
        raise Stop(f"the release commit was not made: {json.dumps(answer)}")
    return answer["data"]["createCommitOnBranch"]["commit"]["oid"]


def release_pull(name: str, branch: str, title: str, text: str) -> int:
    """The release pull request, opened or brought up to date."""
    owner = name.split("/")[0]
    open_ = api("GET", f"repos/{name}/pulls?head={owner}:{branch}&state=open") or []
    if open_:
        number = open_[0]["number"]
        api("PATCH", f"repos/{name}/pulls/{number}", {"title": title, "body": text})
        return number
    return api("POST", f"repos/{name}/pulls", {"title": title, "head": branch,
                                               "base": env("DEFAULT_BRANCH", "main"), "body": text})["number"]


def propose() -> None:
    plan_dir = planned()
    plan = read_plan(plan_dir)
    branch = release_branch()
    name = repository()
    slug = env("APP_SLUG")
    by = signer(slug)
    point(name, branch, plan["sha"])
    message = (plan_dir / "message").read_text().rstrip("\n") + f"\nSigned-off-by: {by}\n"
    commit = release_commit(name, branch, plan, message)
    text = body(plan, (plan_dir / "notes.md").read_text().strip(), bool(slug))
    number = release_pull(name, branch, f"chore(release): {plan['tag']}", text)
    output(commit=commit, pull=str(number))


# tag


def merged_as(merge: str, landed: dict, made: dict) -> str:
    """Why the commit that landed is not the release commit merged by
    `merge`, or nothing where it is. A fast-forward lands the release
    commit itself, its signature and all."""
    if merge == "fast-forward":
        if landed.get("sha") != made["sha"]:
            return "it was expected to be fast-forwarded, and the merged commit is not the release commit"
        return ""
    parents = len(landed.get("parents", []))
    if landed.get("tree", {}).get("sha") != made["commit"]["tree"]["sha"]:
        return "the merged commit holds another tree than the release commit, so more than the release landed"
    if merge == "merge" and parents != 2:
        return f"it was expected to be merged by a merge commit, and the merged commit has {parents} parents"
    if merge != "merge" and parents != 1:
        return f"it was expected to be merged by {merge}, and the merged commit has {parents} parents"
    if merge == "rebase" and landed.get("message") != made["commit"]["message"]:
        return "it was expected to be rebased, and the merged commit has another message than the release commit"
    return ""


def merged_pull(name: str, branch: str) -> dict:
    """The pull request the event says was merged, refused where it is no
    release pull request from `branch` merged into the default branch."""
    event = json.loads(pathlib.Path(env("GITHUB_EVENT_PATH")).read_text())
    pull = event.get("pull_request") or {}
    if not (pull.get("merged") and pull["head"]["ref"] == branch and pull["head"]["repo"]["full_name"] == name
            and pull["base"]["ref"] == env("DEFAULT_BRANCH", "main")):
        raise Stop(f"the event is no release pull request from {branch} merged into the default branch")
    return pull


def made_by_train(name: str, pull: dict) -> dict:
    """The release pull request's one commit, refused where the train did
    not make it."""
    commits = api("GET", f"repos/{name}/pulls/{pull['number']}/commits?per_page=100") or []
    if len(commits) != 1:
        raise Stop(f"the release pull request holds {len(commits)} commits, and the train makes one; "
                   "start the train again")
    made = commits[0]
    # Anyone who may push the release branch could write a commit that
    # reads as the train's; the train's own is made by its bot through
    # the API, and GitHub signs it.
    bot = f"{env('APP_SLUG')}[bot]" if env("APP_SLUG") else "github-actions[bot]"
    if (made.get("author") or {}).get("login") != bot:
        raise Stop(f"the release commit was not made by {bot}, which the train makes it as")
    if not ((made["commit"].get("verification") or {}).get("verified")):
        raise Stop("the release commit carries no signature GitHub verified, as the train's does")
    # An author is only an address, which anyone may write, and a verified
    # signature vouches for the committer alone; the train's commit is
    # committed, and signed, by GitHub.
    committer = ((made.get("committer") or {}).get("login"), (made["commit"].get("committer") or {}).get("email"))
    if committer != GITHUB_COMMITTER:
        raise Stop("the release commit was not committed by GitHub, which commits what the train makes through "
                   "its API")
    return made


def tag_of(made: dict) -> str:
    """The tag the release commit's subject names."""
    subject = made["commit"]["message"].split("\n", 1)[0]
    found = re.fullmatch(r"chore\(release\): (\S+)", subject)
    if not found or not released(found.group(1)):
        raise Stop(f"the release commit's subject {subject!r} names no tag of the train's")
    return found.group(1)


def gated_of(made: dict) -> str:
    """The commit the release commit stands on, held to every gate again,
    so a release never lands on a commit that is not green, whoever wrote
    it."""
    gated = GATED.search(made["commit"]["message"])
    parents = [parent["sha"] for parent in made.get("parents", [])]
    if not gated or parents != [gated.group(1)]:
        raise Stop("the release commit does not stand on the commit the train gated")
    sha = gated.group(1)
    held = gate(env("DEFAULT_BRANCH", "main"), scheduled_at(sha) if sweeps(env("SWEEPS")) is None else [])
    failed = problems(sha, held)
    if failed:
        raise Stop(f"the gated commit {sha} did not pass every gate: {'; '.join(failed)}")
    return sha


def check_writes(name: str, gated: str, made: dict) -> None:
    """What the release commit changes is what the plan wrote, and never
    anything that runs with the repository's tokens."""
    listed = set(WRITES.findall(made["commit"]["message"]))
    compared = api("GET", f"repos/{name}/compare/{gated}...{made['sha']}") or {}
    files = compared.get("files") or []
    if not files or len(files) >= COMPARED:
        raise Stop(f"the release commit changes {len(files)} files, which the train cannot check whole")
    for file in files:
        for path in {file.get("filename"), file.get("previous_filename")} - {None}:
            if workflows(path):
                raise Stop(f"the release commit changes {path}, under .github/, which a release never changes")
            if path not in listed:
                raise Stop(f"the release commit changes {path}, which its plan does not write")


def landed_as(name: str, pull: dict, merge: str, made: dict) -> str:
    """The commit the merge landed, refused where it is not the release
    commit merged by `merge`."""
    landed_sha = pull.get("merge_commit_sha") or ""
    if not SHA.fullmatch(landed_sha):
        raise Stop("the pull request names no merged commit")
    why = merged_as(merge, api("GET", f"repos/{name}/git/commits/{landed_sha}"), made)
    if why:
        raise Stop(f"{why}; start the train again")
    return landed_sha


def publish(name: str, tag_name: str, landed_sha: str, pull: dict) -> None:
    """The tag, as a GitHub release with the pull request's notes or as a
    tag alone, a candidate's as a pre-release that is never the latest. It is
    made with TAG_TOKEN, the App's, where there is one: a ruleset may let the
    App alone make the train's tags."""
    token = env("TAG_TOKEN")
    candidate = CANDIDATE.fullmatch(tag_name.removeprefix(prefix())) is not None
    refs = api("GET", f"repos/{name}/git/matching-refs/tags/{tag_name}") or []
    existing = [ref for ref in refs if ref.get("ref") == f"refs/tags/{tag_name}"]
    if existing and existing[0]["object"]["sha"] != landed_sha:
        raise Stop(f"{tag_name} is a tag of {existing[0]['object']['sha']} already")
    # A body edited on GitHub's page ends its lines with \r\n.
    notes = NOTES.search((pull.get("body") or "").replace("\r\n", "\n"))
    if env("GITHUB_RELEASE", "true") == "true":
        if api("GET", f"repos/{name}/releases/tags/{tag_name}", missing=True) is None:
            api("POST", f"repos/{name}/releases", {"tag_name": tag_name, "target_commitish": landed_sha,
                                                   "name": tag_name, "body": notes.group(1) if notes else "",
                                                   "prerelease": candidate,
                                                   "make_latest": "false" if candidate else "true"}, token=token)
            print(f"train: released {tag_name} at {landed_sha}")
    elif not existing:
        api("POST", f"repos/{name}/git/refs", {"ref": f"refs/tags/{tag_name}", "sha": landed_sha}, token=token)
        print(f"train: tagged {landed_sha} {tag_name}")


def start_release(name: str, tag_name: str) -> None:
    """The release workflow, started for the tag, where one is named."""
    workflow = env("RELEASE_WORKFLOW")
    if not workflow:
        return
    if not WORKFLOW_FILE.fullmatch(workflow):
        raise Stop(f"{workflow} is no workflow's file")
    api("POST", f"repos/{name}/actions/workflows/{workflow}/dispatches", {"ref": tag_name, "inputs": {
        "tag": tag_name, "registries": env("REGISTRIES"), "credentials": env("CREDENTIALS", "oidc")}})
    print(f"train: started {workflow} for {tag_name}")


def tag() -> None:
    name = repository()
    merge = env("MERGE", "fast-forward")
    if merge not in MERGES:
        raise Stop(f"{merge} is no merge; name one of {', '.join(sorted(MERGES))}")
    pull = merged_pull(name, env("BRANCH", "release"))
    made = made_by_train(name, pull)
    tag_name = tag_of(made)
    unheld()
    check_writes(name, gated_of(made), made)
    landed_sha = landed_as(name, pull, merge, made)
    publish(name, tag_name, landed_sha, pull)
    start_release(name, tag_name)
    output(tag=tag_name, sha=landed_sha)


COMMANDS = {"fill": fill, "pick": pick, "version": version, "changelogs": changelogs, "collect": collect, "propose": propose,
            "tag": tag}


def main(arguments: list[str]) -> int:
    if len(arguments) != 1 or arguments[0] not in COMMANDS:
        print(f"usage: kit-train.py <{'|'.join(COMMANDS)}>", file=sys.stderr)
        return 2
    try:
        COMMANDS[arguments[0]]()
    except Stop as stop:
        print(f"::error::train: {stop}")
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
