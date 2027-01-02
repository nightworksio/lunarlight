#!/usr/bin/env python3
"""Publishes TypeScript packages to GitHub Packages as pre-releases from main,
for a project of ours that takes them before a release does
(packages-publish.yml).

    pre_release.py prepare <X.Y.Z-pre.N>   the version written into the
                                           manifest of every package under
                                           packages/ts, and into the VERSION a
                                           source of it states, which the wasm
                                           module is held to, before they are
                                           built
    pre_release.py pack <directory>        each package NAMED and every one
                                           they depend on, packed by pnpm with
                                           its licences, and SHA256SUMS of them
    pre_release.py publish <directory>     each tarball there, held to
                                           SHA256SUMS, published as `next`

They go to npm.pkg.github.com alone, where a version is taken once. It is a
pre-release that sorts before the release's candidates, `-pre` before `-rc`,
and never the latest. A package goes after those it depends on, so what is
there can be installed at any moment. A version that is there already is left
where its digests are the tarball's, and fails the run where they are not
(npm.py's rule for npm).

NODE_AUTH_TOKEN is the token that may write the packages; npm reads it
through a configuration that names it and holds no token, and nothing prints
it. It exits 0 when that is done, 1 saying why it is not, and 2 on a command
it does not know."""
import hashlib
import json
import pathlib
import re
import subprocess
import sys
import tempfile

import npm

REGISTRY = "https://npm.pkg.github.com"
SCOPE = "@nightworksio/lunarlight-"
# What the site's explorer takes.
NAMED = ("glob", "ident", "ip", "locale", "messageformat", "redact", "schedule", "secret", "statement", "units",
         "version", "webauthn", "webhook")
VERSION = re.compile(r"(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)-pre\.([1-9]\d*)", re.ASCII)
SUMS = "SHA256SUMS"
TARBALLS = "*.tgz"


def manifests() -> dict[str, pathlib.Path]:
    """Each package's manifest under packages/ts, by the package's name."""
    found = {}
    for package in npm.shipped():
        manifest = package / "package.json"
        found[json.loads(manifest.read_text())["name"]] = manifest
    return found


def taken() -> list[pathlib.Path]:
    """The directory of each package NAMED and of every one they depend on,
    each after those it depends on."""
    held, placed = manifests(), {}

    def place(name: str) -> None:
        if name in placed:
            return
        if name not in held:
            raise npm.Stop(f"{name} is no package under packages/ts")
        said = json.loads(held[name].read_text())
        needs = [need for table in ("dependencies", "peerDependencies", "optionalDependencies")
                 for need in said.get(table, {})]
        for need in needs:
            if need.startswith(SCOPE):
                place(need)
        placed[name] = held[name].parent

    for name in NAMED:
        place(SCOPE + name)
    return list(placed.values())


def prepare(version: str) -> int:
    if not VERSION.fullmatch(version):
        raise npm.Stop(f"{version} is no version X.Y.Z-pre.N")
    for name, manifest in manifests().items():
        old = json.loads(manifest.read_text())["version"]
        text, times = re.subn(r'(?m)^ {2}"version": "[^"]*"', f'  "version": "{version}"', manifest.read_text())
        if times != 1:
            raise npm.Stop(f"{name} says its version {times} times")
        manifest.write_text(text)
        for source in sorted(manifest.parent.glob("src/**/*.ts")):
            text = source.read_text()
            said = text.replace(f"export const VERSION = '{old}';", f"export const VERSION = '{version}';")
            if said != text:
                source.write_text(said)
    print(f"pre-release: {len(taken())} packages are at {version}")
    return 0


def pack(directory: str) -> int:
    out = pathlib.Path(directory).resolve()
    out.mkdir(parents=True, exist_ok=True)
    lines = []
    for package in taken():
        before = set(out.glob(TARBALLS))
        subprocess.run([sys.executable, str(npm.SCRIPTS / "licences.py"), "put", str(package)], check=True)
        if npm.ran(["pnpm", "pack", "--pack-destination", str(out)], cwd=package).returncode != 0:
            raise npm.Stop(f"{package.name} cannot be packed")
        packed = set(out.glob(TARBALLS)) - before
        if len(packed) != 1:
            raise npm.Stop(f"{package.name} was packed into {len(packed)} tarballs")
        tarball = packed.pop()
        subprocess.run([sys.executable, str(npm.SCRIPTS / "licences.py"), "check", str(tarball)], check=True)
        name, version = npm.described(tarball)
        if not VERSION.fullmatch(version):
            raise npm.Stop(f"{name} is packed at {version}, which is no pre-release")
        lines.append(f"{hashlib.sha256(tarball.read_bytes()).hexdigest()}  {tarball.name}\n")
        print(f"pre-release: {name} {version}, {tarball.stat().st_size} bytes")
    (out / SUMS).write_text("".join(lines))
    return 0


def summed(directory: pathlib.Path) -> list[pathlib.Path]:
    """The tarballs SHA256SUMS names, in its order, each of that sum, where
    it names every one there."""
    found = []
    for line in (directory / SUMS).read_text().splitlines():
        sha256, _, name = line.partition("  ")
        tarball = directory / name
        if pathlib.PurePath(name).name != name or not tarball.is_file() \
                or hashlib.sha256(tarball.read_bytes()).hexdigest() != sha256:
            raise npm.Stop(f"{name} is not the tarball {SUMS} names")
        found.append(tarball)
    if not found or set(found) != set(directory.glob(TARBALLS)):
        raise npm.Stop(f"{directory} holds other tarballs than {SUMS} names")
    return found


def publish(directory: str) -> int:
    tarballs = [(tarball, *npm.described(tarball)) for tarball in summed(pathlib.Path(directory).resolve())]
    for _, name, version in tarballs:
        if not name.startswith(SCOPE) or not VERSION.fullmatch(version):
            raise npm.Stop(f"{name} {version} is no pre-release of a package of ours")
    with tempfile.TemporaryDirectory() as scratch:
        configuration = pathlib.Path(scratch) / "npmrc"
        configuration.write_text(f"{REGISTRY.removeprefix('https:')}/:_authToken=${{NODE_AUTH_TOKEN}}\n"
                                 f"@nightworksio:registry={REGISTRY}/\n")
        variables = {"NPM_CONFIG_USERCONFIG": str(configuration)}
        for tarball, name, version in tarballs:
            if npm.held(tarball, name, version, **variables):
                print(f"pre-release: {name} {version} is there already")
            elif npm.ran(["npm", "publish", str(tarball), "--registry", REGISTRY, "--tag", "next"],
                         **variables).returncode != 0:
                raise npm.Stop(f"GitHub Packages did not take {name} {version}")
    print(f"pre-release: GitHub Packages holds all {len(tarballs)} packages")
    return 0


def main(arguments: list[str]) -> int:
    commands = {"prepare": prepare, "pack": pack, "publish": publish}
    if len(arguments) != 2 or arguments[0] not in commands:
        print(__doc__, file=sys.stderr)
        return 2
    try:
        return commands[arguments[0]](arguments[1])
    except (npm.Stop, OSError, subprocess.CalledProcessError) as stop:
        print(f"::error::pre-release: {stop}")
        return 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
