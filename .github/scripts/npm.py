#!/usr/bin/env python3
"""Packs the TypeScript packages and stages them on npm, each version once,
for the owner to approve (release.yml's npm-package and npm-publish).

    npm.py pack <directory>      each package under packages/ts that is not
                                 private, built already, packed by pnpm into
                                 the directory with both licences and
                                 NOTICE.md, and held to them
    npm.py publish <directory>   each tarball there whose version npm does
                                 not hold, staged with provenance

pnpm packs a package, as it writes each `workspace:` range as the version
it names, which npm does not.

A version is staged, `npm stage publish`, and is on npm only once the owner
approves it with a second factor, which no run can: neither a token nor a
workflow of this repository puts a version on npm by itself. npm takes a
version once and never again, and its dist-tag is settled when it is staged:
`latest` for a release, `next` for a pre-release, which npm asks to be named.

npm takes a run by trusted publishing: npm proves to it which workflow of
which repository it is, through the run's OIDC token, for a package whose
trusted publisher names this repository, release.yml and the environment
npm. npm sets a trusted publisher only on a package it holds, so the first
version of each is staged by NPM_TOKEN, a token that may only stage, where it
is set, which npm reads through a configuration that names it and holds no
token. Staging needs npm 11.15.0 or later, which the script holds to. No
token is printed.

A version npm holds or has staged is left as it is, so the job is run again
where it stopped, but only where npm says the digests of this very tarball.
One of other bytes, or of none npm tells, was put there by something other
than this release: the run stops there and says not to approve it. What is
staged is asked of npm with NPM_TOKEN alone, as a run's OIDC token may not
ask: without one, a version staged already is one npm refuses, and is named
with what else it refused once every other package is staged. Each tarball's
integrity is printed, for the owner to hold what waits on npmjs.com to.

It exits 0 when every package is held or staged at its version, 1 saying
why where one is not, and 2 on a command it does not know."""
import base64
import hashlib
import json
import os
import pathlib
import re
import subprocess
import sys
import tarfile
import tempfile
import time

ROOT = pathlib.Path(__file__).resolve().parents[2]
SCRIPTS = pathlib.Path(__file__).resolve().parent
PACKAGES = ROOT / "packages/ts"
# The module, which the release's wasm job packs (bindings/wasm/npm.sh).
MODULE = ROOT / "bindings/wasm/npm"
# The first npm that stages a version.
OLDEST = (11, 15, 0)
# A package's name as npm takes a new one, with its scope or none, and a
# version as semver writes one.
NAME = re.compile(r"(?:@[a-z0-9~][a-z0-9._~-]*/)?[a-z0-9~][a-z0-9._~-]*")
VERSION = re.compile(r"\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?(?:\+[0-9A-Za-z.-]+)?")
# How often, and how many seconds apart, a publish npm refused for its rate
# is tried; NPM_WAIT names another wait, for the tests.
TRIES, APART = 5, float(os.environ.get("NPM_WAIT", "60"))


class Stop(Exception):
    """A package cannot be packed or published."""


def shipped() -> list[pathlib.Path]:
    """Each package's directory under packages/ts that is not private."""
    found = []
    for manifest in sorted(PACKAGES.glob("*/package.json")):
        if not json.loads(manifest.read_text()).get("private", False):
            found.append(manifest.parent)
    return found


def names() -> list[str]:
    """Each package a release puts on npm, by its name."""
    return [json.loads((package / "package.json").read_text())["name"] for package in [*shipped(), MODULE]]


def ran(command: list[str], cwd: pathlib.Path = ROOT, **variables: str) -> subprocess.CompletedProcess:
    print(f"npm: {' '.join(command)}", flush=True)
    done = subprocess.run(command, cwd=cwd, env={**os.environ, **variables}, capture_output=True, text=True,
                          check=False)
    sys.stdout.write(done.stdout)
    sys.stderr.write(done.stderr)
    return done


def pack(out: pathlib.Path) -> int:
    out.mkdir(parents=True, exist_ok=True)
    packages = shipped()
    for package in packages:
        subprocess.run([sys.executable, str(SCRIPTS / "licences.py"), "put", str(package)], check=True)
        if ran(["pnpm", "pack", "--pack-destination", str(out)], cwd=package).returncode != 0:
            raise Stop(f"{package.name} cannot be packed")
    tarballs = sorted(out.glob("*.tgz"))
    if len(tarballs) != len(packages):
        raise Stop(f"{len(packages)} packages were packed into {len(tarballs)} tarballs")
    subprocess.run([sys.executable, str(SCRIPTS / "licences.py"), "check", *map(str, tarballs)], check=True)
    print(f"npm: packed {len(tarballs)} packages")
    return 0


def described(tarball: pathlib.Path) -> tuple[str, str]:
    """The name and version a packed package says."""
    with tarfile.open(tarball, "r:gz") as opened:
        manifest = opened.extractfile("package/package.json")
        if manifest is None:
            raise Stop(f"{tarball.name} holds no package/package.json")
        said = json.load(manifest)
    name, version = said.get("name"), said.get("version")
    # Both are given to npm as one argument, so a tarball that says what no
    # package is named, or no version, could have npm read an option.
    if not isinstance(name, str) or not NAME.fullmatch(name):
        raise Stop(f"{tarball.name} names no package npm would take: {name!r}")
    if not isinstance(version, str) or not VERSION.fullmatch(version):
        raise Stop(f"{tarball.name} says no version npm would take: {version!r}")
    return name, version


def digests(tarball: pathlib.Path) -> dict[str, str]:
    """A tarball's digests as npm says them."""
    text = tarball.read_bytes()
    return {"integrity": "sha512-" + base64.b64encode(hashlib.sha512(text).digest()).decode(),
            "shasum": hashlib.sha1(text, usedforsecurity=False).hexdigest()}


def same(said: dict, tarball: pathlib.Path) -> bool:
    """Whether npm tells a digest of what it has, and each is the tarball's."""
    told = {name: said[name] for name in ("integrity", "shasum") if said.get(name)}
    return bool(told) and told.items() <= digests(tarball).items()


def held(tarball: pathlib.Path, name: str, version: str, **variables: str) -> bool:
    """Whether the registry holds this very tarball at the version; another
    there stops the run."""
    done = ran(["npm", "view", f"{name}@{version}", "version", "dist.integrity", "dist.shasum", "--json"], **variables)
    if done.returncode != 0:
        if "E404" in done.stderr:
            return False
        raise Stop(f"npm did not say whether it holds {name} {version}")
    try:
        said = json.loads(done.stdout) if done.stdout.strip() else {}
    except json.JSONDecodeError as error:
        raise Stop(f"npm did not say whether it holds {name} {version}") from error
    if not isinstance(said, dict) or said.get("version") != version:
        return False
    if not same({key.removeprefix("dist."): value for key, value in said.items()}, tarball):
        raise Stop(f"npm holds another {name} {version} than this release's, which this release did not publish; "
                   "find out who did before anything else is published")
    return True


def staged(tarball: pathlib.Path, name: str, version: str, token: dict[str, str]) -> bool:
    """Whether npm says this very tarball waits for the owner already. Where
    it answers nothing that is taken for no: staging it again is then
    refused, and said."""
    if not token["NODE_AUTH_TOKEN"]:
        return False
    done = ran(["npm", "stage", "list", name, "--json"], **token)
    try:
        listed = json.loads(done.stdout) if done.returncode == 0 and done.stdout.strip() else []
    except json.JSONDecodeError:
        return False
    found = [each for each in (listed if isinstance(listed, list) else [listed])
             if isinstance(each, dict) and each.get("version") == version]
    if not all(same(each, tarball) for each in found):
        raise Stop(f"do not approve {name} {version}: what is staged on npm is not this release's tarball, or npm "
                   "tells no digest of it, so whoever staged it is not this run; reject it, and find out who did")
    return bool(found)


def staging(tarball: pathlib.Path, name: str, version: str, token: dict[str, str]) -> bool:
    """Whether npm staged the version, tried again where it asks to wait."""
    tag = "next" if "-" in version.partition("+")[0] else "latest"
    for tried in range(1, TRIES + 1):
        done = ran(["npm", "stage", "publish", str(tarball), "--provenance", "--access", "public", "--tag", tag],
                   **token)
        if done.returncode == 0:
            return True
        if "E429" not in done.stderr or tried == TRIES:
            return False
        print(f"npm: npm asks to wait before {name}; trying again in {APART} seconds", flush=True)
        time.sleep(APART)
    return False


def recent_enough() -> None:
    said = subprocess.run(["npm", "--version"], capture_output=True, text=True, check=False).stdout.strip()
    found = re.fullmatch(r"(\d+)\.(\d+)\.(\d+)", said)
    if not found or tuple(map(int, found.groups())) < OLDEST:
        raise Stop(f"npm {said or 'that is none'} cannot stage a version, which "
                   f"{'.'.join(map(str, OLDEST))} can")


def publish(directory: pathlib.Path) -> int:
    recent_enough()
    tarballs = sorted(directory.glob("*.tgz"))
    if not tarballs:
        raise Stop(f"{directory} holds no package")
    # Each is read before the first is staged.
    packages = [(tarball, described(tarball)) for tarball in tarballs]
    with tempfile.TemporaryDirectory() as scratch:
        # npm reads the token from the variable this names, where the run
        # gives one; the file holds its name alone.
        configuration = pathlib.Path(scratch) / "npmrc"
        configuration.write_text("//registry.npmjs.org/:_authToken=${NODE_AUTH_TOKEN}\n")
        token = {"NODE_AUTH_TOKEN": os.environ.get("NPM_TOKEN", ""), "NPM_CONFIG_USERCONFIG": str(configuration)}
        waiting, refused = 0, []
        for tarball, (name, version) in packages:
            print(f"npm: {name} {version} is {digests(tarball)['integrity']}")
            if held(tarball, name, version):
                print(f"npm: npm holds {name} {version} already")
            elif staged(tarball, name, version, token) or staging(tarball, name, version, token):
                waiting += 1
            else:
                refused.append(f"{name} {version}")
    if waiting:
        print(f"::notice::npm: {waiting} of {len(packages)} packages are staged; the owner approves them on npmjs.com")
    if refused:
        raise Stop(f"npm did not stage {', '.join(refused)}; where one is staged already, approve it only where its "
                   "integrity on npmjs.com is the one printed here, and run this again for the rest")
    print(f"npm: npm holds or has staged all {len(packages)} packages")
    return 0


def main(arguments: list[str]) -> int:
    commands = {"pack": pack, "publish": publish}
    if len(arguments) != 2 or arguments[0] not in commands:
        print(__doc__, file=sys.stderr)
        return 2
    try:
        return commands[arguments[0]](pathlib.Path(arguments[1]))
    except (Stop, subprocess.CalledProcessError) as stop:
        print(f"::error::npm: {stop}")
        return 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
