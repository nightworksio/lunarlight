#!/usr/bin/env python3
"""Publishes the workspace's crates, and those of each workspace of its own
under standalone/, to crates.io, each once, in the order their
dependencies ask (release.yml's crates-publish).

    crates.py plan      each crate that is published, in that order, one
                        to a line, with the dev-dependencies a crate is
                        published without
    crates.py verify    every crate that is published packed and built from
                        its package by cargo package, those of a
                        workspace all at once
    crates.py publish   each crate the index does not hold at its version,
                        uploaded as it is packed, with nothing built

A crate is published where cargo would publish it to crates.io: every one
but those that say `publish = false`. A workspace under standalone/ keeps
a lockfile of its own, which Fastly's library cannot share with the root's,
so its crates are packed and uploaded from inside it, and are built from
their packages after the crates they take: cargo reads each of those from
the package it packed (a patch of crates.io for each, given on the command
line), as crates.io does not hold them yet. A crate comes after each crate it
depends on, and after each it is tested with where that makes no circle.
crates.io takes a dependency only on a crate it holds, whatever its kind,
so a crate that is tested with one that depends on it is published, the
first time, without that dev-dependency: it is left out of the manifest in
the checkout, which nobody commits. Taking a crate needs nothing it is
tested with.

A version the index holds is left as it is, so a run that stopped is
started again and goes on where it stopped. crates.io lets an account
create five crates at once and one more each ten minutes, and take thirty
new versions at once and one more each minute
(https://crates.io/docs/rate-limits). A refusal says when to try again,
and the script waits for it, until DEADLINE minutes since it started
(330 by default, below the job's limit). Then it stops, says `left=yes` to
GITHUB_OUTPUT and ends well, and release.yml's next job for crates.io goes on
from there; a run that published the last says `left=`.

Before a crate is packed, both licences and NOTICE.md are written beside
its manifest (licences.py put), and the packed crate is held to them
(licences.py check).

Building a crate runs the code of its dependencies, build scripts and
macros, so nothing is built where a token is: `verify` builds each package
in a job that holds no secret and may ask for no OIDC token, and `publish`
uploads with `--no-verify`. cargo is never given the run's means to ask
for an OIDC token, and the registry's token is given to `cargo publish`
alone.

The token is CARGO_REGISTRY_TOKEN where it is set, which a crate that
crates.io does not hold yet needs. Otherwise the run proves to crates.io
which workflow of which repository it is (trusted publishing), and the
token crates.io hands back for it is taken back when the script ends. Such a
token holds for half an hour, so another is asked for once one is RENEWED
seconds old, and the one before it is taken back. No token is printed. CRATES_IO and CRATES_INDEX name another registry and
index, and CARGO another cargo, for the tests.

It exits 0 when every crate is held at its version, 1 saying why where one
is not, and 2 on a command it does not know."""
import email.utils
import hashlib
import json
import os
import pathlib
import re
import subprocess
import sys
import time
import urllib.error
import urllib.request
from dataclasses import dataclass, field
from datetime import UTC, datetime

ROOT = pathlib.Path(__file__).resolve().parents[2]
SCRIPTS = pathlib.Path(__file__).resolve().parent
LICENCES = SCRIPTS / "licences.py"
# crates.io answers no request that says nothing of who sends it.
AGENT = {"User-Agent": "lunarlight-release (https://github.com/nightworksio/lunarlight)"}
REGISTRY = "crates-io"
AGAIN = re.compile(r"Please try again after ([A-Z][a-z]{2}, \d{2} [A-Z][a-z]{2} \d{4} \d{2}:\d{2}:\d{2} GMT)")
DEV_TABLE = re.compile(r"^\[(?:target\..+\.)?dev-dependencies\]$")
# The workspaces of their own, each a directory with a manifest of its own.
STANDALONE = "standalone"


# How old a token of crates.io's for this run may be when it is used, well
# within the thirty minutes one holds.
RENEWED = 15 * 60


class Stop(Exception):
    """A crate cannot be published."""


class Later(Exception):
    """crates.io takes the next crate past this run's time."""


@dataclass
class Crate:
    name: str
    version: str
    manifest: pathlib.Path
    # The workspace it is packed in, and the directory cargo packs it into.
    workspace: pathlib.Path
    target: pathlib.Path
    needs: set[str] = field(default_factory=set)
    tested_with: set[str] = field(default_factory=set)

    def archive(self) -> pathlib.Path:
        return self.target / "package" / f"{self.name}-{self.version}.crate"


def publishable(metadata: dict) -> list[dict]:
    """The packages of a workspace's own members that cargo would publish to crates.io."""
    members = set(metadata["workspace_members"])
    return [package for package in metadata["packages"] if package["id"] in members
            and (package.get("publish") is None or REGISTRY in package["publish"])]


def published(*metadatas: dict) -> dict[str, Crate]:
    """The crates of the workspaces that cargo would publish to crates.io,
    each with the others of them it depends on and is tested with, of its
    own workspace or another."""
    crates = {}
    for metadata in metadatas:
        for package in publishable(metadata):
            if package["name"] in crates:
                raise Stop(f"two workspaces publish a crate {package['name']}")
            crates[package["name"]] = (package, Crate(
                package["name"], package["version"], pathlib.Path(package["manifest_path"]),
                pathlib.Path(metadata["workspace_root"]), pathlib.Path(metadata["target_directory"])))
    for package, crate in crates.values():
        linked(crate, package, crates)
    return {name: crate for name, (_, crate) in crates.items()}


def linked(crate: Crate, package: dict, crates: dict) -> None:
    """What a crate depends on and is tested with, of the crates published."""
    for dependency in package["dependencies"]:
        name = dependency["name"]
        # A dev-dependency by its path alone, with no version, is one cargo
        # drops from what it publishes.
        if dependency["kind"] == "dev" and dependency.get("path") and dependency.get("req") == "*":
            continue
        if name in crates and name != crate.name:
            (crate.tested_with if dependency["kind"] == "dev" else crate.needs).add(name)


def ordered(crates: dict[str, Crate]) -> list[tuple[Crate, list[str]]]:
    """Each crate after every crate it depends on, and after each it is
    tested with where that makes no circle, with the dev-dependencies that
    come after it. Of the crates that may come next, the one with the fewest
    dev-dependencies still to come is, and then by name."""
    placed: set[str] = set()
    order = []
    while len(order) < len(crates):
        ready = [crate for name, crate in crates.items() if name not in placed and crate.needs <= placed]
        if not ready:
            circle = sorted(name for name in crates if name not in placed)
            raise Stop(f"the crates {', '.join(circle)} depend on each other in a circle")
        crate = min(ready, key=lambda crate: (len(crate.tested_with - placed), crate.name))
        order.append((crate, sorted(crate.tested_with - placed)))
        placed.add(crate.name)
    return order


def index_path(name: str) -> str:
    """Where crates.io's sparse index keeps a crate (cargo's index layout)."""
    name = name.lower()
    if len(name) <= 2:
        return f"{len(name)}/{name}"
    if len(name) == 3:
        return f"3/{name[0]}/{name}"
    return f"{name[:2]}/{name[2:4]}/{name}"


def versions(name: str) -> dict[str, str] | None:
    """The versions the index holds of a crate, each with the SHA-256 it says
    of it, or None where it holds no such crate."""
    index = os.environ.get("CRATES_INDEX", "https://index.crates.io").rstrip("/")
    try:
        with urllib.request.urlopen(urllib.request.Request(f"{index}/{index_path(name)}", headers=AGENT),
                                    timeout=30) as answer:
            text = answer.read().decode()
    except urllib.error.HTTPError as error:
        if error.code == 404:
            return None
        raise
    except urllib.error.URLError as error:
        # An index of files, a test's, has no file for a crate it lacks.
        if isinstance(error.reason, FileNotFoundError):
            return None
        raise
    said = [json.loads(line) for line in text.splitlines() if line.strip()]
    return {each["vers"]: each.get("cksum", "") for each in said}


def without(manifest: str, names: list[str]) -> str:
    """A manifest without the dev-dependencies `names`, each written on a
    line of its own, as the workspace writes them."""
    lines = manifest.split("\n")
    kept, left, table = [], set(), ""
    for line in lines:
        stripped = line.strip()
        if stripped.startswith("["):
            table = stripped
        key = re.match(r"([A-Za-z0-9_-]+)\s*(?:\.workspace\s*)?=", stripped)
        if DEV_TABLE.match(table) and key and key.group(1) in names:
            left.add(key.group(1))
            continue
        kept.append(line)
    if lacking := sorted(set(names) - left):
        raise Stop(f"the manifest names no dev-dependency {', '.join(lacking)} on a line of its own")
    return "\n".join(kept)


def again(output: str) -> datetime | None:
    """When crates.io says to try again, where it refused for the rate."""
    found = AGAIN.search(output)
    return email.utils.parsedate_to_datetime(found.group(1)) if found else None


# What cargo is never handed: the token, but to the one call that uploads,
# and the run's means to ask for an OIDC token.
WITHHELD = ("CARGO_REGISTRY_TOKEN", "ACTIONS_ID_TOKEN_REQUEST_URL", "ACTIONS_ID_TOKEN_REQUEST_TOKEN")


def cargo(*arguments: str, token: str = "", cwd: pathlib.Path = ROOT) -> subprocess.CompletedProcess:
    command = [os.environ.get("CARGO", "cargo"), *arguments]
    print(f"crates: {' '.join(command)}" + (f" (in {cwd.relative_to(ROOT)})" if cwd != ROOT else ""), flush=True)
    environment = {name: value for name, value in os.environ.items() if name not in WITHHELD}
    if token:
        environment["CARGO_REGISTRY_TOKEN"] = token
    done = subprocess.run(command, cwd=cwd, env=environment, capture_output=True, text=True, check=False)
    sys.stdout.write(done.stdout)
    sys.stderr.write(done.stderr)
    return done


def workspaces() -> list[pathlib.Path]:
    """The root workspace, and each of its own under standalone/."""
    return [ROOT, *sorted(manifest.parent for manifest in (ROOT / STANDALONE).glob("*/Cargo.toml"))]


def metadata(workspace: pathlib.Path = ROOT) -> dict:
    done = subprocess.run([os.environ.get("CARGO", "cargo"), "metadata", "--no-deps", "--format-version", "1",
                           "--locked"], cwd=workspace, capture_output=True, text=True, check=False)
    if done.returncode != 0:
        raise Stop(f"cargo metadata failed in {workspace}: {done.stderr.strip()}")
    return json.loads(done.stdout)


def everything() -> list[tuple[Crate, list[str]]]:
    """Every crate of every workspace that is published, in the order they
    are published in."""
    return ordered(published(*map(metadata, workspaces())))


def packs(order: list[tuple[Crate, list[str]]]) -> list[tuple[pathlib.Path, list[Crate]]]:
    """The crates of each workspace, in the order they are published, the
    workspaces in an order where each comes after those whose crates its
    crates depend on or are tested with; the root's first where it may."""
    crates = {crate.name: crate for crate, _ in order}
    groups: dict[pathlib.Path, list[Crate]] = {}
    for crate, _ in order:
        groups.setdefault(crate.workspace, []).append(crate)
    after = {workspace: {crates[name].workspace for crate in group for name in crate.needs | crate.tested_with}
             - {workspace} for workspace, group in groups.items()}
    placed: list[pathlib.Path] = []
    while len(placed) < len(groups):
        ready = [workspace for workspace in groups if workspace not in placed and after[workspace] <= set(placed)]
        if not ready:
            circle = sorted(str(workspace) for workspace in groups if workspace not in placed)
            raise Stop(f"the workspaces {', '.join(circle)} take each other's crates in a circle")
        placed.append(min(ready, key=lambda workspace: (workspace != ROOT, str(workspace))))
    return [(workspace, groups[workspace]) for workspace in placed]


def patched(crates: list[Crate]) -> list[str]:
    """cargo's arguments that read each of `crates` from the package it was
    packed and built from, where crates.io holds none of them yet."""
    return [argument for crate in crates for argument in (
        "--config", f'patch.crates-io.{crate.name}.path="{crate.archive().with_suffix("")}"')]


def registry() -> str:
    return os.environ.get("CRATES_IO", "https://crates.io").rstrip("/")


def asked(url: str, method: str, body: dict | None = None, token: str = "",
          headers: dict[str, str] | None = None) -> dict:
    """crates.io's JSON answer to a request; a token crates.io handed for a
    run is sent as a bearer's, and `headers` beside it."""
    headers = {**AGENT, "Content-Type": "application/json", **(headers or {})}
    if token:
        headers["Authorization"] = f"Bearer {token}"
    data = json.dumps(body).encode() if body is not None else None
    with urllib.request.urlopen(urllib.request.Request(url, data=data, headers=headers, method=method),
                                timeout=30) as answer:
        text = answer.read().decode()
    return json.loads(text) if text.strip() else {}


def trusted() -> str:
    """A token crates.io hands this run for the crates whose trusted
    publisher names this repository, workflow and environment."""
    asking, bearer = os.environ.get("ACTIONS_ID_TOKEN_REQUEST_URL"), os.environ.get("ACTIONS_ID_TOKEN_REQUEST_TOKEN")
    if not asking or not bearer:
        raise Stop("CARGO_REGISTRY_TOKEN is not set, and the job may not ask for an OIDC token (id-token: write)")
    audience = registry().removeprefix("https://").removeprefix("http://")
    proof = asked(f"{asking}&audience={audience}", "GET", token=bearer)["value"]
    try:
        token = asked(f"{registry()}/api/v1/trusted_publishing/tokens", "POST", {"jwt": proof})["token"]
    except urllib.error.HTTPError as error:
        raise Stop(f"crates.io handed no token for this workflow ({error.code}): {error.read().decode()}") from error
    print(f"::add-mask::{token}", flush=True)
    return token


def taken_back(token: str) -> None:
    try:
        asked(f"{registry()}/api/v1/trusted_publishing/tokens", "DELETE", token=token)
    except urllib.error.URLError as error:
        print(f"::warning::crates: the trusted publishing token was not taken back: {error}")


class Token:
    """The token a crate is published with: CARGO_REGISTRY_TOKEN where it is
    set, or one crates.io hands this run, renewed before it runs out."""

    def __init__(self) -> None:
        self.own = os.environ.get("CARGO_REGISTRY_TOKEN", "")
        self.held, self.since = "", 0.0

    def __call__(self) -> str:
        if self.own:
            return self.own
        if not self.held or time.monotonic() - self.since > RENEWED:
            self.close()
            self.held, self.since = trusted(), time.monotonic()
        return self.held

    def close(self) -> None:
        if self.held:
            taken_back(self.held)
        self.held = ""


def licences(command: str, *paths: pathlib.Path) -> None:
    """licences.py's `put` beside a manifest, or its `check` of packed crates."""
    subprocess.run([sys.executable, str(LICENCES), command, *map(str, paths)], check=True)


def plan() -> int:
    for crate, left in everything():
        print(f"{crate.name} {crate.version}" + (f" without {', '.join(left)}" if left else ""))
    return 0


def verify() -> int:
    """Every crate that is published, packed and built from its package
    before crates.io holds any of them: those of a workspace in one call,
    which reads the others from what it packs, and those of the workspaces
    packed before it from their packages."""
    order = everything()
    for crate, _ in order:
        licences("put", crate.manifest.parent)
    packed: list[Crate] = []
    for workspace, crates in packs(order):
        names = [argument for crate in crates for argument in ("-p", crate.name)]
        if cargo("package", *names, "--allow-dirty", *patched(packed), cwd=workspace).returncode != 0:
            raise Stop("a crate cannot be packed or built from its package")
        packed.extend(crates)
    archives = [crate.archive() for crate, _ in order]
    licences("check", *archives)
    print(f"crates: all {len(order)} crates are built from their packages")
    return 0


def packed_as(crate: Crate, left: list[str], sha256: str) -> bool:
    """Whether a version crates.io holds is this crate as it is packed here:
    as its manifest is, or as it is published while crates.io holds none of
    the dev-dependencies `left`."""
    original = crate.manifest.read_text()
    try:
        for manifest in dict.fromkeys((original, without(original, left) if left else original)):
            crate.manifest.write_text(manifest)
            done = cargo("package", "-p", crate.name, "--allow-dirty", "--no-verify", cwd=crate.workspace)
            if done.returncode != 0:
                raise Stop(f"{crate.name} cannot be packed")
            if hashlib.sha256(crate.archive().read_bytes()).hexdigest() == sha256:
                return True
        return False
    finally:
        crate.manifest.write_text(original)


def publish_one(crate: Crate, left: list[str], token: Token, deadline: float) -> None:
    licences("put", crate.manifest.parent)
    held = versions(crate.name)
    if held is not None and crate.version in held:
        if not packed_as(crate, left, held[crate.version]):
            raise Stop(f"crates.io holds another {crate.name} {crate.version} than the one packed here; where no run "
                       "of this release published it, yank it, and find out who did")
        print(f"crates: crates.io holds {crate.name} {crate.version} already")
        return
    original = crate.manifest.read_text()
    # A dev-dependency crates.io holds is kept: it is the name it checks.
    absent = [name for name in left if versions(name) is None]
    try:
        if absent:
            print(f"crates: {crate.name} is published without its dev-dependencies {', '.join(absent)}")
            crate.manifest.write_text(without(original, absent))
        packed = cargo("package", "-p", crate.name, "--allow-dirty", "--no-verify", cwd=crate.workspace)
        if packed.returncode != 0:
            raise Stop(f"{crate.name} cannot be packed")
        licences("check", crate.archive())
        while True:
            done = cargo("publish", "-p", crate.name, "--allow-dirty", "--no-verify", token=token(),
                         cwd=crate.workspace)
            if done.returncode == 0:
                return
            when = again(done.stdout + done.stderr)
            if when is None:
                raise Stop(f"crates.io did not take {crate.name} {crate.version}")
            wait = max(0.0, (when - datetime.now(UTC)).total_seconds()) + 1
            if time.monotonic() + wait > deadline:
                raise Later(f"crates.io takes {crate.name} after {when:%H:%M} UTC, past this run's time")
            print(f"crates: crates.io takes the next crate after {when:%H:%M:%S} UTC; waiting", flush=True)
            time.sleep(wait)
    finally:
        crate.manifest.write_text(original)


def publish() -> int:
    deadline = time.monotonic() + float(os.environ.get("DEADLINE", "330")) * 60
    order = everything()
    token = Token()
    left = ""
    try:
        # A run that may not publish stops before it packs anything.
        token()
        for crate, without_ in order:
            publish_one(crate, without_, token, deadline)
        print(f"crates: crates.io holds all {len(order)} crates")
    except Later as later:
        left = "yes"
        print(f"::notice::crates: {later}; the next job goes on from here")
    finally:
        token.close()
    if path := os.environ.get("GITHUB_OUTPUT"):
        with open(path, "a", encoding="utf-8") as file:
            file.write(f"left={left}\n")
    return 0


def main(arguments: list[str]) -> int:
    commands = {"plan": plan, "verify": verify, "publish": publish}
    if len(arguments) != 1 or arguments[0] not in commands:
        print(__doc__, file=sys.stderr)
        return 2
    try:
        return commands[arguments[0]]()
    except (Stop, subprocess.CalledProcessError) as stop:
        print(f"::error::crates: {stop}")
        return 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
