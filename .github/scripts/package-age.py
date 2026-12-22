#!/usr/bin/env python3
"""No lockfile takes a release in the days it waits, whoever wrote the
change:

  python3 .github/scripts/package-age.py <base> [<head>]

A release waits seven days before it is taken, so one pulled in is one
somebody else has already run (.github/dependabot.yml). Dependabot holds
that for the packages a manifest names and not for what they pull in, and
`cargo update` and its kin hold it for nothing. So this reads every
lockfile of <head>, HEAD where it is not given, against the same file of
<base>, asks the registry when each version the change adds was published,
and fails naming each that is younger, with its age. A change that adds no
version asks nothing.

A young version is allowed where it fixes an advisory: where a version of
the same package in the base lockfile has an advisory the new one has not,
as OSV answers for both, which is the database the ecosystems' own audit
tools read (advisories.sh). It is printed with the advisories it fixes.

Each lockfile is read by its name, as advisories.sh reads them: Cargo.lock,
pnpm-lock.yaml, package-lock.json, composer.lock, uv.lock and go.sum. One
of a kind no reader here knows fails the run, and nothing under vectors/ is
one. Only what a public registry serves is asked for: a crate of the
workspace, a linked or editable package and a path repository have no
release, and their names never leave the machine. A crate from a git
source is deny.toml's to allow. Go's proxy answers with the time of the
version's commit, the nearest it knows to a publication.

A registry that does not answer, or answers what cannot be read, fails the
run and is named: an age nobody could ask is not an age that passed. Each
address is asked once in a run, three times at most where it fails, and
crates.io once a second, as it asks of a client. The requests name this
tool alone.

It exits 1 where a version is too young or could not be asked, and 2 when
it is given what it cannot read."""
import datetime
import fnmatch
import json
import re
import subprocess
import sys
import time
import tomllib
import urllib.parse
import urllib.request

# The days a release waits, .github/dependabot.yml's `default-days`, which
# test_package_age.py holds to it.
DAYS = 7
AGENT = "package-age-check"
TRIES = 3
CRATES_IO = "registry+https://github.com/rust-lang/crates.io-index"
NPM = "https://registry.npmjs.org/"
PYPI = "https://pypi.org/simple"
# What names a lockfile, as advisories.sh lists them, and Go's.
LOCKFILES = ["*.lock", "*-lock.json", "*-lock.yaml", "*.lockb", "go.sum"]
# A line of pnpm-lock.yaml that starts an entry of a section, and a key of
# its `packages`: a name, scoped or not, and a version.
ENTRY = re.compile(r" {2}\S")
PNPM_ENTRY = re.compile(r""" {2}(['"]?)((?:@[^@/'"\s]+/)?[^@/'"\s]+)@(\d[^'"\s:()]*)\1:""")


class Unanswered(Exception):
    """A registry did not say what it was asked."""


def cargo(text: str) -> set[tuple[str, str]]:
    return {(package["name"], package["version"]) for package in tomllib.loads(text).get("package", [])
            if package.get("source") == CRATES_IO}


def pnpm(text: str) -> set[tuple[str, str]]:
    found, inside = set(), False
    for line in text.splitlines():
        if line[:1].strip():
            # A file holds a document for the package manager's own
            # packages and one for the project's, each with its `packages`.
            inside = line == "packages:"
        elif inside and ENTRY.match(line):
            entry = PNPM_ENTRY.fullmatch(line)
            if entry is None:
                raise ValueError(f"{line.strip()!r} is no `<name>@<version>:` of pnpm-lock.yaml's packages")
            found.add((entry.group(2), entry.group(3)))
    return found


def npm(text: str) -> set[tuple[str, str]]:
    found = set()
    for path, package in json.loads(text).get("packages", {}).items():
        if str(package.get("resolved")).startswith(NPM):
            found.add((package.get("name") or path.rpartition("node_modules/")[2], package["version"]))
    return found


def composer(text: str) -> set[tuple[str, str]]:
    lock = json.loads(text)
    return {(package["name"], package["version"])
            for package in [*lock.get("packages", []), *lock.get("packages-dev", [])]
            if (package.get("dist") or {}).get("type") != "path"}


def uv(text: str) -> set[tuple[str, str]]:
    return {(package["name"], package["version"]) for package in tomllib.loads(text).get("package", [])
            if package.get("source", {}).get("registry") == PYPI}


def go(text: str) -> set[tuple[str, str]]:
    found = set()
    for line in filter(None, map(str.split, text.splitlines())):
        if len(line) != 3:
            raise ValueError(f"{' '.join(line)!r} is no `<module> <version> <hash>` of go.sum")
        found.add((line[0], line[1].removesuffix("/go.mod")))
    return found


# A lockfile's reader and the ecosystem OSV knows its packages by, by its
# name.
KINDS = {"Cargo.lock": (cargo, "crates.io"), "pnpm-lock.yaml": (pnpm, "npm"), "package-lock.json": (npm, "npm"),
         "composer.lock": (composer, "Packagist"), "uv.lock": (uv, "PyPI"), "go.sum": (go, "Go")}


def lockfiles(paths: list[str]) -> list[str]:
    """Those of `paths` that are lockfiles, each of a kind read here."""
    found = []
    for path in sorted(paths):
        name = path.rpartition("/")[2]
        if path.startswith("vectors/") or not any(fnmatch.fnmatchcase(name, pattern) for pattern in LOCKFILES):
            continue
        if name not in KINDS:
            raise ValueError(f"no reader here knows {path}; add one to .github/scripts/package-age.py")
        found.append(path)
    return found


def read(path: str, text: str) -> set[tuple[str, str]]:
    """The versions the lockfile at `path` takes from its registry."""
    try:
        return KINDS[path.rpartition("/")[2]][0](text)
    except (AttributeError, KeyError, TypeError, ValueError) as error:
        raise ValueError(f"{path} cannot be read: {error}") from error


def added(path: str, old: str | None, new: str) -> tuple[list[tuple[str, str]], dict[str, list[str]]]:
    """The versions `new` holds and `old` does not, and for each package
    among them the versions `old` held of it. A lockfile with no `old` is a
    new one, and all it holds is added."""
    before = set() if old is None else read(path, old)
    fresh = sorted(read(path, new) - before)
    names = {name for name, _ in fresh}
    return fresh, {name: sorted(version for other, version in before if other == name) for name in sorted(names)}


def moment(text: object) -> datetime.datetime:
    """A registry's time, in UTC where it names no zone."""
    if not isinstance(text, str):
        raise ValueError(f"{text!r} is no time")
    found = datetime.datetime.fromisoformat(text.replace("Z", "+00:00"))
    return found if found.tzinfo else found.replace(tzinfo=datetime.UTC)


def young(published: datetime.datetime, now: datetime.datetime) -> bool:
    return now - published < datetime.timedelta(days=DAYS)


def aged(published: datetime.datetime, now: datetime.datetime) -> str:
    return f"{(now - published) / datetime.timedelta(days=1):.1f} days"


def fetch(url: str, body: dict | None = None) -> object:
    """What `url` answers, as JSON: the one place the network is asked."""
    data = None if body is None else json.dumps(body).encode()
    headers = {"User-Agent": AGENT, "Accept": "application/json", **({} if body is None else
                                                                     {"Content-Type": "application/json"})}
    with urllib.request.urlopen(urllib.request.Request(url, data=data, headers=headers), timeout=30) as answer:
        return json.loads(answer.read())


def member(value: object, key: str) -> object:
    """What a JSON object holds at `key`. An answer is whatever JSON the
    registry sent, so one that is no object is refused here by what it is."""
    if not isinstance(value, dict):
        raise TypeError(f"{value!r} is no object")
    return value[key]


def listed(value: object) -> list:
    """A JSON array, which an answer that is none is refused as."""
    if not isinstance(value, list):
        raise TypeError(f"{value!r} is no array")
    return value


def escaped(module: str) -> str:
    """A module's path as Go's proxy names it: a capital as `!` and its
    small letter."""
    return urllib.parse.quote(re.sub("[A-Z]", lambda letter: "!" + letter.group().lower(), module), safe="/!")


class Registry:
    """The registries, each address asked once."""

    def __init__(self, ask=fetch, wait=time.sleep):
        self.ask, self.wait, self.answers = ask, wait, {}

    def answer(self, url: str, body: dict | None = None) -> object:
        key = (url, json.dumps(body))
        if key not in self.answers:
            for attempt in range(TRIES):
                if url.startswith("https://crates.io/") or attempt:
                    self.wait(1)
                try:
                    self.answers[key] = self.ask(url, body)
                    break
                except (OSError, ValueError) as error:
                    failure = error
            else:
                raise Unanswered(f"{urllib.parse.urlsplit(url).netloc} did not answer {url}: {failure}")
        return self.answers[key]

    def stamp(self, ecosystem: str, name: str, version: str) -> object:
        """What the registry of `ecosystem` says a version was published at."""
        quote = urllib.parse.quote
        match ecosystem:
            case "crates.io":
                crate = self.answer(f"https://crates.io/api/v1/crates/{quote(name, safe='')}/"
                                    f"{quote(version, safe='')}")
                return member(member(crate, "version"), "created_at")
            case "npm":
                return member(member(self.answer(f"{NPM}{quote(name, safe='@')}"), "time"), version)
            case "Packagist":
                found = None
                releases = self.answer(f"https://repo.packagist.org/p2/{quote(name)}.json")
                for release in listed(member(member(releases, "packages"), name)):
                    # A release says only what differs from the one before it.
                    found = release.get("time", found)
                    if release["version"] == version:
                        return found
                raise KeyError(version)
            case "PyPI":
                files = self.answer(f"https://pypi.org/pypi/{quote(name, safe='')}/{quote(version, safe='')}/json")
                return min(file["upload_time_iso_8601"] for file in listed(member(files, "urls")))
            case "Go":
                info = self.answer(f"https://proxy.golang.org/{escaped(name)}/@v/{escaped(version)}.info")
                return member(info, "Time")
        raise KeyError(ecosystem)

    def published(self, ecosystem: str, name: str, version: str) -> datetime.datetime:
        try:
            return moment(self.stamp(ecosystem, name, version))
        except (AttributeError, KeyError, TypeError, ValueError) as error:
            raise Unanswered(f"{ecosystem} names no time {name} {version} was published at: {error!r}") from error

    def advisories(self, ecosystem: str, name: str, version: str) -> set[str]:
        """The advisories OSV holds against a version, every page of them."""
        found, page = set(), None
        while True:
            body = {"version": version, "package": {"name": name, "ecosystem": ecosystem}}
            answer = self.answer("https://api.osv.dev/v1/query", body if page is None else {**body, "page_token": page})
            try:
                found |= {advisory["id"] for advisory in answer.get("vulns", [])}
                page = answer.get("next_page_token")
            except (AttributeError, KeyError, TypeError) as error:
                raise Unanswered(f"OSV's answer for {name} {version} cannot be read: {error!r}") from error
            if not page:
                return found

    def fixed(self, ecosystem: str, name: str, before: list[str], version: str) -> list[str]:
        """The advisories against a version in `before` that `version` is
        free of."""
        if not before:
            return []
        still = self.advisories(ecosystem, name, version)
        return sorted({advisory for old in before for advisory in self.advisories(ecosystem, name, old)} - still)


def checked(path: str, old: str | None, new: str, registry: Registry, now: datetime.datetime) -> tuple[list[str], int]:
    """What is said of the versions a lockfile gains, and how many of them
    fail the run."""
    lines, failed = [], 0
    ecosystem = KINDS[path.rpartition("/")[2]][1]
    fresh, before = added(path, old, new)
    for name, version in fresh:
        try:
            published = registry.published(ecosystem, name, version)
            if not young(published, now):
                continue
            fixes = registry.fixed(ecosystem, name, before[name], version)
        except Unanswered as error:
            lines.append(f"::error file={path}::package-age: {name} {version} could not be asked: {error}")
            failed += 1
            continue
        age = aged(published, now)
        if fixes:
            lines.append(f"package-age: {path}: {name} {version} was published {age} ago, and is taken since it "
                         f"fixes {', '.join(fixes)} of {name} {', '.join(before[name])}")
        else:
            lines.append(f"::error file={path}::package-age: {name} {version} was published {age} ago, and a "
                         f"release waits {DAYS} days")
            failed += 1
    lines.append(f"package-age: {path} gains {len(fresh)} versions, {failed} of which fail")
    return lines, failed


def git(*arguments: str) -> str | None:
    run = subprocess.run(["git", *arguments], capture_output=True, text=True, check=False)
    return run.stdout if run.returncode == 0 else None


def main(argv: list[str], ask=fetch, wait=time.sleep, now: datetime.datetime | None = None, show=git) -> int:
    try:
        if not 1 <= len(argv) <= 2 or not all(argv):
            raise ValueError("usage: package-age.py <base> [<head>]")
        base, head = argv[0], (argv[1:] or ["HEAD"])[0]
        for commit in (base, head):
            if show("cat-file", "-e", f"{commit}^{{commit}}") is None:
                raise ValueError(f"{commit} is no commit of this clone; fetch the whole history")
        registry, failed = Registry(ask, wait), 0
        changed = set(show("diff", "--name-only", "-z", base, head, "--").split("\0"))
        paths = lockfiles(show("ls-tree", "-r", "--name-only", "-z", head).split("\0"))
        for path in paths:
            if path not in changed:
                continue
            lines, more = checked(path, show("show", f"{base}:{path}"), show("show", f"{head}:{path}"), registry,
                                  now or datetime.datetime.now(datetime.UTC))
            print("\n".join(lines))
            failed += more
    except ValueError as error:
        print(f"package-age: {error}", file=sys.stderr)
        return 2
    if not changed.intersection(paths):
        print(f"package-age: no lockfile differs between {base} and {head}")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
