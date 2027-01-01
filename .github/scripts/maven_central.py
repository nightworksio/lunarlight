#!/usr/bin/env python3
"""Publishes the JVM packages to Maven Central, in the way of its Portal:

    maven_central.py check    holds the repository jvm.sh package writes to what
                              Central asks, and prints what would be published
    maven_central.py bundle   signs each file of it, and packs them all into the
                              one zip the Portal takes
    maven_central.py upload   hands the zip to the Portal, which publishes it once
                              it passed the Portal's own checks, and waits

`check` needs no secret. `bundle` reads MAVEN_SIGNING_KEY, a private key of
OpenPGP in ASCII, and MAVEN_SIGNING_PASSPHRASE; `upload` reads
MAVEN_CENTRAL_USERNAME and MAVEN_CENTRAL_PASSWORD, the two halves of a token of
the Portal's. Each is a step of its own, so neither secret is where the other
is, and Gradle, whose plugins and dependencies run in the build, meets none.

What Central asks: https://central.sonatype.org/publish/requirements/. The
Portal: https://central.sonatype.org/publish/publish-portal-api/. A version
that is published is never replaced nor taken back, so one that is there
already is left, and a release's run can be started again."""
import base64
import hashlib
import json
import os
import pathlib
import re
import subprocess
import sys
import tempfile
import time
import tomllib
import urllib.error
import urllib.parse
import urllib.request
import uuid
import xml.etree.ElementTree as ElementTree
import zipfile
from collections.abc import Callable

import licences

ROOT = pathlib.Path(__file__).resolve().parents[2]
PACKAGES = ROOT / "packages/jvm"
REPOSITORY = PACKAGES / "build/repository"
BUNDLE = ROOT / "target/maven/central-bundle.zip"
GROUP = "io.nightworks.lunarlight"
# What the build has beside the packages, and publishes nowhere.
OWN = {"generator", "vectors"}
# What Gradle writes beside each file, and what Central asks of them.
SUMS = {"md5": True, "sha1": True, "sha256": False, "sha512": False}
KINDS = (".pom", ".module", ".jar", "-sources.jar", "-javadoc.jar")
# What has no classes, and so a POM and Gradle's module alone: the platform,
# which holds every package to one version.
PLATFORMS = {"lunarlight-platform"}
DESCRIBED = (".pom", ".module")
POM = {"m": "http://maven.apache.org/POM/4.0.0"}
ASKED = ("name", "description", "url", "licenses/license/name", "licenses/license/url", "developers/developer/name",
         "developers/developer/url", "scm/connection", "scm/developerConnection", "scm/url")
PORTAL = "https://central.sonatype.com/api/v1/publisher"
CENTRAL = "https://repo1.maven.org/maven2"
EPOCH = (1980, 1, 1, 0, 0, 0)
# How long a deployment is waited for, and how often it is asked after.
PATIENCE, PAUSE = 45 * 60, 15


def version() -> str:
    return tomllib.loads((ROOT / "Cargo.toml").read_text())["workspace"]["package"]["version"]


def artifacts() -> list[str]:
    """Every package the build has, as Maven names it."""
    lines = re.findall(r"(?m)^include (.+)$", (PACKAGES / "settings.gradle").read_text())
    names = {name for line in lines for name in re.findall(r"'([a-z-]+)'", line)}
    return sorted(f"lunarlight-{name}" for name in names - OWN)


def place(artifact: str, at: str) -> pathlib.PurePosixPath:
    """Where a repository holds an artifact's version."""
    return pathlib.PurePosixPath(*GROUP.split("."), artifact, at)


def files(artifact: str, at: str) -> list[str]:
    """Each file of an artifact that is signed, from the top of a repository."""
    kinds = DESCRIBED if artifact in PLATFORMS else KINDS
    return [str(place(artifact, at) / f"{artifact}-{at}{kind}") for kind in kinds]


def described(pom: bytes, artifact: str, at: str, published: list[str]) -> list[str]:
    """What a POM lacks of what Central asks, or says that is not so."""
    read = ElementTree.fromstring(pom)

    def said(path: str, of: ElementTree.Element = read) -> str:
        return (of.findtext("/".join(f"m:{part}" for part in path.split("/")), "", POM) or "").strip()

    wrong = [f"its POM says no {path}" for path in ASKED if not said(path)]
    if (found := (said("groupId"), said("artifactId"), said("version"))) != (GROUP, artifact, at):
        wrong.append(f"its POM is of {':'.join(found)}")
    for needed in read.iterfind("m:dependencies/m:dependency", POM):
        group, name, wanted = said("groupId", needed), said("artifactId", needed), said("version", needed)
        if not wanted or wanted.endswith("-SNAPSHOT"):
            wrong.append(f"it needs {group}:{name} at no release")
        if group == GROUP and (name not in published or wanted != at):
            wrong.append(f"it needs {name} {wanted}, which is not published with it")
    return wrong


def faults(repository: pathlib.Path, at: str, published: list[str]) -> list[str]:
    """Each thing that keeps `repository` from being published at `at`."""
    wrong = []
    if at.endswith("-SNAPSHOT"):
        wrong.append(f"{at} is no release")
    wanted = {path for artifact in published for path in files(artifact, at)}
    held = {path.relative_to(repository).as_posix() for path in repository.rglob("*") if path.is_file()}
    sums = {f"{path}.{kind}" for path in held for kind in SUMS}
    # The list of versions a repository keeps is Central's own to write.
    extra = {path for path in held - wanted - sums if not path.endswith("/maven-metadata.xml")}
    wrong += [f"{path} is missing" for path in sorted(wanted - held)]
    wrong += [f"{path} is no part of a package" for path in sorted(extra)]
    for artifact in published:
        there = [repository / path for path in files(artifact, at) if path in held]
        found = [f"{jar.name} is without {name}" for jar in there if jar.suffix == ".jar" for name in licences.missing(jar)]
        for pom in there:
            if pom.suffix == ".pom":
                found += described(pom.read_bytes(), artifact, at, published)
        wrong += [f"{artifact}: {each}" for each in found]
    return wrong


def signed(repository: pathlib.Path, paths: list[str], key: str, passphrase: str) -> dict[str, bytes]:
    """The signature of each of `paths`, by its path, made and verified in a
    keyring of its own that is gone afterwards. The passphrase goes to gpg by
    its input, and neither is in an argument or in its environment."""
    with tempfile.TemporaryDirectory() as home:
        environment = {"PATH": os.environ["PATH"], "GNUPGHOME": home, "LC_ALL": "C"}

        def gpg(*arguments: str, given: bytes = b"") -> bytes:
            ran = subprocess.run(["gpg", "--batch", "--quiet", "--no-tty", *arguments], input=given, env=environment,
                                 capture_output=True, check=False)
            if ran.returncode:
                raise ValueError(f"gpg {arguments[0]} failed: {ran.stderr.decode(errors='replace').strip()}")
            return ran.stdout

        try:
            gpg("--import", given=key.encode())
            keys = re.findall(r"(?m)^sec:", gpg("--list-secret-keys", "--with-colons").decode())
            if len(keys) != 1:
                raise ValueError(f"MAVEN_SIGNING_KEY holds {len(keys)} private keys, and one signs a release")
            signatures = {}
            for path in paths:
                file = str(repository / path)
                signatures[path] = gpg("--pinentry-mode", "loopback", "--passphrase-fd", "0", "--armor",
                                       "--detach-sign", "--output", "-", file, given=f"{passphrase}\n".encode())
                gpg("--verify", "-", file, given=signatures[path])
        finally:
            subprocess.run(["gpgconf", "--kill", "gpg-agent"], env=environment, check=False)
    return signatures


def packed(repository: pathlib.Path, signatures: dict[str, bytes]) -> dict[str, bytes]:
    """Every file of the bundle, by its path: each file that is signed, its
    signature and its sums, of the file as it is."""
    entries = {}
    for path, signature in signatures.items():
        text = (repository / path).read_bytes()
        entries |= {path: text, f"{path}.asc": signature}
        entries |= {f"{path}.{kind}": hashlib.new(kind, text, usedforsecurity=False).hexdigest().encode()
                    for kind in SUMS}
    return entries


def write(entries: dict[str, bytes], into: pathlib.Path) -> None:
    into.parent.mkdir(parents=True, exist_ok=True)
    with zipfile.ZipFile(into, "w", zipfile.ZIP_DEFLATED) as bundle:
        for path in sorted(entries):
            bundle.writestr(zipfile.ZipInfo(path, EPOCH), entries[path], zipfile.ZIP_DEFLATED)


class Stays(urllib.request.HTTPRedirectHandler):
    """Follows nothing: the token is the Portal's, and goes to no other host."""

    def redirect_request(self, *_):
        return None


def asked(method: str, address: str, headers: dict[str, str], body: bytes | None = None) -> tuple[int, bytes]:
    """What `address` answers, a refusal too."""
    request = urllib.request.Request(address, data=body, headers=headers, method=method)
    try:
        with urllib.request.build_opener(Stays).open(request, timeout=300) as answer:
            return answer.status, answer.read()
    except urllib.error.HTTPError as refusal:
        return refusal.code, refusal.read()


# What the Portal's refusal of a month's limit would name; Sonatype documents
# the limits and not the words.
LIMITED = re.compile(r"limit|quota|threshold|grace period", re.I)


def refused(at: str, why: str, status: int = 0) -> ValueError:
    """A bundle the Portal did not take, and how to go on: the bundle is
    published whole or not at all, and last, so nothing else waits for it."""
    limited = status in (402, 429) or LIMITED.search(why) is not None
    said = ("Maven Central's monthly publishing limit is met, by what it says: "
            "https://central.sonatype.com shows the usage, under Publishing, Usage Center" if limited
            else "Maven Central did not take the packages")
    return ValueError(
        f"{said}\n{why}\nNothing of {at} is on Maven Central, and every other registry keeps what it took. To go on "
        f"for Maven alone, press \"Re-run failed jobs\" on this run, or, once it is thirty days old, start "
        f"release.yml at v{at} with `tag` v{at} and `registries` maven"
        + (", when the month is over or Sonatype raised the limit" if limited else ""))


def deployed(deployment: str, authorized: dict[str, str], ask: Callable) -> dict | None:
    """What the Portal says of `deployment`, or None where it is to be asked
    again; what it will not answer later either raises."""
    query = urllib.parse.urlencode({"id": deployment})
    try:
        status, answer = ask("POST", f"{PORTAL}/status?{query}", authorized)
    except OSError as broken:
        print(f"maven: the Portal did not answer, and is asked again: {broken}", flush=True)
        return None
    if status >= 500 or status == 429:
        return None
    if status != 200:
        raise ValueError(f"the Portal answered {status} about deployment {deployment}")
    return json.loads(answer)


def upload(bundle: bytes, at: str, token: str, ask: Callable = asked, clock: Callable = time.monotonic,
           sleep: Callable = time.sleep) -> str:
    """Hands `bundle` to the Portal and waits until it is published. The
    answer says how it ended; a bundle that is refused raises."""
    authorized = {"Authorization": f"Bearer {token}"}
    mark = uuid.uuid4().hex
    form = (f'--{mark}\r\nContent-Disposition: form-data; name="bundle"; filename="{BUNDLE.name}"\r\n'
            "Content-Type: application/octet-stream\r\n\r\n").encode() + bundle + f"\r\n--{mark}--\r\n".encode()
    query = urllib.parse.urlencode({"name": f"lunarlight-{at}", "publishingType": "AUTOMATIC"})
    status, answer = ask("POST", f"{PORTAL}/upload?{query}",
                         {**authorized, "Content-Type": f"multipart/form-data; boundary={mark}"}, form)
    if status != 201:
        raise refused(at, f"the Portal answered {status} to the bundle: {answer.decode(errors='replace')[:2000]}",
                      status)
    deployment = answer.decode().strip()
    print(f"maven: the Portal holds the bundle as deployment {deployment}", flush=True)
    until, state = clock() + PATIENCE, "PENDING"
    while clock() < until:
        sleep(PAUSE)
        if (said := deployed(deployment, authorized, ask)) is None:
            continue
        if said["deploymentState"] != state:
            state = said["deploymentState"]
            print(f"maven: {state}", flush=True)
        if state == "FAILED":
            raise refused(at, f"the Portal refused deployment {deployment}: "
                              f"{json.dumps(said.get('errors'), indent=2)}")
        if state == "PUBLISHED":
            return f"{at} is published"
    if state == "PUBLISHING":
        # It passed every check, and nothing takes it back from there.
        return f"{at} passed the Portal's checks, and is on its way to Maven Central"
    raise ValueError(f"deployment {deployment} was {state} after {PATIENCE // 60} minutes; the Portal's page of "
                     "deployments says why")


def there(at: str, published: list[str], ask: Callable = asked) -> bool:
    """Whether Maven Central serves this version. The packages are published
    together or not at all, so one says it for every one."""
    status, _ = ask("HEAD", f"{CENTRAL}/{files(published[0], at)[0]}", {})
    if status not in (200, 404):
        raise ValueError(f"Maven Central answered {status} when asked for {published[0]} {at}")
    return status == 200


def others(at: str, published: list[str], ask: Callable = asked) -> list[str]:
    """Each file of the version Maven Central serves of other bytes than the
    build's, or without the sum it serves beside every file."""
    wrong = []
    for path in (path for artifact in published for path in files(artifact, at)):
        status, answer = ask("GET", f"{CENTRAL}/{path}.sha1", {})
        own = hashlib.sha1((REPOSITORY / path).read_bytes(), usedforsecurity=False).hexdigest()
        if status != 200 or answer.decode(errors="replace").split()[:1] != [own]:
            wrong.append(path)
    return wrong


def secret(name: str) -> str:
    if not (value := os.environ.get(name, "")):
        raise ValueError(f"{name} is not set")
    return value


def check(at: str, published: list[str]) -> None:
    if wrong := faults(REPOSITORY, at, published):
        raise ValueError("\n".join(["Maven Central would not take these:", *wrong]))
    print(f"maven: would publish {len(published)} packages at {at}, each with its signature:")
    for artifact in published:
        print(f"{GROUP}:{artifact}:{at}")
        for path in files(artifact, at):
            print(f"{(REPOSITORY / path).stat().st_size:>10}  {path}")


def main(arguments: list[str]) -> int:
    at, published = version(), artifacts()
    try:
        match arguments:
            case ["check"]:
                check(at, published)
            case ["bundle"]:
                check(at, published)
                paths = [path for artifact in published for path in files(artifact, at)]
                signatures = signed(REPOSITORY, paths, secret("MAVEN_SIGNING_KEY"), secret("MAVEN_SIGNING_PASSPHRASE"))
                write(packed(REPOSITORY, signatures), BUNDLE)
                print(f"maven: {len(paths)} files are signed, in a bundle of {BUNDLE.stat().st_size} bytes")
            case ["upload"]:
                pair = f"{secret('MAVEN_CENTRAL_USERNAME')}:{secret('MAVEN_CENTRAL_PASSWORD')}"
                if there(at, published):
                    if wrong := others(at, published):
                        raise ValueError("\n".join([
                            f"Maven Central holds another {at} than this build's; where no run of this release "
                            "published it, find out who did:", *wrong]))
                    print(f"maven: Maven Central holds {at} already")
                else:
                    print(f"maven: {upload(BUNDLE.read_bytes(), at, base64.b64encode(pair.encode()).decode())}")
            case _:
                print(__doc__, file=sys.stderr)
                return 2
    except (OSError, ValueError) as wrong:
        # The run's own page names the first line, and the log every one.
        print(f"::error::maven: {str(wrong).partition(chr(10))[0]}")
        print(f"maven: {wrong}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
