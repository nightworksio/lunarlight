#!/usr/bin/env python3
"""Packs the TypeScript packages and publishes them to npm, each once
(release.yml's npm-package and npm-publish).

    npm.py pack <directory>      each package under packages/ts that is not
                                 private, built already, packed by pnpm into
                                 the directory with both licences and
                                 NOTICE.md, and held to them
    npm.py publish <directory>   each tarball there whose version npm does
                                 not hold, published with provenance

pnpm packs a package, as it writes each `workspace:` range as the version
it names, which npm does not. A version npm holds is left as it is, so the
job is run again where it stopped; npm takes a version once and never
again.

npm takes a run by trusted publishing: npm proves to it which workflow of
which repository it is, through the run's OIDC token, for a package whose
trusted publisher names this repository, release.yml and the environment
npm. npm sets a trusted publisher only on a package it holds, so the first
version of each is published by NPM_TOKEN, where it is set, which npm reads
through a configuration that names it and holds no token. That needs npm
11.5.1 or later, which the script holds to. No token is printed.

It exits 0 when every package is held at its version, 1 saying why where
one is not, and 2 on a command it does not know."""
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
# The first npm that publishes by trusted publishing.
OLDEST = (11, 5, 1)
# How often, and how many seconds apart, a publish npm refused for its rate
# is tried; NPM_WAIT names another wait, for the tests.
# A package's name as npm takes a new one, with its scope or none, and a
# version as semver writes one.
NAME = re.compile(r"(?:@[a-z0-9~][a-z0-9._~-]*/)?[a-z0-9~][a-z0-9._~-]*")
VERSION = re.compile(r"\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?(?:\+[0-9A-Za-z.-]+)?")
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


def held(name: str, version: str) -> bool:
    done = ran(["npm", "view", f"{name}@{version}", "version"])
    if done.returncode == 0:
        return done.stdout.strip() == version
    if "E404" in done.stderr:
        return False
    raise Stop(f"npm did not say whether it holds {name} {version}")


def recent_enough() -> None:
    said = subprocess.run(["npm", "--version"], capture_output=True, text=True, check=False).stdout.strip()
    found = re.fullmatch(r"(\d+)\.(\d+)\.(\d+)", said)
    if not found or tuple(map(int, found.groups())) < OLDEST:
        raise Stop(f"npm {said or 'that is none'} cannot publish by trusted publishing, which "
                   f"{'.'.join(map(str, OLDEST))} can")


def publish(directory: pathlib.Path) -> int:
    recent_enough()
    tarballs = sorted(directory.glob("*.tgz"))
    if not tarballs:
        raise Stop(f"{directory} holds no package")
    with tempfile.TemporaryDirectory() as scratch:
        # npm reads the token from the variable this names, where the run
        # gives one; the file holds its name alone.
        configuration = pathlib.Path(scratch) / "npmrc"
        configuration.write_text("//registry.npmjs.org/:_authToken=${NODE_AUTH_TOKEN}\n")
        token = {"NODE_AUTH_TOKEN": os.environ.get("NPM_TOKEN", ""), "NPM_CONFIG_USERCONFIG": str(configuration)}
        for tarball in tarballs:
            name, version = described(tarball)
            if held(name, version):
                print(f"npm: npm holds {name} {version} already")
                continue
            for tried in range(1, TRIES + 1):
                done = ran(["npm", "publish", str(tarball), "--provenance", "--access", "public"], **token)
                if done.returncode == 0:
                    break
                if "E429" not in done.stderr or tried == TRIES:
                    raise Stop(f"npm did not take {name} {version}")
                print(f"npm: npm asks to wait before {name}; trying again in {APART} seconds", flush=True)
                time.sleep(APART)
    print(f"npm: npm holds all {len(tarballs)} packages")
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
