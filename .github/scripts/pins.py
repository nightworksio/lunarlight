"""Names every hand pin with a newer release. Dependabot moves none of them:
the tools install-tool.sh installs, the tools a workflow downloads by a
`<NAME>_VERSION` of its own, and the images a workflow pins by digest. A
tool's release counts once it is a week old, the cooldown dependabot.yml
gives every ecosystem. It exits 1 while any pin is behind."""
import pathlib
import re
import subprocess
import sys
import urllib.parse
from typing import NamedTuple

ROOT = pathlib.Path(__file__).resolve().parents[2]
NUMBER = r"(\d+(?:\.\d+)+)"
VERSIONED = re.compile(r'^\s*(\w+)_VERSION: "([^"]+)"', re.M)
DIGESTED = re.compile(r"([\w./-]+(?::[\w.-]+)?)@(sha256:[0-9a-f]{64})")
COOLDOWN_SECONDS = 7 * 24 * 60 * 60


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


def numbers(version: str) -> tuple[int, ...]:
    return tuple(int(part) for part in version.split("."))


def newer(pin: Pin, tags: list[str]) -> str | None:
    """The newest version among `tags` of the pin's shape, where it is newer."""
    shaped = re.compile(re.escape(pin.shape).replace(re.escape("{}"), NUMBER))
    versions = [match.group(1) for tag in tags if (match := shaped.fullmatch(tag))]
    newest = max(versions, key=numbers, default=pin.version)
    return newest if numbers(newest) > numbers(pin.version) else None


def run(*command: str) -> str:
    return subprocess.run(command, check=True, capture_output=True, text=True).stdout


def behind() -> list[str]:
    found = []
    workflows = [path.read_text() for path in sorted((ROOT / ".github/workflows").glob("*.yml"))]
    pinned = tools((ROOT / ".github/scripts/install-tool.sh").read_text())
    for workflow in workflows:
        pinned += downloads(workflow)
    for pin in pinned:
        tags = run("gh", "api", f"repos/{pin.repository}/releases?per_page=100", "--jq",
                   ".[] | select(.draft or .prerelease | not)"
                   f" | select((.published_at | fromdateiso8601) < now - {COOLDOWN_SECONDS})"
                   " | .tag_name").split()
        if version := newer(pin, tags):
            found.append(f"{pin.name} {pin.version} has {version}")
    for image, digest in sorted(images(workflows)):
        current = run("docker", "buildx", "imagetools", "inspect", image,
                      "--format", "{{json .Manifest.Digest}}").strip().strip('"')
        if current != digest:
            found.append(f"{image} {digest} has {current}")
    return found


if __name__ == "__main__":
    lines = behind()
    print("\n".join(lines) if lines else "Every hand pin is current.")
    sys.exit(1 if lines else 0)
