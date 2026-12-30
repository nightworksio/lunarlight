"""Writes a version into every place Lunarlight writes one by hand, and the
lockfiles that record them: python3 .github/scripts/set_version.py <X.Y.Z>
(train.yml's set-version, which the release train runs with VERSION)

The places are those lunarlight-arch's versions rule holds to the root
manifest's, as `lunarlight-arch versions` lists them, so a release writes
exactly what the rule then checks. On each line listed the version it
names is written as the new one, and a line that does not hold the old
version as many times as it is listed stops the script before anything is
written. Then each lockfile that records a version of ours is written
again: every Cargo.lock of ours by `cargo metadata`, the Python
workspace's uv.lock by `uv lock`, and a composer.lock whose composer.json
changed by `composer update --lock`, none of which changes anything else
it locks.

The root manifest's `[workspace.dependencies]` give each crate of ours
that is published the version it is asked for at, which crates.io holds
a path dependency to; cargo refuses a crate whose version is not what it
is asked for, and a release writes each as the new one.

VERSIONS names the command that lists the places, for the tests. It exits
0 when every place and lockfile is written, 1 saying why where one cannot
be, and 2 when the version is no X.Y.Z."""
import os
import pathlib
import re
import shlex
import subprocess
import sys
from collections import Counter

ROOT = pathlib.Path(__file__).resolve().parents[2]
VERSION = re.compile(r"(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)", re.ASCII)
LISTED = "cargo run --quiet --locked -p lunarlight-arch -- versions"
# The projects in examples/ are a project's that builds on the kit, not
# ours, and are released with nothing of ours.
NOT_OURS = ("examples/",)


class Stop(Exception):
    """A place or a lockfile cannot be written."""


def places(listing: str) -> dict[str, Counter]:
    """Each file the listing names, and how many versions each of its
    lines holds, by line and version."""
    found: dict[str, Counter] = {}
    for row in listing.splitlines():
        if not row.strip():
            continue
        parts = row.split("\t")
        if len(parts) != 3 or not parts[1].isdigit():
            raise Stop(f"`{row}` is not a file, a line and a version apart by tabs")
        file, line, version = parts
        found.setdefault(file, Counter())[(int(line), version)] += 1
    return found


def written(text: str, lines: Counter, new: str, file: str) -> str:
    """`text` with each version `lines` names on its line written as `new`."""
    held = text.split("\n")
    for (number, old), times in sorted(lines.items()):
        if not 1 <= number <= len(held):
            raise Stop(f"{file} has no line {number}")
        pattern = re.compile(rf"(?<![\w.]){re.escape(old)}(?![\w.])")
        if len(pattern.findall(held[number - 1])) != times:
            raise Stop(f"{file}:{number} does not say {old} {times} times, as the versions rule read it")
        held[number - 1] = pattern.sub(new, held[number - 1])
    return "\n".join(held)


def asked_for(manifest: str) -> list[tuple[int, str]]:
    """Each line of `[workspace.dependencies]` that names a crate of ours by
    its path and the version it is asked for at, and that version."""
    table, found = "", []
    for number, line in enumerate(manifest.split("\n"), start=1):
        code = line.split("#", 1)[0].strip()
        if code.startswith("["):
            table = code
        elif table == "[workspace.dependencies]" and re.search(r"\bpath\s*=", code):
            if version := re.search(r"\bversion\s*=\s*\"([^\"]+)\"", code):
                found.append((number, version.group(1)))
    return found


def run(command: list[str]) -> None:
    print(f"set-version: {shlex.join(command)}", flush=True)
    done = subprocess.run(command, cwd=ROOT, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, text=True,
                          check=False)
    if done.returncode != 0:
        raise Stop(f"{shlex.join(command)} failed: {done.stderr.strip()}")


def tracked(pattern: str) -> list[str]:
    listed = subprocess.run(["git", "ls-files", "-z", pattern], cwd=ROOT, capture_output=True, text=True,
                            check=True).stdout
    return sorted(path for path in listed.split("\0") if path and not path.startswith(NOT_OURS))


def lock(changed: list[str]) -> None:
    """Each lockfile that records a version of ours, written again."""
    for path in tracked("*Cargo.lock"):
        manifest = str(pathlib.PurePosixPath(path).with_name("Cargo.toml"))
        run(["cargo", "metadata", "--format-version", "1", "--manifest-path", manifest])
    for path in tracked("*uv.lock"):
        run(["uv", "lock", "--directory", str(pathlib.PurePosixPath(path).parent)])
    for path in tracked("*composer.lock"):
        directory = pathlib.PurePosixPath(path).parent
        if str(directory / "composer.json") in changed:
            run(["composer", "update", "--lock", "--no-install", "--no-scripts", "--no-plugins",
                 "--ignore-platform-reqs", "--no-interaction", f"--working-dir={directory}"])


def main(arguments: list[str]) -> int:
    if len(arguments) != 1 or not VERSION.fullmatch(arguments[0]):
        print("usage: set_version.py <X.Y.Z>", file=sys.stderr)
        return 2
    new = arguments[0]
    try:
        listing = subprocess.run(shlex.split(os.environ.get("VERSIONS", LISTED)), cwd=ROOT, capture_output=True,
                                 text=True, check=False)
        if listing.returncode != 0:
            raise Stop(f"the places a version is written could not be listed: {listing.stderr.strip()}")
        found = places(listing.stdout)
        if not found:
            raise Stop("no place a version is written was listed")
        for line, version in asked_for((ROOT / "Cargo.toml").read_text()):
            found.setdefault("Cargo.toml", Counter())[(line, version)] += 1
        texts = {file: written((ROOT / file).read_text(), lines, new, file) for file, lines in found.items()}
        for file, text in texts.items():
            (ROOT / file).write_text(text)
            print(f"set-version: {file} says {new}")
        lock(sorted(texts))
    except Stop as stop:
        print(f"::error::set-version: {stop}")
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
