#!/usr/bin/env python3
"""Writes likely.txt and aliases.txt beside it from CLDR's likely subtags and alias data.

    version=49.0.0
    base=https://raw.githubusercontent.com/unicode-org/cldr-json/$version/cldr-json/cldr-core/supplemental
    mkdir cldr && curl -sS -o cldr/likelySubtags.json "$base/likelySubtags.json" \
        && curl -sS -o cldr/aliases.json "$base/aliases.json"
    python3 -I crates/lunarlight-locale/data/regenerate-cldr.py cldr

Unicode releases CLDR under the Unicode License v3. README.md says what the lines hold.
"""

import json
import re
import string
import sys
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


def likely(data, version):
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
    )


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


def main():
    source = Path(sys.argv[1])
    likely_data = json.loads((source / "likelySubtags.json").read_text())
    alias_data = json.loads((source / "aliases.json").read_text())
    version = likely_data["supplemental"]["version"]["_cldrVersion"]
    assert version == alias_data["supplemental"]["version"]["_cldrVersion"]
    here = Path(__file__).parent
    (here / "likely.txt").write_text(likely(likely_data, version))
    (here / "aliases.txt").write_text(aliases(alias_data, version))


if __name__ == "__main__":
    main()
