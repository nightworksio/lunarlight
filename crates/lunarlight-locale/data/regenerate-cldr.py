#!/usr/bin/env python3
"""Writes likely.txt, aliases.txt and names.txt beside it from CLDR's likely subtags, its script
metadata, its alias data and its names of languages.

    version=49.0.0
    base=https://raw.githubusercontent.com/unicode-org/cldr-json/$version/cldr-json/cldr-core
    mkdir cldr && curl -sSf -o cldr/likelySubtags.json "$base/supplemental/likelySubtags.json" \
        && curl -sSf -o cldr/aliases.json "$base/supplemental/aliases.json" \
        && curl -sSf -o cldr/scriptMetadata.json "$base/scriptMetadata.json" \
        && curl -sSf "https://registry.npmjs.org/cldr-localenames-full/-/cldr-localenames-full-$version.tgz" \
        | tar -xz -C cldr
    python3 -I crates/lunarlight-locale/data/regenerate-cldr.py cldr

The CLDR directory is below the working directory, where the commands above make it: a path
that leads out of it, by `..`, a symlink or from the root, is refused, so the script reads no file
it was not run beside.

The folding table of names.txt is what Python's `unicodedata` says of each character, and its
Unicode version is written beside it, so that a run with another one shows in the diff.

Unicode releases CLDR under the Unicode License v3. README.md says what the lines hold.
"""

import json
import os
import re
import string
import sys
import unicodedata
from itertools import product
from pathlib import Path

# The parts of a unicode_language_id (UTS #35, 3.1), each as a pattern. A digit is an ASCII
# one, as UTS #35 has it, where Python's `\d` would take any of Unicode's.
LANGUAGE = re.compile(r"[a-z]{2,3}|[a-z]{5,8}")
SCRIPT = re.compile(r"[a-z]{4}")
REGION = re.compile(r"[a-z]{2}|\d{3}", re.ASCII)
VARIANT = re.compile(r"[a-z\d]{5,8}|\d[a-z\d]{3}", re.ASCII)

# The most subtags the type of a rule may have. The readers enumerate the subtags of a tag
# up to this many, so a rule with more would never be found.
MOST = 2


def fields(text):
    """A unicode_language_id as its language, script, region and variants, or None if it is
    not one. `und` is no language."""
    subtags = text.lower().split("-")
    language, script, region, variants = "", "", "", []
    if LANGUAGE.fullmatch(subtags[0]):
        first = subtags.pop(0)
        language = "" if first == "und" else first
    elif not SCRIPT.fullmatch(subtags[0]):
        return None
    if subtags and SCRIPT.fullmatch(subtags[0]):
        script = subtags.pop(0).title()
    if subtags and REGION.fullmatch(subtags[0]):
        region = subtags.pop(0).upper()
    while subtags and VARIANT.fullmatch(subtags[0]):
        variants.append(subtags.pop(0))
    if subtags:
        return None
    return language, script, region, sorted(variants)


def written(language, script, region, variants):
    """The fields as a languageId in canonical case, with `und` for no language."""
    return "-".join(part for part in [language or "und", script, region, *variants] if part)


def words(pairs):
    """`key=value` words sorted by the bytes of their keys, which every reader compares."""
    keys = [key for key, _ in pairs]
    assert len(keys) == len(set(keys)), "a key is there twice"
    for key, value in pairs:
        assert " " not in key + value and "=" not in key + value, key
    return " ".join(f"{key}={value}" for key, value in sorted(pairs, key=lambda pair: pair[0].encode()))


def likely(data, scripts, version):
    entries = data["supplemental"]["likelySubtags"]
    bits, values, rest = {}, {}, []
    for key, value in entries.items():
        language, script, region, variants = fields(value)
        assert not variants and script and region, value
        whole = fields(key)
        assert whole and not whole[3], key
        if len(key) == 3 and key == language and len(region) == 2:
            bits[key] = True
            values[key] = script + region
        else:
            rest.append((written(*whole), written(language, script, region, [])))
    three = ["".join(letters) for letters in product(string.ascii_lowercase, repeat=3)]
    bitmap = "".join("1" if word in bits else "0" for word in three)
    hexadecimal = f"{int(bitmap, 2):0{len(bitmap) // 4}x}"
    stream = "".join(values[word] for word in three if word in bits)
    return (
        f"cldr {version}\n"
        f"languages-3 {hexadecimal}\n"
        f"languages {stream}\n"
        f"tags {words(rest)}\n"
        f"rtl {' '.join(rtl(scripts))}\n"
    )


def rtl(data):
    """The scripts written from right to left, as a tag writes them, in order."""
    found = sorted(script for script, about in data["scriptMetadata"].items() if about["rtl"] == "YES")
    assert found and all(SCRIPT.fullmatch(script.lower()) for script in found), found
    return found


def aliases(data, version):
    alias = data["supplemental"]["metadata"]["alias"]
    legacy, rules = [], []
    for kind, before in (
        ("languageAlias", ""),
        ("scriptAlias", "und-"),
        ("territoryAlias", "und-"),
        ("variantAlias", "und-"),
    ):
        for key, rule in alias[kind].items():
            replacements = [before + one for one in rule["_replacement"].split(" ")]
            typed = fields(before + key)
            if typed is None:
                # A type that is no languageId is a whole BCP 47 tag (Annex C, Preprocessing),
                # of which only the language's are kept: a territory such as `AAA` is never
                # a region of a tag.
                if kind == "languageAlias":
                    assert len(replacements) == 1, key
                    legacy.append((key.lower(), replacements[0]))
                continue
            count = (typed[0] != "") + (typed[1] != "") + (typed[2] != "") + len(typed[3])
            assert 0 < count <= MOST, key
            for replacement in replacements:
                assert fields(replacement) is not None, replacement
            assert len(replacements) == 1 or kind == "territoryAlias", key
            value = ",".join(written(*fields(one)) for one in replacements)
            rules.append((written(*typed).lower(), value))
    return f"cldr {version}\nlegacy {words(legacy)}\nrules {words(rules)}\n"


# Where the vectors of the names are written: every key's names, and every name's key.
VECTORS = Path(__file__).resolve().parents[3] / "vectors/locale"


def vector(case, asked, answers):
    """A vector that asks `asked` of each text, answered by `answers`."""
    text = {
        "component": "locale",
        "case": case,
        "input": {asked: list(answers)},
        "expect": {"ok": answers},
    }
    path = VECTORS / f"{case}.json"
    path.parent.mkdir(exist_ok=True)
    path.write_text(json.dumps(text, indent=2, ensure_ascii=False) + "\n")


# The names of a language CLDR keeps beside its plain one: a shorter, a longer or another form for
# a menu, which a name of each language does without.
OTHER_FORM = re.compile(r"-(alt|menu)-")


def languages(main, locale):
    """CLDR's names of languages in `locale`, by the key each names, or None where CLDR has no
    such locale. The files are resolved: each holds what its parents give it too."""
    path = main / locale / "languages.json"
    if not path.exists():
        return None
    held = json.loads(path.read_text())["main"][locale]["localeDisplayNames"]["languages"]
    return {key: name for key, name in held.items() if not OTHER_FORM.search(key)}


def unmarked(text):
    """`text` decomposed, without the combining marks that are not spacing ones."""
    return "".join(c for c in unicodedata.normalize("NFD", text) if unicodedata.category(c) != "Mn")


def folded(character):
    """What a name is matched as for one character: without its accents and its case. Case
    folding can give a character that decomposes again, as `İ` gives `i̇`, so the marks are taken
    off once more after it."""
    return unmarked(unmarked(character).casefold())


def fold_table(names):
    """`character=folded` for every character that folds to other characters of the names as they
    are folded, sorted by their bytes: each character a name has, and each another way of writing
    one, such as its capital or its letter with an accent. A mark is folded to nothing where it is
    one of those characters' own or a name has it. ASCII is left out, since every reader puts its
    capitals in lower case itself. A character the table does not hold is matched as it is, and is
    in no folded name."""
    alphabet = {c for name in names for character in name for c in folded(character)}
    table = {}
    for point in range(0x80, 0x110000):
        character = chr(point)
        if unicodedata.category(character) == "Cs":
            continue
        fold = folded(character)
        if fold != character and fold and set(fold) <= alphabet:
            table[character] = fold
    marks = {
        mark
        for character in [*table, *(c for name in names for c in name)]
        for mark in unicodedata.normalize("NFD", character)
        if unicodedata.category(mark) == "Mn"
    }
    table.update(dict.fromkeys(marks, ""))
    for character, fold in table.items():
        assert not set(character + fold) & set(" =|\n"), character
    return [f"{character}={table[character]}" for character in sorted(table, key=str.encode)]


def fold(text, table):
    """`text` as the readers fold it: ASCII in lower case, and every other character through the
    table."""
    lookup = {character: folded for character, _, folded in (word.partition("=") for word in table)}
    return "".join(c.lower() if c.isascii() else lookup.get(c, c) for c in text)


def of_names(keys, english, own):
    """Every name, English and own, with the key it is of."""
    found = {}
    for key, name in [*((key, english[key]) for key in keys), *zip(keys, own)]:
        if name:
            found[name] = key
    return found


def names(main, version):
    """Each language CLDR names in English, its English name and its own: its name in the locale
    of its key, or, where CLDR has none, in that of its language, as `pt-BR` is named in `pt`."""
    english = languages(main, "en")
    keys = sorted(english, key=str.encode)
    own = []
    for key in keys:
        held = languages(main, key) or languages(main, key.split("-")[0]) or {}
        own.append(held.get(key, ""))
    every = [*(english[key] for key in keys), *own]
    for name in every:
        assert "|" not in name and "\n" not in name and name == name.strip(), name
    for key in keys:
        assert fields(key) is not None and " " not in key, key
    table = fold_table([name for name in every if name])
    # Each name, folded, is of one key, so that the code a name is of is never a guess.
    of = {}
    for key, name in [*zip(keys, (english[key] for key in keys)), *zip(keys, own)]:
        if name:
            assert of.setdefault(fold(name, table), key) == key, (name, key, of[fold(name, table)])
    # A key without an own name is named as its language is, the shorter form a lookup tries.
    owned = dict(zip(keys, own))
    vector(
        "names/cldr",
        "names",
        {
            key: {"english": english[key], "own": owned[key] or owned.get(key.split("-")[0]) or None}
            for key in keys
        },
    )
    vector("named/cldr", "named", dict(sorted(of_names(keys, english, own).items())))
    return (
        f"cldr {version}\n"
        f"unicode {unicodedata.unidata_version}\n"
        f"keys {' '.join(keys)}\n"
        f"english {'|'.join(english[key] for key in keys)}\n"
        f"own {'|'.join(own)}\n"
        f"fold {' '.join(table)}\n"
    )


def below_here(given):
    """`given` as the path it names below the working directory, its symlinks followed, or exit
    where that is not below it."""
    here = os.path.realpath(os.getcwd())
    found = os.path.realpath(os.path.join(here, given))
    if os.path.commonpath([here, found]) != here:
        sys.exit(f"regenerate-cldr.py: {given} is not below the working directory {here}")
    return Path(found)


def main():
    source = below_here(sys.argv[1])
    likely_data = json.loads((source / "likelySubtags.json").read_text())
    alias_data = json.loads((source / "aliases.json").read_text())
    script_data = json.loads((source / "scriptMetadata.json").read_text())
    version = likely_data["supplemental"]["version"]["_cldrVersion"]
    assert version == alias_data["supplemental"]["version"]["_cldrVersion"]
    main_dir = source / "package/main"
    named = json.loads((source / "package/package.json").read_text())["version"]
    assert named.split(".")[0] == version, named
    here = Path(__file__).parent
    (here / "likely.txt").write_text(likely(likely_data, script_data, version))
    (here / "aliases.txt").write_text(aliases(alias_data, version))
    (here / "names.txt").write_text(names(main_dir, version))


if __name__ == "__main__":
    main()
