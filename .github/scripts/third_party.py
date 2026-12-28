#!/usr/bin/env python3
"""Writes the notices of the work of others that is compiled into a binary.

    third_party.py <Cargo.toml> <target>[,<target>...] [<feature>[,<feature>...]]

The caller writes its standard output, which is UTF-8 with a line feed at
each line's end on every system, to NOTICE-THIRD-PARTY.txt in the directory a
binary is packed from. The manifest is one of a crate or a binding of this
repository, a target one rustc knows, and a feature one the manifest names.

The output holds the licence of every crate the manifest's lock and the
features named compile in for any of those targets, `default` where no feature
is, with the text each crate carries; and after them the notices of Rust's
standard library, which every binary holds too. The licences of both ask that
they go along (ADR-0004).

cargo-about reads the crates, at the version .github/tools.json pins, by
.github/about.toml, and fails on a crate whose licence it cannot tell. The
toolchain carries the notices of its library, as COPYRIGHT-library.html. The
name begins with NOTICE, as maturin packs a file of that name beside a
manifest into a wheel."""
import html.parser
import json
import pathlib
import subprocess
import sys
import tomllib
from collections.abc import Iterable

ROOT = pathlib.Path(__file__).resolve().parents[2]
NAME = "NOTICE-THIRD-PARTY.txt"
RULE = "=" * 78
LIBRARY = "share/doc/rust/COPYRIGHT-library.html"


class Notices(html.parser.HTMLParser):
    """The words of an HTML page, a block of them each: a licence as it is
    laid out, and any other on a line of its own."""

    BLOCK_TAGS = {"p", "div", "h1", "h2", "h3", "ul", "li", "summary", "details", "pre"}

    def __init__(self) -> None:
        super().__init__()
        self.blocks: list[tuple[bool, str]] = []
        self.words: list[str] = []
        self.laid_out = False
        self.in_head = False

    def handle_starttag(self, tag: str, attrs: list[tuple[str, str | None]]) -> None:
        if tag == "head":
            self.in_head = True
        if tag in self.BLOCK_TAGS:
            self.end()
            self.laid_out = tag == "pre"

    def handle_endtag(self, tag: str) -> None:
        if tag == "head":
            self.in_head = False
        if tag in self.BLOCK_TAGS:
            self.end()

    def handle_data(self, data: str) -> None:
        if not self.in_head:
            self.words.append(data)

    def end(self) -> None:
        """Ends the block that is open, where it holds a word."""
        text = "".join(self.words)
        if text.strip():
            self.blocks.append((self.laid_out, text.strip("\n").rstrip() if self.laid_out else " ".join(text.split())))
        self.words = []
        self.laid_out = False


def plain(page: str) -> str:
    """The page as plain text. A licence many crates carry is written once,
    under a number, and named by it after that."""
    parser = Notices()
    parser.feed(page)
    parser.close()
    parser.end()
    numbers: dict[str, int] = {}
    said = []
    for laid_out, text in parser.blocks:
        if not laid_out:
            said.append(text)
        elif text in numbers:
            said.append(f"[the text {numbers[text]} above]")
        else:
            numbers[text] = len(numbers) + 1
            said.append(f"\n[text {numbers[text]}]\n{text}\n")
    return "\n".join(said) + "\n"


def output(*command: str) -> str:
    # The holders' names are UTF-8 on every system, and Windows reads a
    # program's answer as something else where it is not told so.
    return subprocess.run(command, cwd=ROOT, check=True, stdout=subprocess.PIPE, encoding="utf-8").stdout


def known(given: str, names: Iterable[str], what: str) -> str:
    """The one of `names` that was given. It is that name which is handed on,
    so nothing from the command line reaches a command or a path."""
    for name in names:
        if name == given:
            return name
    raise SystemExit(f"third-party: {given!r} is no {what}")


def manifests() -> list[str]:
    """The manifest of each crate and of each binding, from the root."""
    return [path.relative_to(ROOT).as_posix()
            for top in ("bindings", "crates") for path in ROOT.glob(f"{top}/*/Cargo.toml")]


def named_by(manifest: str) -> list[str]:
    """The features a manifest names, and `default`, which each crate has."""
    held = tomllib.loads((ROOT / manifest).read_text(encoding="utf-8"))
    return ["default", *held.get("features", {})]


def crates(manifest: str, targets: list[str], features: list[str]) -> str:
    """The licence of each crate compiled in, as cargo-about writes them."""
    pinned = json.loads((ROOT / ".github/tools.json").read_text(encoding="utf-8"))["tools"]["cargo-about"]["version"]
    found = output("cargo-about", "--version").split()[-1]
    if found != pinned:
        raise SystemExit(f"third-party: the notices are written by cargo-about {pinned}, and the command on the"
                         f" PATH is {found}; install-tool.sh cargo-about installs it")
    # A target and a feature are each an argument of their own, as cargo-about
    # hands each on.
    built = [argument for target in targets for argument in ("--target", target)]
    named = [argument for feature in features for argument in ("--features", feature)]
    return output("cargo-about", "generate", "--fail", "--locked", "--config", ".github/about.toml",
                  "--manifest-path", manifest, *built, "--no-default-features", *named,
                  ".github/third-party.hbs")


def library() -> str:
    """The notices of the standard library of the toolchain that builds."""
    page = pathlib.Path(output("rustc", "--print", "sysroot").strip()) / LIBRARY
    return plain(page.read_text(encoding="utf-8"))


def main(arguments: list[str]) -> int:
    if len(arguments) not in (2, 3):
        print(__doc__, file=sys.stderr)
        return 2
    manifest = known(arguments[0], manifests(), "manifest of a crate or a binding")
    listed = output("rustc", "--print", "target-list").split()
    targets = [known(target, listed, "target rustc knows") for target in arguments[1].split(",")]
    asked = arguments[2].split(",") if len(arguments) == 3 else ["default"]
    features = [known(feature, named_by(manifest), f"feature of {manifest}") for feature in asked]
    text = f"{crates(manifest, targets, features).rstrip()}\n\n{RULE}\n{library()}"
    # The bytes, since the text of a standard output is in the system's own
    # encoding, and on Windows with its own line ends.
    sys.stdout.buffer.write(text.encode("utf-8"))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
