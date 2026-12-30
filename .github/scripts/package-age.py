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
as OSV answers for both. Of a Composer package Packagist is asked beside
it, since `composer audit` (advisories.sh) reads Packagist's advisories,
which hold one from the hour its maintainer publishes it, and OSV only once
GitHub has reviewed it: a fix the audit asks for would be refused here until
then. A version is printed with the advisories it fixes.

A fix waits for nothing, and neither does the version it cannot do
without. Of a Cargo.lock and a pnpm-lock.yaml, whose graph says what each
version resolves to, a young version is allowed too where a version taken
for its fix resolves to it, the fix's registry requires its package within a
range the version is in, and no version of the base lockfile and none old
enough is in that range: the newest the fix allows is not taken where an
older one would do. A requirement that cannot be read, an optional peer and
a development dependency take nothing through. What a version so taken
resolves to is asked the same, and each is printed with the fix it serves.

Each lockfile is read by its name, as advisories.sh reads them: Cargo.lock,
pnpm-lock.yaml, package-lock.json, composer.lock, uv.lock, go.sum and
Gradle's verification-metadata.xml, which lists every file a build may take.
One of a kind no reader here knows fails the run, and nothing under vectors/
is one. Only what a public registry serves is asked for: a crate of the
workspace, a linked or editable package and a path repository have no
release, and their names never leave the machine. A crate from a git
source is deny.toml's to allow. Go's proxy answers with the time of the
version's commit, the nearest it knows to a publication. Maven Central
answers no time of its own in JSON, so deps.dev is asked, which reads it.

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
import operator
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
# A version as npm and Cargo write one, and a part of one a range names,
# where x, X and * are any.
SEMVER = re.compile(r"v?(\d+)\.(\d+)\.(\d+)(-[0-9A-Za-z.-]+)?(?:\+[0-9A-Za-z.-]+)?")
PART = r"(\d+|[xX*])"
PARTIAL = re.compile(rf"v?{PART}(?:\.{PART})?(?:\.{PART})?")
COMPARATOR = re.compile(r"(<=|>=|<|>|=|\^|~>?)?(.*)")
# What names a lockfile, as advisories.sh lists them, Go's and Gradle's.
LOCKFILES = ["*.lock", "*-lock.json", "*-lock.yaml", "*.lockb", "go.sum", "verification-metadata.xml"]
# A line of pnpm-lock.yaml that starts an entry of a section, and a key of
# its `packages`: a name, scoped or not, and a version.
ENTRY = re.compile(r" {2}\S")
PNPM_ENTRY = re.compile(r""" {2}(['"]?)((?:@[^@/'"\s]+/)?[^@/'"\s]+)@(\d[^'"\s:()]*)\1:""")
# A version as Composer writes one, and a term of the versions an advisory of
# Packagist's affects: a bound, or the two ends of a range.
VERSION = r"v?(\d+(?:\.\d+){0,3})(?:[-.]?(dev|alpha|a|beta|b|rc|patch|pl|p)[-.]?(\d*))?"
RELEASE = re.compile(VERSION + r"(?:\+\S*)?", re.IGNORECASE)
TERM = re.compile(rf"(?:(?P<low>{VERSION})\s+-\s+(?P<high>{VERSION})|(?P<sign>[<>]=?|==?)?\s*(?P<bound>{VERSION}))"
                  r"(?:\s*,\s*|\s+|$)", re.IGNORECASE)
# What comes before a release and after it, in Composer's order.
RANKS = {"dev": -4, "alpha": -3, "a": -3, "beta": -2, "b": -2, "rc": -1, None: 0, "patch": 1, "pl": 1, "p": 1}
SIGNS = {"<": operator.lt, "<=": operator.le, ">": operator.gt, ">=": operator.ge, "=": operator.eq, "==": operator.eq}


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


def gradle(text: str) -> set[tuple[str, str]]:
    """Each component a jar is listed of. One listed for its metadata alone,
    a parent of another's, runs nothing."""
    if "<verification-metadata" not in text:
        raise ValueError("it is no verification metadata")
    components = re.findall(r'(?s)<component group="([^"]+)" name="([^"]+)" version="([^"]+)">(.*?)</component>', text)
    return {(f"{group}:{name}", version) for group, name, version, files in components if '.jar">' in files}


# A lockfile's reader and the ecosystem OSV knows its packages by, by its
# name.
KINDS = {"Cargo.lock": (cargo, "crates.io"), "pnpm-lock.yaml": (pnpm, "npm"), "package-lock.json": (npm, "npm"),
         "composer.lock": (composer, "Packagist"), "uv.lock": (uv, "PyPI"), "go.sum": (go, "Go"),
         "verification-metadata.xml": (gradle, "Maven")}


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


Version = tuple[int, int, int]


def semver(version: str) -> Version | None:
    """A version as one that compares, or None where it is a prerelease,
    which no range here holds, as npm and Cargo take none a range does not
    name."""
    found = SEMVER.fullmatch(version)
    if found is None:
        raise ValueError(f"{version!r} is no version")
    return None if found.group(4) else (int(found.group(1)), int(found.group(2)), int(found.group(3)))


def partial(text: str) -> list[int]:
    """The numbers a partial version of a range gives, up to its first
    wildcard."""
    found = PARTIAL.fullmatch(text)
    if found is None:
        raise ValueError(f"{text!r} is no version of a range")
    parts = found.groups()
    given = []
    for part in parts:
        if part is None or not part.isdigit():
            break
        given.append(int(part))
    if any(part is not None and part.isdigit() for part in parts[len(given):]):
        raise ValueError(f"{text!r} names a number after a wildcard")
    return given


def past(given: list[int]) -> Version:
    """The first version past a partial one of one or two numbers, which `=`
    and `~` read as all it holds."""
    return (given[0] + 1, 0, 0) if len(given) == 1 else (given[0], given[1] + 1, 0)


def caret(given: list[int]) -> Version:
    """The first version `^` leaves out: past the first number that is not
    0, or the last given."""
    if given[0] or len(given) == 1:
        return given[0] + 1, 0, 0
    if given[1] or len(given) == 2:
        return 0, given[1] + 1, 0
    return 0, 0, given[2] + 1


def span(kind: str, text: str) -> list[tuple[str, Version]]:
    """The bounds of one comparator: `^`, `~` or `=` with the partial
    version `text`, or `<`, `<=`, `>` or `>=` with it."""
    given = partial(text)
    if not given:
        if kind in (">", "<"):
            raise ValueError(f"no version is {'past' if kind == '>' else 'below'} {text!r}")
        return []
    low = (*given, *[0] * (3 - len(given)))
    whole = len(given) == 3
    match kind:
        case "=":
            return [(">=", low), ("<=", low)] if whole else [(">=", low), ("<", past(given))]
        case "^":
            return [(">=", low), ("<", caret(given))]
        case "~":
            return [(">=", low), ("<", past(given[:2]))]
        case ">=":
            return [(">=", low)]
        case ">":
            return [(">", low)] if whole else [(">=", past(given))]
        case "<":
            return [("<", low)]
        case "<=":
            return [("<=", low)] if whole else [("<", past(given))]
    raise ValueError(f"{kind!r} is no comparator")


def ranges(ecosystem: str, requirement: str) -> list[list[tuple[str, Version]]]:
    """A requirement as the sets of bounds a version is within all of one
    of: npm's `||`, its hyphen and its comparators apart by spaces, of which
    a bare one is `=`, and Cargo's, apart by commas, of which a bare one is
    `^`. Of anything else, a tag, a URL or a path, it is refused."""
    if ecosystem == "npm":
        sets, bare = [part.strip() for part in requirement.split("||")], "="
    elif ecosystem == "crates.io":
        sets, bare = [requirement.replace(",", " ").strip()], "^"
    else:
        raise ValueError(f"no range of {ecosystem} is read here")
    found = []
    for text in sets:
        text = re.sub(r"(<=|>=|<|>|=|\^|~>?)\s+", r"\1", text)
        hyphen = re.fullmatch(r"(\S+)\s+-\s+(\S+)", text) if ecosystem == "npm" else None
        if hyphen:
            found.append(span(">=", hyphen.group(1)) + span("<=", hyphen.group(2)))
            continue
        bounds = []
        for comparator in text.split() or ["*"]:
            sign, version = COMPARATOR.fullmatch(comparator).groups()
            bounds += span({None: bare, "~>": "~"}.get(sign, sign), version)
        found.append(bounds)
    return found


def within(version: str, ecosystem: str, requirements: list[str]) -> bool:
    """Whether `version` is in every one of `requirements`."""
    held = semver(version)
    return held is not None and all(
        any(all(SIGNS[sign](held, bound) for sign, bound in bounds) for bounds in ranges(ecosystem, requirement))
        for requirement in requirements)


def release(version: str, open_ended: bool = False) -> tuple[list[int], int, int]:
    """A version as one that compares in Composer's order. A bound that is
    `open_ended`, `<` or `>=`, and names no stability is the first of its
    versions, the `-dev` before them all, as Composer reads one: the beta of
    3.0 is not below 3.0."""
    found = RELEASE.fullmatch(version)
    if found is None:
        raise ValueError(f"{version!r} is no version of numbers")
    numbers, stability, count = found.groups()
    if stability is None and open_ended:
        stability = "dev"
    parts = [int(part) for part in numbers.split(".")]
    return parts + [0] * (4 - len(parts)), RANKS[stability and stability.lower()], int(count or 0)


def terms(constraint: str) -> list[tuple[str, str]]:
    """The bounds a version is within all of to be in `constraint`, each a
    sign and a version."""
    found, at = [], 0
    while at < len(constraint):
        term = TERM.match(constraint, at)
        if term is None:
            raise ValueError(f"{constraint!r} is no range of versions")
        if term["low"] is None:
            found.append((term["sign"] or "=", term["bound"]))
        elif term["high"].count(".") < 2:
            # Composer reads the end `2.1` as all of 2.1, and no advisory
            # seen is written so.
            raise ValueError(f"{constraint!r} ends at no one version")
        else:
            found += [(">=", term["low"]), ("<=", term["high"])]
        at = term.end()
    if not found:
        raise ValueError("a range of no versions")
    return found


def affected(version: str, constraint: str) -> bool:
    """Whether `version` is one of those `constraint` names, the ranges of
    Packagist's `affectedVersions`, any of which holds it."""
    ranges = [terms(part.strip()) for part in re.split(r"\|\|?", constraint)]
    return any(all(SIGNS[sign](release(version), release(bound, sign in ("<", ">="))) for sign, bound in bounds)
               for bounds in ranges)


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
            case "Maven":
                found = self.answer(f"https://api.deps.dev/v3/systems/maven/packages/{quote(name, safe='')}/versions/"
                                    f"{quote(version, safe='')}")
                return member(found, "publishedAt")
        raise KeyError(ecosystem)

    def published(self, ecosystem: str, name: str, version: str) -> datetime.datetime:
        try:
            return moment(self.stamp(ecosystem, name, version))
        except (AttributeError, KeyError, TypeError, ValueError) as error:
            raise Unanswered(f"{ecosystem} names no time {name} {version} was published at: {error!r}") from error

    def advisories(self, ecosystem: str, name: str, version: str) -> set[str]:
        """The advisories held against a version, by OSV and, for a package
        of Packagist's, by Packagist too."""
        found = self.osv(ecosystem, name, version)
        return found | self.packagist(name, version) if ecosystem == "Packagist" else found

    def packagist(self, name: str, version: str) -> set[str]:
        """The advisories Packagist holds against a version, each by every id
        its sources give it, so that one OSV holds too is the same one."""
        answer = self.answer("https://packagist.org/api/security-advisories/?packages%5B%5D="
                             f"{urllib.parse.quote(name)}")
        try:
            held = member(answer, "advisories")
            # Where it holds none it answers an empty array, not an object.
            of_package = [] if held == [] else listed(member(held, name))
            return {member(source, "remoteId") for advisory in of_package
                    if affected(version, member(advisory, "affectedVersions"))
                    for source in listed(member(advisory, "sources"))}
        except (KeyError, TypeError, ValueError) as error:
            raise Unanswered(f"Packagist's advisories for {name} {version} cannot be read: {error!r}") from error

    def osv(self, ecosystem: str, name: str, version: str) -> set[str]:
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

    def requirement(self, ecosystem: str, name: str, version: str, key: str) -> list[tuple[str, str]]:
        """What a version requires under the name `key`, by its registry,
        each the package and the range it is to be within: `key` itself but
        where an npm alias names another. None where it does not require it:
        a development dependency, and a peer it marks optional, are no
        requirement."""
        quote = urllib.parse.quote
        try:
            match ecosystem:
                case "npm":
                    manifest = member(member(self.answer(f"{NPM}{quote(name, safe='@')}"), "versions"), version)
                    meta = member({"peerDependenciesMeta": {}, **manifest}, "peerDependenciesMeta")
                    optional = {peer for peer, said in meta.items() if isinstance(said, dict) and said.get("optional")}
                    found = []
                    for part in ("dependencies", "optionalDependencies", "peerDependencies"):
                        held = member({part: {}, **manifest}, part)
                        if key in held and not (part == "peerDependencies" and key in optional):
                            found.append(aliased(key, held[key]))
                    return found
                case "crates.io":
                    listing = self.answer(f"https://crates.io/api/v1/crates/{quote(name, safe='')}/"
                                          f"{quote(version, safe='')}/dependencies")
                    return [(key, member(needed, "req")) for needed in listed(member(listing, "dependencies"))
                            if member(needed, "crate_id") == key and member(needed, "kind") != "dev"]
            raise KeyError(ecosystem)
        except (AttributeError, KeyError, TypeError, ValueError) as error:
            raise Unanswered(f"{ecosystem} names nothing {name} {version} requires of {key}: {error!r}") from error

    def releases(self, ecosystem: str, name: str) -> dict[str, datetime.datetime]:
        """Every release of a package the registry serves, with when it was
        published. A yanked crate is none."""
        quote = urllib.parse.quote
        try:
            match ecosystem:
                case "npm":
                    times = member(self.answer(f"{NPM}{quote(name, safe='@')}"), "time")
                    return {version: moment(at) for version, at in times.items()
                            if version not in ("created", "modified")}
                case "crates.io":
                    crate = self.answer(f"https://crates.io/api/v1/crates/{quote(name, safe='')}")
                    return {member(release, "num"): moment(member(release, "created_at"))
                            for release in listed(member(crate, "versions")) if not member(release, "yanked")}
            raise KeyError(ecosystem)
        except (AttributeError, KeyError, TypeError, ValueError) as error:
            raise Unanswered(f"{ecosystem} lists no releases of {name}: {error!r}") from error


def aliased(key: str, requirement: object) -> tuple[str, str]:
    """The package and the range of npm's `npm:<name>@<range>`, by which a
    package is installed under another's name, any range where it names
    none; or `key` and the requirement itself."""
    if not isinstance(requirement, str):
        raise TypeError(f"{requirement!r} is no requirement")
    if not requirement.startswith("npm:"):
        return key, requirement
    at = requirement.find("@", 5)
    return (requirement[4:at], requirement[at + 1:]) if at > 0 else (requirement[4:], "*")


Edge = tuple[str, str, str]


def cargo_graph(text: str) -> dict[tuple[str, str], set[Edge]]:
    """What each package of a Cargo.lock resolves to: the name it is
    required by, the package and its version. A dependency is named with
    its version where the lockfile holds more than one of its name."""
    packages = tomllib.loads(text).get("package", [])
    versions: dict[str, list[str]] = {}
    for package in packages:
        versions.setdefault(package["name"], []).append(package["version"])
    graph = {}
    for package in packages:
        edges = set()
        for entry in package.get("dependencies", []):
            name, _, rest = entry.partition(" ")
            version = rest.partition(" ")[0]
            if not version:
                if len(versions.get(name, [])) != 1:
                    raise ValueError(f"{entry!r} is no package the lockfile holds one of")
                version = versions[name][0]
            edges.add((name, name, version))
        graph[package["name"], package["version"]] = edges
    return graph


def pnpm_part(text: str) -> tuple[str, str]:
    """A name and its version, of `<name>@<version>` with what pnpm adds
    after it of the peers it was resolved with."""
    name, at, version = text.strip().strip("'\"").partition("(")[0].rpartition("@")
    if not at or not name or not version[:1].isdigit():
        raise ValueError(f"{text.strip()!r} is no `<name>@<version>` of pnpm-lock.yaml")
    return name, version


def pnpm_graph(text: str) -> dict[tuple[str, str], set[Edge]]:
    """What each package of a pnpm-lock.yaml's snapshots resolves to, a
    peer it was resolved with too, each under the name it is required by:
    an alias's is its own, and its value the package it is."""
    graph: dict[tuple[str, str], set[Edge]] = {}
    inside, current, taking = False, None, False
    for line in text.splitlines():
        if line[:1].strip():
            inside, current = line == "snapshots:", None
        elif not inside or not line.strip():
            continue
        elif ENTRY.match(line):
            current = pnpm_part(line.rstrip().removesuffix(":"))
            graph.setdefault(current, set())
        elif re.match(r" {4}\S", line):
            taking = line.strip() in ("dependencies:", "optionalDependencies:")
        elif taking and current is not None and re.match(r" {6}\S", line):
            key, _, value = line.strip().partition(": ")
            key, value = key.strip("'\""), value.strip().strip("'\"")
            if value[:1].isdigit():
                graph[current].add((key, key, value.partition("(")[0]))
            elif "@" in value[1:] and not value.startswith(("link:", "file:")):
                graph[current].add((key, *pnpm_part(value)))
    return graph


GRAPHS = {"Cargo.lock": cargo_graph, "pnpm-lock.yaml": pnpm_graph}


def wanting(registry: Registry, ecosystem: str, fix: tuple[str, str], edge: Edge, before: list[str],
            now: datetime.datetime) -> str | None:
    """Why the young version a fix resolves to is not taken with it, or
    None where the fix cannot do without it."""
    key, name, version = edge
    required = registry.requirement(ecosystem, *fix, key)
    if not required:
        return f"{fix[0]} {fix[1]} does not require it"
    # The lockfile may resolve a name to a package other than the one the
    # fix requires under it, and that one is no fix's.
    if any(target != name for target, _ in required):
        return f"{fix[0]} {fix[1]} requires another package as {key}, not {name}"
    requirements = [requirement for _, requirement in required]
    said = " and ".join(requirements)
    try:
        if not within(version, ecosystem, requirements):
            return f"it is not within {said}, which {fix[0]} {fix[1]} requires"
        if any(within(old, ecosystem, requirements) for old in before):
            return f"{name} {', '.join(before)} of the base is within {said} already"
        for other, published in sorted(registry.releases(ecosystem, name).items()):
            try:
                if other != version and not young(published, now) and within(other, ecosystem, requirements):
                    return f"{name} {other}, old enough, is within {said}"
            except ValueError:
                continue
    except ValueError as error:
        return f"{said}, which {fix[0]} {fix[1]} requires, cannot be read: {error}"
    return None


def aged_versions(path: str, ecosystem: str, fresh: list[tuple[str, str]], before: dict[str, list[str]],
                  registry: Registry, now: datetime.datetime) -> tuple[list[str], dict, dict]:
    """Each young version a lockfile gains, by what is said of it: a fix, or
    the age that holds it; and the errors of those that could not be asked."""
    errors, fixing, waiting = [], {}, {}
    for name, version in fresh:
        try:
            published = registry.published(ecosystem, name, version)
            if not young(published, now):
                continue
            fixes = registry.fixed(ecosystem, name, before[name], version)
        except Unanswered as error:
            errors.append(f"::error file={path}::package-age: {name} {version} could not be asked: {error}")
            continue
        age = aged(published, now)
        if fixes:
            fixing[name, version] = (f"package-age: {path}: {name} {version} was published {age} ago, and is taken "
                                     f"since it fixes {', '.join(fixes)} of {name} {', '.join(before[name])}")
        else:
            waiting[name, version] = age
    return errors, fixing, waiting


def taken_with(path: str, ecosystem: str, graph: dict, before: dict[str, list[str]], registry: Registry,
               now: datetime.datetime, fixing: dict, waiting: dict) -> dict:
    """Moves from `waiting` to `fixing` what a fix resolves to and cannot do
    without, and what that resolves to and cannot do without, and says why
    each of the others the fixes resolve to is left waiting."""
    why, asked = {}, list(fixing)
    while asked and waiting:
        fix = asked.pop(0)
        for edge in sorted(graph.get(fix, ())):
            held = edge[1], edge[2]
            if held not in waiting:
                continue
            try:
                reason = wanting(registry, ecosystem, fix, edge, before[held[0]], now)
            except Unanswered as error:
                reason = f"what {fix[0]} {fix[1]} requires of it could not be asked: {error}"
            if reason is not None:
                why.setdefault(held, reason)
                continue
            age = waiting.pop(held)
            why.pop(held, None)
            fixing[held] = (f"package-age: {path}: {held[0]} {held[1]} was published {age} ago, and is taken "
                            f"since {fix[0]} {fix[1]}, which is taken for a fix, cannot do without it")
            asked.append(held)
    return why


def checked(path: str, old: str | None, new: str, registry: Registry, now: datetime.datetime) -> tuple[list[str], int]:
    """What is said of the versions a lockfile gains, and how many of them
    fail the run."""
    kind = path.rpartition("/")[2]
    ecosystem = KINDS[kind][1]
    fresh, before = added(path, old, new)
    lines, fixing, waiting = aged_versions(path, ecosystem, fresh, before, registry, now)
    failed, why = len(lines), {}
    if fixing and waiting and kind in GRAPHS:
        try:
            graph = GRAPHS[kind](new)
        except (AttributeError, KeyError, TypeError, ValueError) as error:
            raise ValueError(f"{path} cannot be read: {error}") from error
        why = taken_with(path, ecosystem, graph, before, registry, now, fixing, waiting)
    for held in fresh:
        if held in fixing:
            lines.append(fixing[held])
        elif held in waiting:
            reason = f"; no fix takes it, since {why[held]}" if held in why else ""
            lines.append(f"::error file={path}::package-age: {held[0]} {held[1]} was published {waiting[held]} ago, "
                         f"and a release waits {DAYS} days{reason}")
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
