"""ICU4X's data with the dates of a few languages, and all else in every one:
python3 .github/scripts/date_languages.py <directory> <language>...

Numbers and lists weigh next to nothing for a language more, and dates 2 to
3 kB of a gzipped module, so a build of `lunarlight-messageformat` for a
browser or a Worker leaves out the dates its application does not write.

The data goes into <directory>, below the working directory, over what an
earlier run left there, and what a build has to be handed is printed as the `[env]` table of a `.cargo/config.toml`:
ICU4X_DATA_DIR, which ICU4X's crates read their data from, and
LUNARLIGHT_DATE_LANGUAGES, by which `dates_in!` fails a build that asks for a
language not named.

It needs the icu4x-datagen of the version ICU4X is at in Cargo.lock, which
downloads CLDR's data."""
import itertools
import json
import os
import pathlib
import shutil
import string
import subprocess
import sys
import tempfile

# The subtags IANA registers, in lower case: a line for each kind.
SUBTAGS = pathlib.Path(__file__).resolve().parents[2] / "crates/lunarlight-locale/data/subtags.txt"

# What a file of the data is about, by how its name begins: the names and the
# patterns of dates, and the names of time zones.
DATES = ("datetime_", "timezone_")
# The languages ICU4X's crates carry where they are handed no data.
EVERY = "recommended"


def registered() -> dict[str, list[str]]:
    """The subtags of each kind a language's tag is made of, in the order
    they have in it, each written as CLDR writes it."""
    lines = {kind: words for kind, *words in map(str.split, SUBTAGS.read_text().splitlines())}
    # Those of three letters are a bitmap in hexadecimal, `aaa` first.
    held = "".join(f"{int(digit, 16):04b}" for digit in lines["language-3"][0])
    three = itertools.compress(itertools.product(string.ascii_lowercase, repeat=3), map(int, held))
    return {
        "language": [*lines["language"], *map("".join, three)],
        "script": [word.title() for word in lines["script"]],
        "region": [word.upper() for word in lines["region"]],
        "variant": lines["variant"],
    }


def tag(asked: str, kinds: dict[str, list[str]]) -> str | None:
    """The tag `asked` names, made of the registry's own words and never of
    the argument, as it goes into a command: a language, then a script, a
    region and a variant where it has them. None where it is no such tag."""
    left = asked.split("-")
    own: list[str] = []
    for kind, words in kinds.items():
        found = [word for word in words if left and word == left[0]]
        if kind == "language" and not found:
            return None
        own += found
        left = left[len(found):]
    return None if left else "-".join(own)


def named(asked: list[str]) -> list[str]:
    """The languages `asked` names, such as nl or zh-Hant, each once, in the
    order asked. A word that is no language's tag is refused."""
    if not asked:
        raise SystemExit("date-languages: name at least one language")
    kinds = registered()
    tags = []
    for word in asked:
        if (own := tag(word, kinds)) is None:
            raise SystemExit(f"date-languages: {word!r} is no language tag, such as nl or zh-Hant")
        tags.append(own)
    return list(dict.fromkeys(tags))


def generated(out: pathlib.Path, locales: list[str]) -> None:
    """ICU4X's data for `locales`, as the code its crates are built with in
    place of their own."""
    subprocess.run(["icu4x-datagen", "--markers", "all", "--locales", *locales, "--format", "baked",
                    "--out", str(out)], check=True)


def laid_over(whole: pathlib.Path, few: pathlib.Path) -> int:
    """Puts each file of `few` that is about dates in the place of the one of
    `whole`, and answers how many. The two hold the same files."""
    names = sorted(file.name for file in few.iterdir() if file.name.startswith(DATES))
    missing = [name for name in names if not (whole / name).is_file()]
    if not names or missing or (whole / "mod.rs").read_bytes() != (few / "mod.rs").read_bytes():
        raise SystemExit("date-languages: icu4x-datagen lays its data out otherwise than this script reads it")
    for name in names:
        shutil.copyfile(few / name, whole / name)
    return len(names)


def made(out: pathlib.Path, languages: list[str]) -> dict[str, str]:
    """The data in `out`, the dates in it those of `languages`, and the
    variables a build is handed for it. It is made in a directory of this
    function's own, so the command is handed no path of a caller's, and then
    copied: nothing that is in `out` is removed."""
    with tempfile.TemporaryDirectory() as held:
        whole, few = pathlib.Path(held) / "whole", pathlib.Path(held) / "few"
        generated(whole, [EVERY])
        generated(few, languages)
        laid_over(whole, few)
        shutil.copytree(whole, out, dirs_exist_ok=True)
    return {"ICU4X_DATA_DIR": str(out.resolve()), "LUNARLIGHT_DATE_LANGUAGES": " ".join(languages)}


def main() -> None:
    if len(sys.argv) < 2:
        raise SystemExit("usage: date_languages.py <directory> <language>...")
    here = os.path.realpath(os.getcwd())
    out = os.path.realpath(os.path.join(here, sys.argv[1]))
    if out == here or os.path.commonpath([here, out]) != here:
        raise SystemExit(f"date-languages: {sys.argv[1]!r} is no directory below the working directory {here}")
    variables = made(pathlib.Path(out), named(sys.argv[2:]))
    print("\n".join(["[env]", *(f"{name} = {json.dumps(value)}" for name, value in variables.items())]))


if __name__ == "__main__":
    main()
