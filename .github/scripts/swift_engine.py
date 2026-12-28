#!/usr/bin/env python3
"""The engine of the Swift package as Apple's systems and SwiftPM read it, and
what swift.sh reads of the package itself:

    swift_engine.py framework   writes CLunarlight.xcframework into the package
    swift_engine.py zipped      holds it to PLATFORMS, and packs it to the output
    swift_engine.py bundled     packs the libraries of TRIPLES to the output, as
                                the artifact bundle SwiftPM links on Linux
    swift_engine.py manifest <url> <sha256> <sha256>
                                prints the manifest as it is published: where the
                                zips of the engine are, and the checksum of the
                                framework's and of the bundle's
    swift_engine.py rehearsed   prints the published manifest it is given, with
                                each zip beside it and the tests with it
    swift_engine.py pointers    fails on a raw pointer outside Native.swift
    swift_engine.py sizes       prints what each module adds to an application
    swift_engine.py uncovered   prints the lines no test ran, of the export it is given

The libraries it reads are those c.sh builds, one for each of PLATFORMS and of
TRIPLES, and each is held to its platform and its architectures. A zip holds
the licences and the notices beside the engine. No argument
names a file or reaches a command: each path is one of this repository, and
swift.sh names the files the output goes to. The bytes a command writes follow
from what it reads alone: no date, no order of a directory and no path of the
machine is in them.
`xcodebuild -create-xcframework` lists its libraries in an order of its own,
which is why the framework is written here."""
import functools
import io
import json
import pathlib
import plistlib
import re
import subprocess
import sys
import tempfile
import zipfile
from collections.abc import Iterable

import licences
import third_party

ROOT = pathlib.Path(__file__).resolve().parents[2]
PACKAGE = ROOT / "packages/swift"
MANIFEST = PACKAGE / "Package.swift"
HEADER = ROOT / "bindings/c/lunarlight.h"
MODULE = "CLunarlight"
MODULE_MAP = PACKAGE / MODULE / "module.modulemap"
LIBRARY = "liblunarlight_c.a"
# Where c.sh puts the library of each platform, and where Package.swift reads
# the framework of them.
APPLE = ROOT / "target/apple"
FRAMEWORK = PACKAGE / f"{MODULE}.xcframework"
LINUX = ROOT / "target/linux"
# What SwiftPM links on Linux, in the format of SE-0482, and what it says of
# itself.
BUNDLE = f"{MODULE}.artifactbundle"
BUNDLED = "info.json"
# The notices of the crates in every library, which swift.sh writes.
NOTICES = ROOT / "target/swift" / third_party.NAME
# What an application is linked for to be measured: an iPhone, of the first
# system the package is for.
SDK, TARGET = "iphoneos", "arm64-apple-ios16.0"
CORE = "Lunarlight"
# The most KiB the core may come to, which every application carries: its
# build and 5% more, as the budgets of the wasm modules are.
CORE_MOST = 510
# The one file of the package that holds a raw pointer.
NATIVE = "Lunarlight/Native.swift"

# The slices of the framework: the platform, its variant and the
# architectures of each, those an application is built for today. A Mac and
# a simulator on a Mac are of either architecture.
PLATFORMS = {
    "ios": ("ios-arm64", "ios", None, ["arm64"]),
    "simulator": ("ios-arm64_x86_64-simulator", "ios", "simulator", ["arm64", "x86_64"]),
    "macos": ("macos-arm64_x86_64", "macos", None, ["arm64", "x86_64"]),
}
# What an object says it was built for, by the number Mach-O gives a platform.
BUILT_FOR = {"ios": 2, "simulator": 7, "macos": 1}
# The systems of Linux there is a library for, as rustc and SwiftPM both name
# them, and the number ELF gives the processor of each.
TRIPLES = {"aarch64-unknown-linux-gnu": 183, "x86_64-unknown-linux-gnu": 62}
# What the library takes of the system on Linux, by what rustc prints of it
# (`--print native-static-libs`). The compiler links the unwinder by itself.
SYSTEM = ("dl", "m", "pthread", "rt", "util")
# The first moment a zip can say: each file in it is of that date.
EPOCH = (1980, 1, 1, 0, 0, 0)

VERSION = re.compile(r'^public let version = "(.+)"$', re.M)
POINTER = re.compile(r"\b(?:Unsafe\w*|OpaquePointer|Unmanaged|withUnsafe\w*|unsafeBitCast)\b")
CALLED = re.compile(r"\blunarlight_[a-z0-9_]+\b")
DECLARED = re.compile(r"^[\w ]+?[ *](lunarlight_[a-z0-9_]+)\(", re.M)
IMPORTED = re.compile(r"^(?:@testable )?import (Lunarlight\w+)$", re.M)
# What one function alone of the engine brings, which an application that
# does not call it leaves out of a module it takes.
ALONE = {"the database of time zones, for a zone by its name": "lunarlight_zone_named"}
BINARY = f'Target.binaryTarget(name: "{MODULE}", path: "{MODULE}.xcframework")'
SHARED = f'Target.systemLibrary(name: "{MODULE}", path: "{MODULE}")'
LINKED = '[.linkedLibrary("lunarlight_c", .when(platforms: [.linux]))]'
ZIPPED = re.compile(r'url: "[^"]*/(\w+\.\w+\.zip)",\s*checksum: "[0-9a-f]{64}"')
TESTS = re.compile(r"/// The tests:.*?\n\)\n\n", re.S)


def built(library: pathlib.Path) -> tuple[list[str], set[int]]:
    """The architectures of `library`, and the platforms its objects say they
    were built for."""
    architectures = subprocess.run(["xcrun", "lipo", "-archs", str(library)], check=True, capture_output=True,
                                   text=True).stdout.split()
    commands = subprocess.run(["xcrun", "otool", "-arch", "all", "-l", str(library)], check=True,
                              capture_output=True, text=True).stdout
    return sorted(architectures), {int(number) for number in re.findall(r"^ *platform (\d+)$", commands, re.M)}


def held(name: str, library: pathlib.Path, read=built) -> None:
    """Refuses `library` where it is not the slice `name` of PLATFORMS."""
    architectures, platforms = read(library)
    if architectures != sorted(PLATFORMS[name][3]) or platforms != {BUILT_FOR[name]}:
        raise ValueError(f"{library} is no library for {name}: it is of {' '.join(architectures) or 'nothing'}, "
                         f"built for the platforms {sorted(platforms)}")


def framework(into: pathlib.Path, libraries: dict[str, pathlib.Path], read=built) -> None:
    """Writes the XCFramework of `libraries`, by their names in PLATFORMS."""
    if set(libraries) != set(PLATFORMS):
        raise ValueError(f"the framework is of {', '.join(PLATFORMS)}, and {', '.join(libraries)} were given")
    for name, library in libraries.items():
        held(name, library, read)
    listed = []
    for name in sorted(libraries, key=lambda name: PLATFORMS[name][0]):
        identifier, platform, variant, architectures = PLATFORMS[name]
        # The headers lie under the module's own name: Xcode copies those of
        # every framework of an application into one directory.
        headers = into / identifier / "Headers" / MODULE
        headers.mkdir(parents=True)
        (into / identifier / LIBRARY).write_bytes(libraries[name].read_bytes())
        for source in (HEADER, MODULE_MAP):
            (headers / source.name).write_bytes(source.read_bytes())
        listed.append({
            "BinaryPath": LIBRARY, "HeadersPath": "Headers", "LibraryIdentifier": identifier,
            "LibraryPath": LIBRARY, "SupportedArchitectures": architectures, "SupportedPlatform": platform,
            **({"SupportedPlatformVariant": variant} if variant else {}),
        })
    described = {"AvailableLibraries": listed, "CFBundlePackageType": "XFWK", "XCFrameworkFormatVersion": "1.0"}
    (into / "Info.plist").write_bytes(plistlib.dumps(described, sort_keys=True))


def files(source: pathlib.Path) -> list[pathlib.Path]:
    """The files of the framework `source`, in their order: those `framework`
    writes, each there, and nothing beside them. A link is refused, as what it
    leads to is no part of the framework."""
    wanted = {pathlib.PurePath("Info.plist")}
    for identifier, *_ in PLATFORMS.values():
        headers = pathlib.PurePath(identifier) / "Headers" / MODULE
        wanted |= {pathlib.PurePath(identifier) / LIBRARY, headers / HEADER.name, headers / MODULE_MAP.name}
    directories = {parent for path in wanted for parent in path.parents}
    if source.is_symlink() or not source.is_dir():
        raise ValueError(f"{source} is no directory")
    found = set()
    for path in source.rglob("*"):
        inside = pathlib.PurePath(path.relative_to(source))
        if path.is_symlink() or not (path.is_dir() and inside in directories or path.is_file() and inside in wanted):
            raise ValueError(f"{path} is no part of the framework")
        if path.is_file():
            found.add(inside)
    if missing := wanted - found:
        raise ValueError(f"{source} is without {', '.join(sorted(map(str, missing)))}")
    return [source / path for path in sorted(wanted)]


def packed(entries: dict[str, bytes], notices: bytes) -> bytes:
    """A zip of `entries` by their paths, with the licences and `notices`
    beside them."""
    beside = {name: (ROOT / name).read_bytes() for name in licences.CARRIED} | {third_party.NAME: notices}
    every = entries | beside
    written = io.BytesIO()
    with zipfile.ZipFile(written, "w") as into:
        for path in sorted(every, key=lambda path: path.split("/")):
            entry = zipfile.ZipInfo(path, EPOCH)
            entry.external_attr = 0o100644 << 16
            entry.compress_type = zipfile.ZIP_DEFLATED
            into.writestr(entry, every[path], compresslevel=9)
    return written.getvalue()


def zipped(source: pathlib.Path, notices: bytes, read=built) -> bytes:
    """The zip of the framework `source`, under its own name. It is held to PLATFORMS first, and to the header the
    package is published with, so none of an older build is packed."""
    listed = files(source)
    for name, (identifier, *_) in PLATFORMS.items():
        held(name, source / identifier / LIBRARY, read)
        for one in (HEADER, MODULE_MAP):
            if (source / identifier / "Headers" / MODULE / one.name).read_bytes() != one.read_bytes():
                raise ValueError(f"{source} holds another {one.name} than the package: it is of another build")
    return packed({(source.name / path.relative_to(source)).as_posix(): path.read_bytes() for path in listed}, notices)


def members(archive: bytes) -> Iterable[bytes]:
    """Each object of a static library, as `ar` lays them out: a header of 60
    bytes, which holds the size in the ten before its last two, and the object,
    at an even place. The index and the table of long names are none."""
    if not archive.startswith(b"!<arch>\n"):
        raise ValueError("it is no static library")
    at = 8
    while at < len(archive):
        header = archive[at:at + 60]
        size = int(header[48:58])
        if header[:16].rstrip() not in (b"/", b"//", b"/SYM64/"):
            yield archive[at + 60:at + 60 + size]
        at += 60 + size + size % 2


def elf(library: bytes) -> set[int]:
    """The processors the objects of `library` are for, by ELF's numbers; 0
    is an object that is no ELF of 64 bits, its lowest byte first."""
    return {int.from_bytes(each[18:20], "little") if each.startswith(b"\x7fELF\x02\x01") else 0
            for each in members(library)}


def bundled(libraries: dict[str, bytes], version: str, notices: bytes) -> bytes:
    """The zip of the artifact bundle of `libraries`, by their names in
    TRIPLES. A module map and a header are of the bundle, for every library."""
    if set(libraries) != set(TRIPLES):
        raise ValueError(f"the bundle is of {', '.join(TRIPLES)}, and {', '.join(libraries)} were given")
    for triple, library in libraries.items():
        if (found := elf(library)) != {TRIPLES[triple]}:
            raise ValueError(f"the library is not for {triple}: its objects are for ELF's processors {sorted(found)}")
    described = {"schemaVersion": "1.0", "artifacts": {MODULE: {
        "type": "staticLibrary", "version": version, "variants": [{
            "path": f"{triple}/{LIBRARY}", "supportedTriples": [triple],
            "staticLibraryMetadata": {"headerPaths": ["include"], "moduleMapPath": f"include/{MODULE_MAP.name}"},
        } for triple in sorted(libraries)]}}}
    entries = {f"{triple}/{LIBRARY}": library for triple, library in libraries.items()}
    entries |= {f"include/{each.name}": each.read_bytes() for each in (HEADER, MODULE_MAP)}
    entries[BUNDLED] = (json.dumps(described, indent=2) + "\n").encode()
    return packed({f"{BUNDLE}/{path}": text for path, text in entries.items()}, notices)


def manifest(text: str, url: str, framework_sum: str, bundle_sum: str) -> str:
    """The manifest as it is published: each engine by its address under
    `url` and its checksum, what it takes of Linux, and no tests, which read
    this repository."""
    for checksum in (framework_sum, bundle_sum):
        if not re.fullmatch(r"[0-9a-f]{64}", checksum):
            raise ValueError(f"{checksum} is no SHA-256")
    if any(text.count(each) != 1 for each in (BINARY, SHARED, LINKED, " + [tests]")) or len(TESTS.findall(text)) != 1:
        raise ValueError("the manifest names its engine or its tests otherwise than swift_engine.py reads")

    def published(name: str, checksum: str) -> str:
        return (f'Target.binaryTarget(\n        name: "{MODULE}", url: "{url}/{name}.zip",\n'
                f'        checksum: "{checksum}")')

    system = ", ".join(f'.linkedLibrary("{name}", .when(platforms: [.linux]))' for name in SYSTEM)
    text = text.replace(BINARY, published(FRAMEWORK.name, framework_sum)).replace(SHARED, published(BUNDLE, bundle_sum))
    return TESTS.sub("", text.replace(LINKED, f"[{system}]")).replace(" + [tests]", "")


def rehearsed(published: str, source: str) -> str:
    """The `published` manifest over the zips beside it, which no address
    serves until it is released, with the tests of `source`."""
    local, count = ZIPPED.subn(r'path: "\1"', published)
    if count != 2:
        raise ValueError(f"the published manifest names {count} zips by an address and a checksum, and not 2")
    return f"{local}\n{TESTS.search(source).group(0)}package.targets.append(tests)\n"


def sources(directory: pathlib.Path) -> str:
    return "\n".join(path.read_text() for path in sorted(directory.glob("*.swift")))


def uncommented(text: str) -> list[str]:
    """Each line of Swift's `text`, one that is a comment emptied, and one
    that ends in a comment cut before it.

    A line that holds a quote before its `//` is kept whole, as that may be
    the address in a string with code after it: a pointer the comment alone
    names is then found too, and the comment is written on a line of its own.
    So is every line of a string of many, whose interpolations are code."""
    lines, inside = [], False
    for line in text.splitlines():
        code = line.split("//")[0]
        if inside or '"' in code:
            code = line
        lines.append(code)
        inside ^= code.count('"""') % 2 == 1
    return lines


def pointers(package: pathlib.Path) -> list[str]:
    """Each line outside NATIVE that names a raw pointer, comments apart."""
    found = []
    for path in sorted(package.rglob("*.swift")):
        name = path.relative_to(package).as_posix()
        if name == NATIVE or name.startswith((".build/", "tests/")):
            continue
        for at, line in enumerate(uncommented(path.read_text()), 1):
            if POINTER.search(line):
                found.append(f"{name}:{at}: {line.strip()}")
    return found


def calls(package: pathlib.Path, header: str) -> dict[str, set[str]]:
    """The engine's functions an application that imports each module calls:
    the module's, those of the modules it imports, and the core's."""
    declared = set(DECLARED.findall(header))
    texts = {}
    for path in sorted(package.glob("*/Component.swift")):
        named = re.search(r"^// `(Lunarlight\w+)`", path.read_text(), re.M)
        if named is None:
            raise ValueError(f"{path} does not begin with the name of its module")
        texts[named.group(1)] = sources(path.parent)
    core = set(CALLED.findall(sources(package / CORE))) & declared

    def of(module: str) -> set[str]:
        found = set(CALLED.findall(texts[module])) & declared
        return found.union(*(of(other) for other in IMPORTED.findall(texts[module])))

    return {CORE: core, **{module: core | of(module) for module in texts}}


def linked(library: pathlib.Path, wanted: set[str]) -> int:
    """The bytes of an image that holds what `wanted` reaches of `library`,
    and nothing else, as an application's linker leaves it."""
    with tempfile.TemporaryDirectory() as scratch:
        image = pathlib.Path(scratch) / "image.dylib"
        kept = [f"-Wl,{option},_{name}" for name in sorted(wanted) for option in ("-u", "-exported_symbol")]
        subprocess.run(
            ["xcrun", "--sdk", SDK, "clang", "-target", TARGET, "-dynamiclib", "-Wl,-dead_strip", *kept,
             str(library), "-o", str(image)], check=True)
        subprocess.run(["xcrun", "strip", "-x", str(image)], check=True)
        return image.stat().st_size


def sizes(called: dict[str, set[str]], measure) -> str:
    """A table of what each module adds: to an application of the core
    alone, and to one that takes every other module, which shares more with
    it. `measure` answers the bytes of the functions it is given."""
    core = measure(called[CORE])
    modules = sorted(set(called) - {CORE})
    whole = measure(set().union(*called.values()))
    rows = [
        "| module | added to the core | added to all the others |", "| --- | ---: | ---: |",
        f"| {CORE} | {core / 1024:.0f} KiB in all | |",
    ]
    for module in modules:
        others = set().union(*(called[other] for other in called if other != module))
        rows.append(f"| {module} | {(measure(called[module]) - core) / 1024:.0f} KiB "
                    f"| {(whole - measure(others)) / 1024:.0f} KiB |")
    rows.append(f"| every module | {(whole - core) / 1024:.0f} KiB | |")
    everything = set().union(*called.values())
    for what, function in ALONE.items():
        if function in everything:
            rows.append(f"| of it, {what} | | {(whole - measure(everything - {function})) / 1024:.0f} KiB |")
    return "\n".join(rows) + "\n"


def past(core: int) -> str | None:
    """What is wrong with a core of `core` bytes, where it is past CORE_MOST."""
    if core <= CORE_MOST * 1024:
        return None
    return (f"swift: {CORE} is {core / 1024:.0f} KiB, past the {CORE_MOST} KiB every application may carry; "
            "a module that needs a function names it, and the core does not")


def uncovered(export: dict) -> str:
    """How much of each file of the package the tests ran, and the lines
    they did not, of what `swift test --enable-code-coverage` exports."""
    rows, ran, count = [], 0, 0
    for file in export["data"][0]["files"]:
        name = file["filename"].split("packages/swift/", 1)[-1]
        if name.startswith((".build/", "tests/")):
            continue
        lines = file["summary"]["lines"]
        ran, count = ran + lines["covered"], count + lines["count"]
        # A segment is [line, column, count, has a count, begins a region,
        # is a gap].
        missed = sorted({each[0] for each in file["segments"] if each[2] == 0 and each[3] and each[4]})
        if missed:
            rows.append(f"{name}: {lines['percent']:.1f}% of its lines ran; not run, from line "
                        f"{', '.join(map(str, missed))}")
    share = 100 * ran / count if count else 0
    return "\n".join([*sorted(rows), f"{ran} of {count} lines ran, {share:.1f}%"]) + "\n"


def main(arguments: list[str]) -> int:
    match arguments:
        case ["framework"]:
            framework(FRAMEWORK, {name: APPLE / name / LIBRARY for name in PLATFORMS})
        case ["zipped"]:
            sys.stdout.buffer.write(zipped(FRAMEWORK, NOTICES.read_bytes()))
        case ["bundled"]:
            libraries = {triple: (LINUX / triple / LIBRARY).read_bytes() for triple in TRIPLES}
            version = VERSION.search((PACKAGE / CORE / "Version.swift").read_text()).group(1)
            sys.stdout.buffer.write(bundled(libraries, version, NOTICES.read_bytes()))
        case ["manifest", url, framework_sum, bundle_sum]:
            print(manifest(MANIFEST.read_text(), url, framework_sum, bundle_sum), end="")
        case ["rehearsed"]:
            print(rehearsed(sys.stdin.read(), MANIFEST.read_text()), end="")
        case ["pointers"]:
            if found := pointers(PACKAGE):
                print(f"swift: a raw pointer is held outside {NATIVE}:", *found, sep="\n", file=sys.stderr)
                return 1
        case ["sizes"]:
            called = calls(PACKAGE, HEADER.read_text())
            measure = functools.partial(linked, APPLE / "ios" / LIBRARY)
            print(sizes(called, measure), end="")
            if wrong := past(measure(called[CORE])):
                print(wrong, file=sys.stderr)
                return 1
        case ["uncovered"]:
            print(uncovered(json.load(sys.stdin)), end="")
        case _:
            print(__doc__, file=sys.stderr)
            return 2
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
