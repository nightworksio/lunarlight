#!/usr/bin/env python3
"""Writes locales.txt beside it, and the plural vectors, from a release of CLDR.

    json=https://raw.githubusercontent.com/unicode-org/cldr-json/49.0.0/cldr-json/cldr-core
    cldr="$(mktemp -d)"
    for file in supplemental/{plurals,ordinals,parentLocales}; do
        curl -sSf "$json/$file.json" -o "$cldr/$(basename "$file").json"
    done
    curl -sSf https://registry.npmjs.org/cldr-numbers-full/-/cldr-numbers-full-49.0.0.tgz | tar -xz -C "$cldr"
    python3 -I crates/lunarlight-messageformat/data/regenerate.py "$cldr"

How a locale writes a number and a list is written by icu.py, from the data ICU4X compiles, which
the crate writes them with; this keeps those lines as they are. Run icu.py after this once ICU4X's
data is of the same release.

CLDR is under the Unicode License V3, which is in LICENSE.txt. README.md says what the lines hold.
"""

import json
import re
import sys
from pathlib import Path

HERE = Path(__file__).parent
# The kinds of the lines icu.py writes.
ICU = ("digits", "number", "and", "or", "unit")
VECTORS = HERE.parents[2] / "vectors/messageformat/plural"


def supplemental(directory, name):
    return json.loads((directory / f"{name}.json").read_text())["supplemental"]


# The most samples of each kind a category keeps, of the nineteen CLDR gives at most.
MOST = 8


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


def samples(text):
    """CLDR's `@integer` and `@decimal` samples of a category, each a list of its entries, a
    number or a range `first~last`, and whether CLDR's list goes on: where it ends in `…`, or
    where an entry is left out. An entry written with an exponent, as `1c6`, is left out, since a
    number of a message has none, and so is every entry past the first `MOST`."""
    _, *written = text.split("@")
    found = {"integer": ([], False), "decimal": ([], False)}
    for sample in written:
        kind, _, body = sample.partition(" ")
        entries = [entry.strip() for entry in body.split(",") if entry.strip()]
        goes_on = "…" in entries
        entries = [entry for entry in entries if entry != "…"]
        kept = [entry for entry in entries if "c" not in entry and "e" not in entry]
        for entry in kept:
            assert re.fullmatch(r"\d+(\.\d+)?(~\d+(\.\d+)?)?", entry), entry
        goes_on = goes_on or len(kept) < len(entries) or len(kept) > MOST
        found[kind] = (kept[:MOST], goes_on)
    return found


def written(listed):
    """Samples of one kind as a field writes them: the entries with commas between them, and `…`
    after them where CLDR's list goes on."""
    entries, goes_on = listed
    return ",".join(entries) + ("…" if goes_on else "")


def category(name, rule, text):
    """A category as a line writes it: its name, its samples, and its rule."""
    found = samples(text)
    field = f"{written(found['integer'])}/{written(found['decimal'])}"
    return f"{name} {field} {compact(rule)}".strip()


def compact(rule):
    return rule.replace(" and ", "&").replace(" or ", "|").replace(" ", "")


def plurals(kind, languages, parents):
    """A line for each set of rules, with the languages that have it. A language that has the
    rules of `und` has no line of its own: a locale on no line is answered by `und`'s."""
    lines = {}
    for language, entry in languages.items():
        if entry == languages.get(language.split("-")[0]) and "-" in language:
            continue
        line = ";".join(
            category(name.removeprefix("pluralRule-count-"), text.split("@")[0].strip(), text)
            for name, text in entry.items()
        )
        children = [tag for tag, parent in parents.items() if parent == language and "-" in parent]
        lines.setdefault(line, []).extend(tag.lower() for tag in [language, *children])
    fallback = next(line for line, tags in lines.items() if "und" in tags)
    lines[fallback] = [tag for tag in lines[fallback] if tag == "und" or "-" in tag]
    return [f"{kind};{' '.join(sorted(tags))};{line}" for line, tags in lines.items()]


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


def sample_vector(kind, languages):
    """The samples of every language CLDR has rules for, as `PluralRules::samples` gives them."""
    answers = {}
    for language, entry in languages.items():
        answers[language] = {}
        for name, text in entry.items():
            found = samples(text)
            answers[language][name.removeprefix("pluralRule-count-")] = {
                "integers": found["integer"][0],
                "more_integers": found["integer"][1],
                "decimals": found["decimal"][0],
                "more_decimals": found["decimal"][1],
            }
    text = {
        "component": "messageformat",
        "case": f"plural/samples-{kind}",
        "input": {"plural_samples": {kind: list(answers)}},
        "expect": {"ok": {kind: answers}},
    }
    (VECTORS / f"samples-{kind}.json").write_text(json.dumps(text, indent=2, ensure_ascii=False) + "\n")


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
        sample_vector(kind, languages)
    lines += percents(directory / "package/main")
    kept = [line for line in (HERE / "locales.txt").read_text().splitlines() if line.split(";")[0] in ICU]
    text = "\n".join([f"cldr;{data['version']['_cldrVersion']}", *lines, *kept])
    (HERE / "locales.txt").write_text(f"{text}\n")


if __name__ == "__main__":
    main()
