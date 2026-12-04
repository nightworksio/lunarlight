#!/usr/bin/env python3
"""Writes locales.txt beside it, and the plural vectors, from a release of CLDR.

    json=https://raw.githubusercontent.com/unicode-org/cldr-json/49.0.0/cldr-json/cldr-core
    cldr="$(mktemp -d)"
    for file in scriptMetadata supplemental/{plurals,ordinals,likelySubtags,parentLocales}; do
        curl -sSf "$json/$file.json" -o "$cldr/$(basename "$file").json"
    done
    curl -sSf https://registry.npmjs.org/cldr-numbers-full/-/cldr-numbers-full-49.0.0.tgz | tar -xz -C "$cldr"
    python3 -I crates/lunarlight-messageformat/data/regenerate.py "$cldr"

CLDR is under the Unicode License V3, which is in LICENSE.txt. README.md says what the lines hold.
"""

import json
import re
import sys
from pathlib import Path

HERE = Path(__file__).parent
VECTORS = HERE.parents[2] / "vectors/messageformat/plural"


def supplemental(directory, name):
    return json.loads((directory / f"{name}.json").read_text())["supplemental"]


def rules(entry):
    """Each category of a language, with its rule and its samples, whole numbers first."""
    for name, text in entry.items():
        rule, *samples = text.split("@")
        numbers = [
            number
            for sample in samples
            for number in sample.split(" ", 1)[1].replace("~", ", ").replace("…", "").split(", ")
            if number.strip() and "c" not in number
        ]
        yield name.removeprefix("pluralRule-count-"), rule.strip(), [number.strip() for number in numbers][:8]


def compact(rule):
    return rule.replace(" and ", "&").replace(" or ", "|").replace(" ", "")


def plurals(kind, languages, parents):
    """A line for each set of rules, with the languages that have it."""
    lines = {}
    for language, entry in languages.items():
        if entry == languages.get(language.split("-")[0]) and "-" in language:
            continue
        line = ";".join(
            f"{name} {numbers[0]} {compact(rule)}".strip() for name, rule, numbers in rules(entry)
        )
        children = [tag for tag, parent in parents.items() if parent == language and "-" in parent]
        lines.setdefault(line, []).extend(tag.lower() for tag in [language, *children])
    return [f"{kind};{' '.join(sorted(tags))};{line}" for line, tags in lines.items() if line != "other 0"]


def vector(kind, languages):
    """Every sample CLDR gives, one language to a line."""
    answers = {
        language: {number: name for name, _, numbers in rules(entry) for number in numbers}
        for language, entry in languages.items()
        if language != "und"
    }
    asked = {language: list(numbers) for language, numbers in answers.items()}

    def lines(values):
        return ",\n".join(f"      {json.dumps(key)}: {json.dumps(value)}" for key, value in values.items())

    (VECTORS / f"{kind}.json").write_text(
        f'{{\n  "component": "messageformat",\n  "case": "plural/{kind}",\n'
        f'  "input": {{\n    "{kind}": {{\n{lines(asked)}\n    }}\n  }},\n'
        f'  "expect": {{\n    "ok": {{\n{lines(answers)}\n    }}\n  }}\n}}\n'
    )


def directions(directory):
    """The scripts written from right to left, and the tags without a script that are."""
    metadata = json.loads((directory / "scriptMetadata.json").read_text())["scriptMetadata"]
    scripts = sorted(script for script, about in metadata.items() if about["rtl"] == "YES")
    likely = {
        tag: full.split("-")[1] in scripts
        for tag, full in supplemental(directory, "likelySubtags")["likelySubtags"].items()
        if not tag.startswith("und") and not any(len(part) == 4 for part in tag.split("-"))
    }
    differ = {tag: rtl for tag, rtl in likely.items() if rtl != likely.get(tag.split("-")[0], False) or "-" not in tag}
    return [
        f"rtl-script;{' '.join(scripts).lower()}",
        f"rtl;{' '.join(sorted(tag.lower() for tag, rtl in differ.items() if rtl))}",
        f"ltr;{' '.join(sorted(tag.lower() for tag, rtl in differ.items() if not rtl and '-' in tag))}",
    ]


def percents(directory):
    """Where a percent sign goes, and which, in a language's own digits. Most write `0%`."""
    patterns = {}
    for locale in sorted(directory.iterdir()):
        numbers = json.loads((locale / "numbers.json").read_text())["main"][locale.name]["numbers"]
        system = numbers["defaultNumberingSystem"]
        if f"percentFormats-numberSystem-{system}" not in numbers:
            system = "latn"
        pattern = numbers[f"percentFormats-numberSystem-{system}"]["standard"].split(";")[0]
        sign = numbers[f"symbols-numberSystem-{system}"]["percentSign"]
        patterns[locale.name.lower()] = re.sub("[#,0.]+", "0", pattern).replace("%", sign)
    lines = {}
    for tag, pattern in patterns.items():
        language, *rest = tag.split("-")
        if [len(part) for part in rest] in ([], [2]) and pattern != (patterns[language] if rest else "0%"):
            lines.setdefault(pattern, []).append(tag)
    return [f"percent;{' '.join(tags)};{pattern}" for pattern, tags in lines.items()]


def main():
    directory = Path(sys.argv[1])
    parents = supplemental(directory, "parentLocales")["parentLocales"]["parentLocale"]
    lines = []
    for kind, name in (("cardinal", "plurals"), ("ordinal", "ordinals")):
        data = supplemental(directory, name)
        languages = data[f"plurals-type-{kind}"]
        lines += plurals(kind, languages, parents)
        vector(kind, languages)
    lines += directions(directory)
    lines += percents(directory / "package/main")
    text = "\n".join([f"cldr;{data['version']['_cldrVersion']}", *lines])
    (HERE / "locales.txt").write_text(f"{text}\n")


if __name__ == "__main__":
    main()
