"""Names every hand pin with a newer release. Dependabot moves none of them:
the tools .github/tools.json pins for install-tool.sh, the nightly toolchain it
pins for nightly.sh, the tools a workflow downloads by a `<NAME>_VERSION` of its own, the images a workflow pins by digest, and the
data a crate is built from: IANA's registries, the Unicode CLDR, the
Unicode Character Database and a file of another project's repository, each
named on the first lines of the file made from it. A release counts once it
is a week old, the cooldown dependabot.yml gives every ecosystem. A
registry has no releases, only the date of its last change, which counts at
once, and so does the day a file of a repository was last changed. A file
read at a version of Unicode is held to the version the script beside it
reads at, and a later Unicode is a notice that fails nothing. A nightly comes
out every day, so the one pinned is behind once it is six weeks old, the time
between two releases of Rust, and the one named in its place is a week old and
has Miri. It exits 1
while any pin is behind."""
import datetime
import json
import os
import pathlib
import re
import subprocess
import sys
import tomllib
import urllib.parse
from typing import Callable, NamedTuple

ROOT = pathlib.Path(__file__).resolve().parents[2]
NUMBER = r"(\d+(?:\.\d+)+)"
# What a tag says the version is: numbers, one of them alone, and the letter
# a project re-releases a version under (binaryen's `version_134.a`).
TAGGED = r"(\d+(?:\.\d+)*(?:\.[a-z])?)"
VERSIONED = re.compile(r'^\s*(\w+)_VERSION: "([^"]+)"', re.M)
DIGESTED = re.compile(r"([\w./-]+(?::[\w.-]+)?)@(sha256:[0-9a-f]{64})")
COOLDOWN_SECONDS = 7 * 24 * 60 * 60
NIGHTLY = re.compile(r"nightly-(\d{4}-\d{2}-\d{2})")
NIGHTLY_KEPT = datetime.timedelta(weeks=6)
# The days a nightly is looked for in, newest first, each so many days ago.
NIGHTLY_DAYS = range(7, 28)
# What a day's nightly holds. A day with no nightly has no such file.
CHANNEL = "https://static.rust-lang.org/dist/{}/channel-rust-nightly.toml"
# Where Miri runs: CI's runners, and a developer's Mac.
MIRI_ON = ("x86_64-unknown-linux-gnu", "aarch64-apple-darwin")
CLDR = "unicode-org/cldr-json"
# What a data file's first lines are: each registry it was made from, by the
# name IANA gives it, and that registry's date, a registry to a line, or a
# file of SOURCES by its name here and the day it was last changed; the
# release of CLDR; or what the file holds and the version of Unicode it was
# read at, `idna unicode 16.0.0`.
REGISTERED = re.compile(r"([a-z0-9]+(?:-[a-z0-9]+)*) (\d{4}-\d{2}-\d{2})")
RELEASED = re.compile(r"cldr[ ;](\d+(?:\.\d+)*)")
UNICODE = re.compile(r"[a-z0-9]+(?:-[a-z0-9]+)* unicode (\d+\.\d+\.\d+)")
# A file made from nothing outside the repository: the words its crate's own
# script holds, which no release of anything is newer than. Its first line
# says what it holds and that it is written by hand, `address hand-written`,
# so that a file is passed over because it says so and never by its name.
HAND_WRITTEN = re.compile(r"[a-z0-9]+(?:-[a-z0-9]+)* hand-written")
IANA = "https://www.iana.org/assignments/{0}/{0}"
# The Unicode Character Database's latest release names its version in the
# ReadMe of its directory, as `version 18.0.0 of the`.
UCD = "https://www.unicode.org/Public/UCD/latest/ReadMe.txt"
UCD_VERSION = re.compile(r"version (\d+\.\d+\.\d+) of the")
# The script that writes a directory's data files, and the line of it that
# names the version of Unicode it reads every file at.
GENERATOR = "regenerate.py"
READ_AT = re.compile(r'^UNICODE = "(\d+\.\d+\.\d+)"$', re.M)


class Registry(NamedTuple):
    """Where a registry's current date is read: the file IANA publishes it
    as, and what in that file is the date."""
    url: str
    dated: re.Pattern


# The language subtag registry is a text file whose first line is its
# File-Date. The others are XML, whose first `updated` is the registry's
# own, the date the crates' regenerate.py scripts write.
FILE_DATE = re.compile(r"\AFile-Date: (\d{4}-\d{2}-\d{2})\s")
UPDATED = re.compile(r"<updated>(\d{4}-\d{2}-\d{2})</updated>")
REGISTRIES = {
    "language-subtag-registry": Registry(IANA.format("language-subtag-registry"), FILE_DATE),
    "iana-ipv4-special-registry": Registry(IANA.format("iana-ipv4-special-registry") + ".xml", UPDATED),
    "iana-ipv6-special-registry": Registry(IANA.format("iana-ipv6-special-registry") + ".xml", UPDATED),
    "special-use-domain-names": Registry(IANA.format("special-use-domain-names") + ".xml", UPDATED),
}


class Source(NamedTuple):
    """A file of a repository on GitHub that a table is written from, by hand
    or by the script beside it: the repository, and the file's path on its
    default branch."""
    repository: str
    path: str


# A file has no release of its own: a release of its project that leaves it
# alone changes nothing a table holds, so it is dated by the last commit that
# changed it.
SOURCES = {
    # Taken from publicsuffix.org, which serves the file this repository holds.
    "public-suffix-list": Source("publicsuffix/list", "public_suffix_list.dat"),
    "laravel-message-selector": Source("laravel/framework",
                                       "src/Illuminate/Translation/MessageSelector.php"),
}


class Pin(NamedTuple):
    name: str
    version: str
    repository: str
    shape: str


def released(name: str, url: str, variable: str) -> tuple[str, str]:
    """The repository a download is released from, and the shape of that
    repository's tags, `{}` standing for the version. A tool released
    anywhere but GitHub has no releases to list here, and is refused rather
    than passed over."""
    parsed = urllib.parse.urlparse(url)
    if parsed.netloc != "github.com":
        raise ValueError(f"{name} is released from {parsed.netloc}, which pins.py cannot ask")
    parts = parsed.path.split("/")
    return "/".join(parts[1:3]), urllib.parse.unquote(parts[5]).replace(variable, "{}")


def tools(manifest: dict) -> list[Pin]:
    """Each tool the manifest pins, with its version, and a release two
    tools are installed from once, under the first of them."""
    pins: dict[tuple[str, str], Pin] = {}
    for name, pin in manifest["tools"].items():
        repository, shape = released(name, pin["url"], "{version}")
        pins.setdefault((repository, shape), Pin(name, pin["version"], repository, shape))
    return list(pins.values())


def downloads(workflow: str) -> list[Pin]:
    """Each tool a workflow downloads itself: a `<NAME>_VERSION` it sets, and
    the URL that names it. A version no URL of the workflow names cannot be
    asked about, and is refused rather than passed over."""
    pins = []
    for name, version in VERSIONED.findall(workflow):
        variable = "${" + name + "_VERSION}"
        url = re.search(r'"(https://[^"\s]*' + re.escape(variable) + r'[^"\s]*)"', workflow)
        if not url:
            raise ValueError(f"{name}_VERSION is in no URL, so pins.py cannot tell what it pins")
        pins.append(Pin(name.lower(), version, *released(name, url.group(1), variable)))
    return pins


def images(texts: list[str]) -> set[tuple[str, str]]:
    """Every image pinned by digest, with the digest."""
    return {match.groups() for text in texts for match in DIGESTED.finditer(text)}


class Data(NamedTuple):
    """A data file, what it was made from (a registry of REGISTRIES, a file
    of SOURCES, `cldr` or `unicode`), and the date or the release its first
    lines name."""
    path: str
    source: str
    version: str


def data(root: pathlib.Path) -> list[Data]:
    """Every file of a crate's `data/` that holds data, with what its first
    lines say it was made from: a line for each registry, or one for CLDR or
    for Unicode. A file whose first line says it is written by hand is made
    from nothing, and is pinned to nothing.
    A file is read whether or not anything here knows its name. One whose
    first line names neither, or that names what neither REGISTRIES nor
    SOURCES holds, is refused rather than passed over: its age could not be
    told. The
    scripts that write the files, and the words beside them, hold no data."""
    return [item
            for path in sorted(root.glob("crates/*/data/*.txt")) if not path.name.startswith("LICENSE")
            for item in made_from(path, path.relative_to(root).as_posix())]


def made_from(path: pathlib.Path, name: str) -> list[Data]:
    """What the first lines of the data file at `path`, `name` from the
    repository's root, say it was made from: CLDR or Unicode on the first
    line, or a line for each registry, and nothing where the first line
    says the file is written by hand."""
    named = []
    with path.open() as file:
        line = file.readline().rstrip("\n")
        if HAND_WRITTEN.fullmatch(line):
            return []
        if match := RELEASED.fullmatch(line):
            return [Data(name, "cldr", match.group(1))]
        if match := UNICODE.fullmatch(line):
            return [Data(name, "unicode", match.group(1))]
        while match := REGISTERED.fullmatch(line):
            named.append(match.groups())
            line = file.readline().rstrip("\n")
    if not named:
        raise ValueError(f"{name} begins with neither a registry and its date, `cldr` nor `unicode`,"
                         " so pins.py cannot tell its age, and does not say it is `hand-written`")
    for registry, _ in named:
        if registry not in REGISTRIES and registry not in SOURCES:
            raise ValueError(f"{name} is of {registry}, whose date pins.py does not know where to read")
    return [Data(name, registry, date) for registry, date in named]


def dated(name: str, text: str) -> str:
    """The date the registry `name` was last changed, from `text`, the file
    REGISTRIES reads it from."""
    match = REGISTRIES[name].dated.search(text)
    if not match:
        raise ValueError(f"{name} does not say its date where pins.py reads it")
    return match.group(1)


def changed(source: Source) -> list[str]:
    """What asks GitHub for the last commit of the default branch that
    changed the file, and takes the day it was committed."""
    query = urllib.parse.urlencode({"path": source.path, "per_page": 1})
    return ["gh", "api", f"repos/{source.repository}/commits?{query}",
            "--jq", ".[0].commit.committer.date[:10]"]


def day(name: str, text: str) -> str:
    """The day the file `name` of SOURCES was last changed, from `text`, what
    GitHub answered."""
    match = re.fullmatch(r"(\d{4}-\d{2}-\d{2})\s*", text)
    if not match:
        raise ValueError(f"GitHub does not say when {name} was last changed")
    return match.group(1)


def generator(path: str) -> str:
    """The script beside the data file at `path`, from the repository's
    root."""
    return path.rpartition("/")[0] + "/" + GENERATOR


def read_at(root: pathlib.Path, found: list[Data]) -> dict[str, str]:
    """The version of Unicode each script that writes a file of `found` reads
    at, by the script's path from `root`. A file of Unicode with no script
    beside it, or a script that names no version, is refused rather than
    passed over: nothing would say what the file is held to."""
    versions = {}
    for item in found:
        if item.source != "unicode":
            continue
        script = root / generator(item.path)
        match = READ_AT.search(script.read_text()) if script.is_file() else None
        if not match:
            raise ValueError(f"{item.path} is of Unicode, and no {GENERATOR} beside it says"
                             ' `UNICODE = "…"`, so pins.py cannot tell what it is held to')
        versions[generator(item.path)] = match.group(1)
    return versions


def stale(found: list[Data], dates: dict[str, str], releases: list[str],
          unicode: dict[str, str]) -> list[str]:
    """Each data file made from an older registry than the one of its date in
    `dates`, from an older CLDR than the newest of `releases`, or read at
    another Unicode than the script beside it reads at, which `unicode` has
    by the script's path. A file names CLDR by as many numbers as it
    chooses, and a release is newer where it is greater in those: a file
    that says 49 is current under 49.1.

    A file of Unicode is not held to the latest Unicode. A newer one changes
    what every language answers, so moving to it is a change of its own,
    made with the vectors and each language's copies, and no run is red
    until it is made."""
    plain = [tag for tag in releases if re.fullmatch(NUMBER, tag)]
    newest = max(plain, key=numbers, default=None)
    lines = []
    for item in found:
        if item.source == "unicode":
            held_to = unicode[generator(item.path)]
            if held_to != item.version:
                lines.append(f"{item.path} is of Unicode {item.version},"
                             f" which {generator(item.path)} reads at {held_to}")
        elif item.source != "cldr":
            # ISO dates sort as text.
            if dates[item.source] > item.version:
                lines.append(f"{item.path} is of {item.source} of {item.version},"
                             f" which has changed on {dates[item.source]}")
        elif newest and numbers(newest)[:len(numbers(item.version))] > numbers(item.version):
            lines.append(f"{item.path} is of CLDR {item.version}, which has {newest}")
    return lines


def published(unicode: dict[str, str], latest: str) -> list[str]:
    """Each script of `unicode` that reads at an older Unicode than `latest`,
    the one published. It is something to know and nothing is behind: the
    script moves when the answers of every language move with it."""
    return [f"{script} reads Unicode {version}, and {latest} is published"
            for script, version in sorted(unicode.items()) if numbers(latest) > numbers(version)]


def latest_unicode(text: str) -> str:
    """The version of Unicode the ReadMe of the latest UCD, `text`, names."""
    match = UCD_VERSION.search(text)
    if not match:
        raise ValueError("the latest UCD's ReadMe does not say its version where pins.py reads it")
    return match.group(1)


def numbers(version: str) -> tuple[int, ...]:
    """A version as numbers to compare. A re-release's letter counts from 1,
    so `134.a` is newer than `134` and older than `135`."""
    return tuple(int(part) if part.isdigit() else ord(part) - ord("a") + 1 for part in version.split("."))


def newer(pin: Pin, tags: list[str]) -> str | None:
    """The newest version among `tags` of the pin's shape, where it is newer."""
    shaped = re.compile(re.escape(pin.shape).replace(re.escape("{}"), TAGGED))
    versions = [match.group(1) for tag in tags if (match := shaped.fullmatch(tag))]
    newest = max(versions, key=numbers, default=pin.version)
    return newest if numbers(newest) > numbers(pin.version) else None


def with_miri(channel: str) -> bool:
    """Whether the nightly whose channel file is `channel` has Miri wherever
    it is run (MIRI_ON). A nightly comes out without it where it broke."""
    targets = tomllib.loads(channel)["pkg"].get("miri-preview", {}).get("target", {})
    return all(targets.get(target, {}).get("available") is True for target in MIRI_ON)


def aged(manifest: dict, today: datetime.date, has_miri: Callable[[str], bool]) -> list[str]:
    """The nightly toolchain the manifest pins, where it is older than
    NIGHTLY_KEPT, and the newest `has_miri` says to move to. A pin that is no
    nightly of a day is refused rather than passed over."""
    pinned = manifest["toolchains"]["nightly"]["version"]
    match = NIGHTLY.fullmatch(pinned)
    if not match:
        raise ValueError(f"the nightly toolchain is pinned as {pinned}, whose age pins.py cannot tell")
    age = today - datetime.date.fromisoformat(match.group(1))
    if age <= NIGHTLY_KEPT:
        return []
    days = ((today - datetime.timedelta(days=back)).isoformat() for back in NIGHTLY_DAYS)
    newest = next((day for day in days if has_miri(day)), None)
    said = f"nightly-{newest} has Miri" if newest else "no nightly of the last weeks has Miri"
    return [f"{pinned} is {age.days} days old, and {said}"]


def nightly_has_miri(day: str) -> bool:
    """Whether there is a nightly of `day`, and it has Miri."""
    # The status is asked for and not told by curl's exit code, which is not
    # the same for a 404 in every version of it.
    channel, _, status = fetched(CHANNEL.format(day),
                                 "--write-out", "\n%{http_code}").rpartition("\n")
    if status == "404":
        return False
    if status != "200":
        raise ValueError(f"the nightly of {day} was answered with {status}")
    return with_miri(channel)


def run(*command: str) -> str:
    return subprocess.run(command, check=True, capture_output=True, text=True).stdout


def fetched(url: str, *options: str) -> str:
    """What `url` answers, over https alone, wherever it leads."""
    return run("curl", "-sSL", "--proto", "=https", "--tlsv1.2", "--retry", "3", *options, url)


def releases(repository: str) -> list[str]:
    """The tags of a repository's releases that are a week old."""
    return run("gh", "api", f"repos/{repository}/releases?per_page=100", "--jq",
               ".[] | select(.draft or .prerelease | not)"
               f" | select((.published_at | fromdateiso8601) < now - {COOLDOWN_SECONDS})"
               " | .tag_name").split()


def behind() -> tuple[list[str], list[str]]:
    """Each pin that is behind, and each notice that fails nothing."""
    found = []
    workflows = [path.read_text() for path in sorted((ROOT / ".github/workflows").glob("*.yml"))]
    manifest = json.loads((ROOT / ".github/tools.json").read_text())
    found += aged(manifest, datetime.datetime.now(datetime.UTC).date(), nightly_has_miri)
    pinned = tools(manifest)
    for workflow in workflows:
        pinned += downloads(workflow)
    for pin in pinned:
        if version := newer(pin, releases(pin.repository)):
            found.append(f"{pin.name} {pin.version} has {version}")
    for image, digest in sorted(images(workflows)):
        current = run("docker", "buildx", "imagetools", "inspect", image,
                      "--format", "{{json .Manifest.Digest}}").strip().strip('"')
        if current != digest:
            found.append(f"{image} {digest} has {current}")
    held = data(ROOT)
    dates = {name: dated(name, fetched(REGISTRIES[name].url, "--fail"))
             for name in sorted({item.source for item in held} & set(REGISTRIES))}
    dates |= {name: day(name, run(*changed(SOURCES[name])))
              for name in sorted({item.source for item in held} & set(SOURCES))}
    unicode = read_at(ROOT, held)
    notices = []
    if unicode:
        latest = latest_unicode(fetched(UCD, "--fail"))
        notices = published(unicode, latest)
    return found + stale(held, dates, releases(CLDR), unicode), notices


def report(lines: list[str], notices: list[str], annotated: bool) -> tuple[str, int]:
    """What a run prints and exits with: each notice, as an annotation of
    the run where `annotated`, then each pin that is behind. Only a pin
    that is behind fails it."""
    start = "::notice::" if annotated else "notice: "
    said = [start + notice for notice in notices]
    said += lines or ["Every hand pin is current."]
    return "\n".join(said), 1 if lines else 0


if __name__ == "__main__":
    text, status = report(*behind(), os.environ.get("GITHUB_ACTIONS") == "true")
    print(text)
    sys.exit(status)
