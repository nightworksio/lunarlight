"""Names every hand pin with a newer release. Dependabot moves none of them:
the tools install-tool.sh installs, the tools a workflow downloads by a
`<NAME>_VERSION` of its own, the images a workflow pins by digest, and the
data a crate is built from: the IANA language subtag registry and the
Unicode CLDR, each named on the first line of the file made from it. A
release counts once it is a week old, the cooldown dependabot.yml gives
every ecosystem. The registry has no releases, only the date of its last
change, which counts at once. It exits 1 while any pin is behind."""
import pathlib
import re
import subprocess
import sys
import urllib.parse
from typing import NamedTuple

ROOT = pathlib.Path(__file__).resolve().parents[2]
NUMBER = r"(\d+(?:\.\d+)+)"
# What a tag says the version is: numbers, one of them alone, and the letter
# a project re-releases a version under (binaryen's `version_134.a`).
TAGGED = r"(\d+(?:\.\d+)*(?:\.[a-z])?)"
VERSIONED = re.compile(r'^\s*(\w+)_VERSION: "([^"]+)"', re.M)
DIGESTED = re.compile(r"([\w./-]+(?::[\w.-]+)?)@(sha256:[0-9a-f]{64})")
COOLDOWN_SECONDS = 7 * 24 * 60 * 60
REGISTRY = "https://www.iana.org/assignments/language-subtag-registry/language-subtag-registry"
CLDR = "unicode-org/cldr-json"
# What a data file's first line is: the date of the registry it was made
# from, or the release of CLDR.
DATED = re.compile(r"date (\d{4}-\d{2}-\d{2})")
RELEASED = re.compile(r"cldr[ ;](\d+(?:\.\d+)*)")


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


def tools(script: str) -> list[Pin]:
    """Each tool install-tool.sh pins, with its version."""
    pins: dict[tuple[str, str], Pin] = {}
    for block in re.finditer(r"^ {2}([\w| -]+)\)\n(.*?)\n {4};;", script, re.M | re.S):
        version = re.search(r'version="([^"]+)"', block.group(2))
        url = re.search(r'url="([^"]+)"', block.group(2))
        if not (version and url):
            continue
        name = block.group(1).split("|")[0].strip()
        repository, shape = released(name, url.group(1), "${version}")
        pins.setdefault((repository, shape), Pin(name, version.group(1), repository, shape))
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
    """A data file, what it was made from (`registry` or `cldr`), and the
    date or the release its first line names."""
    path: str
    source: str
    version: str


def data(root: pathlib.Path) -> list[Data]:
    """Every file of a crate's `data/` that holds data, with what its first
    line says it was made from. A file is read whether or not anything here
    knows its name, and one whose first line names neither source is refused
    rather than passed over: its age could not be told. The scripts that
    write the files, and the words beside them, hold no data."""
    found = []
    for path in sorted(root.glob("crates/*/data/*.txt")):
        if path.name == "LICENSE.txt":
            continue
        with path.open() as file:
            first = file.readline().rstrip("\n")
        name = path.relative_to(root).as_posix()
        if match := DATED.fullmatch(first):
            found.append(Data(name, "registry", match.group(1)))
        elif match := RELEASED.fullmatch(first):
            found.append(Data(name, "cldr", match.group(1)))
        else:
            raise ValueError(f"{name} begins with neither `date` nor `cldr`, so pins.py cannot tell its age")
    return found


def file_date(registry: str) -> str:
    """The date the registry was last changed, which is its first line."""
    match = re.match(r"File-Date: (\d{4}-\d{2}-\d{2})\s", registry)
    if not match:
        raise ValueError("the registry does not begin with its File-Date")
    return match.group(1)


def stale(found: list[Data], registry: str, releases: list[str]) -> list[str]:
    """Each data file made from an older registry than the one of `registry`'s
    date, or from an older CLDR than the newest of `releases`. A file names
    CLDR by as many numbers as it chooses, and a release is newer where it
    is greater in those: a file that says 49 is current under 49.1."""
    plain = [tag for tag in releases if re.fullmatch(NUMBER, tag)]
    newest = max(plain, key=numbers, default=None)
    lines = []
    for item in found:
        if item.source == "registry":
            # ISO dates sort as text.
            if registry > item.version:
                lines.append(f"{item.path} is of the registry of {item.version}, which has changed on {registry}")
        elif newest and numbers(newest)[:len(numbers(item.version))] > numbers(item.version):
            lines.append(f"{item.path} is of CLDR {item.version}, which has {newest}")
    return lines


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


def run(*command: str) -> str:
    return subprocess.run(command, check=True, capture_output=True, text=True).stdout


def releases(repository: str) -> list[str]:
    """The tags of a repository's releases that are a week old."""
    return run("gh", "api", f"repos/{repository}/releases?per_page=100", "--jq",
               ".[] | select(.draft or .prerelease | not)"
               f" | select((.published_at | fromdateiso8601) < now - {COOLDOWN_SECONDS})"
               " | .tag_name").split()


def behind() -> list[str]:
    found = []
    workflows = [path.read_text() for path in sorted((ROOT / ".github/workflows").glob("*.yml"))]
    pinned = tools((ROOT / ".github/scripts/install-tool.sh").read_text())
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
    registry = file_date(run("curl", "-sSfL", "--proto", "=https", "--tlsv1.2", "--retry", "3", REGISTRY))
    return found + stale(data(ROOT), registry, releases(CLDR))


if __name__ == "__main__":
    lines = behind()
    print("\n".join(lines) if lines else "Every hand pin is current.")
    sys.exit(1 if lines else 0)
