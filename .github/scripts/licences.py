#!/usr/bin/env python3
"""Puts the licences beside what is packaged, and holds an archive to them.

    licences.py put <directory>...   LICENSE-APACHE, LICENSE-MIT and NOTICE.md
                                     written into each, which cargo, npm,
                                     maturin and hatchling then pack
    licences.py check <archive>...   exits 1 where one of the three is missing
                                     from a zip, a wheel or a .tar.gz, .tgz or
                                     .crate, or is another text there

A package is taken without the repository around it, so it carries what its
licence asks to be passed on: both texts, of which whoever takes it chooses
one, and the attributions of what others wrote (ADR-0004)."""
import pathlib
import shutil
import sys
import tarfile
import zipfile

ROOT = pathlib.Path(__file__).resolve().parents[2]
CARRIED = ("LICENSE-APACHE", "LICENSE-MIT", "NOTICE.md")


def put(directory: pathlib.Path) -> None:
    for name in CARRIED:
        shutil.copyfile(ROOT / name, directory / name)


def held(archive: pathlib.Path) -> dict[str, set[bytes]]:
    """Each text an archive holds under one of the names, wherever in it."""
    found: dict[str, set[bytes]] = {name: set() for name in CARRIED}
    if archive.suffix in (".whl", ".zip"):
        with zipfile.ZipFile(archive) as opened:
            for path in opened.namelist():
                name = path.rsplit("/", 1)[-1]
                if name in found:
                    found[name].add(opened.read(path))
        return found
    with tarfile.open(archive, "r:gz") as opened:
        for entry in opened:
            name = entry.name.rsplit("/", 1)[-1]
            text = opened.extractfile(entry) if name in found else None
            if text is not None:
                found[name].add(text.read())
    return found


def missing(archive: pathlib.Path) -> list[str]:
    """The names whose text, as the repository has it, is not in an archive."""
    texts = held(archive)
    return [name for name in CARRIED if (ROOT / name).read_bytes() not in texts[name]]


def main(arguments: list[str]) -> int:
    if len(arguments) < 2 or arguments[0] not in ("put", "check"):
        print(__doc__, file=sys.stderr)
        return 2
    given = [pathlib.Path(argument) for argument in arguments[1:]]
    if arguments[0] == "put":
        for directory in given:
            put(directory)
        return 0
    lacking = {archive: names for archive in given if (names := missing(archive))}
    for archive, names in lacking.items():
        print(f"licences: {archive.name} is packed without {', '.join(names)}", file=sys.stderr)
    return 1 if lacking else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
