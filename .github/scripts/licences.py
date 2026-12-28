#!/usr/bin/env python3
"""Puts the licences beside what is packaged, and holds an archive to them.

    licences.py put <directory>...   LICENSE-APACHE, LICENSE-MIT and NOTICE.md
                                     written into each, which cargo, npm,
                                     maturin and hatchling then pack
    licences.py check <archive>...   exits 1 where one of the three is missing
                                     from a zip, a jar, a wheel or a .tar.gz,
                                     .tgz or .crate, or is another text there, and
                                     where one holds a binary without the
                                     notices third_party.py writes

A package is taken without the repository around it, so it carries what its
licence asks to be passed on: both texts, of which whoever takes it chooses
one, and the attributions of what others wrote (ADR-0004)."""
import pathlib
import shutil
import sys
import tarfile
import zipfile
from collections.abc import Iterator

import third_party

ROOT = pathlib.Path(__file__).resolve().parents[2]
CARRIED = ("LICENSE-APACHE", "LICENSE-MIT", "NOTICE.md")
# What a compiled file begins with: ELF, WebAssembly, Windows, macOS for one
# processor and for several, and an archive of objects.
BINARY = (b"\x7fELF", b"\0asm", b"MZ", b"\xcf\xfa\xed\xfe", b"\xca\xfe\xba\xbe", b"!<arch>\n")


# A class of the JVM begins as a macOS file for several processors does. After
# that a class names the version of its format, 45 or later, where the other
# counts its processors.
CLASS, OLDEST_CLASS = b"\xca\xfe\xba\xbe", 45


def put(directory: pathlib.Path) -> None:
    for name in CARRIED:
        shutil.copyfile(ROOT / name, directory / name)


def entries(archive: pathlib.Path) -> Iterator[tuple[str, bytes]]:
    """Every file of an archive: its name, without where it lies, and its bytes."""
    if archive.suffix in (".jar", ".whl", ".zip"):
        with zipfile.ZipFile(archive) as opened:
            for path in opened.namelist():
                yield path.rsplit("/", 1)[-1], opened.read(path)
        return
    with tarfile.open(archive, "r:gz") as opened:
        for entry in opened:
            text = opened.extractfile(entry) if entry.isfile() else None
            if text is not None:
                yield entry.name.rsplit("/", 1)[-1], text.read()


def compiled(text: bytes) -> bool:
    """Whether a file is a binary of ours, which holds the work of others. A
    class is none by itself: a jar that holds an engine compiled to classes
    holds what is left of its module beside them, which is one."""
    if text.startswith(CLASS) and OLDEST_CLASS <= int.from_bytes(text[6:8]) < 256:
        return False
    return text.startswith(BINARY)


def noticed(text: bytes) -> bool:
    """Whether a text is what third_party.py writes: a crate, and the library."""
    return b"\n- " in text and f"\n{third_party.RULE}\nCopyright notices for The Rust Standard Library\n".encode() in text


def missing(archive: pathlib.Path) -> list[str]:
    """The names whose text, as the repository has it, is not in an archive,
    and that of the notices of others where it holds a binary without them."""
    held: dict[str, set[bytes]] = {}
    binary = False
    for name, text in entries(archive):
        binary = binary or compiled(text)
        if name in (*CARRIED, third_party.NAME):
            held.setdefault(name, set()).add(text)
    lacking = [name for name in CARRIED if (ROOT / name).read_bytes() not in held.get(name, set())]
    if binary and not any(map(noticed, held.get(third_party.NAME, set()))):
        lacking.append(third_party.NAME)
    return lacking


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
