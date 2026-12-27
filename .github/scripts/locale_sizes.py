"""What formatting in a few languages adds to a wasm module, measured:
python3 .github/scripts/locale_sizes.py [<language>...]

One module of `lunarlight-messageformat` is built for each part of a
locale's data it can carry, and for each of a growing list of languages:
the first, the first two, the first four and so on, and every language ICU4X
has. Each is built and shrunk as bindings/wasm/build.sh builds an engine's,
and asked to write a number in its last language, so a module that lost its
data is seen. The last modules are the ones an application is meant to build: numbers and
lists in every language, and dates in the few it names, as date_languages.py
makes their data. Each is held to its budget, and a program that asks one for
the dates of a language it was not given has to fail to build. The sizes are
written as a table, and to the step summary where a job has one.

locale-sizes.yml runs it. It needs the
wasm32-unknown-unknown target, node, the wasm-bindgen of the version in
Cargo.lock and the pinned wasm-opt. It installs the icu4x-datagen of the
version ICU4X is at in Cargo.lock where the PATH has another, which
downloads CLDR's data."""
import gzip
import json
import os
import pathlib
import re
import shutil
import subprocess
import sys

import date_languages

ROOT = pathlib.Path(__file__).resolve().parents[2]
WORK = ROOT / "target/locale-sizes"
LOCK = "Cargo.lock"
# The module as cargo links it, before anything shrinks it.
LINKED = WORK / "target/wasm32-unknown-unknown/release/locale_sizes.wasm"
LANGUAGES = ["en", "nl", "de", "fr", "ar", "ja"]
EVERY = "every language"

DATED = "numbers, lists, dates"

# Each part of a locale's data, with the features of the crate that carry
# it. The plural rules are the crate's own table, whatever the languages.
PARTS = {
    "numbers": ["numbers"],
    "numbers, lists": ["numbers", "lists"],
    DATED: ["numbers", "lists", "dates"],
}

# The modules with the dates of a few languages, each with the most bytes it is,
# gzipped: its size and 5% more, as bindings/wasm/vectors.sh has a budget for
# every engine's. One is raised on purpose, in the change that needs it.
FEW = "numbers, lists; dates of these"
BUDGETS = {
    ("en", "nl"): 198_000,
    ("en", "nl", "de", "fr", "ar", "ja"): 208_000,
}

# As bindings/wasm/build.sh has them: small rather than fast.
PROFILE = {
    "CARGO_PROFILE_RELEASE_OPT_LEVEL": "z",
    "CARGO_PROFILE_RELEASE_LTO": "true",
    "CARGO_PROFILE_RELEASE_CODEGEN_UNITS": "1",
    "CARGO_PROFILE_RELEASE_DEBUG": "false",
    "CARGO_PROFILE_RELEASE_STRIP": "false",
}
OPTIMIZER = [
    "-O1", "--duplicate-function-elimination", "--remove-unused-module-elements",
    "--enable-bulk-memory", "--enable-multivalue", "--enable-mutable-globals",
    "--enable-nontrapping-float-to-int", "--enable-reference-types", "--enable-sign-ext",
]

PROBE = """use lunarlight_messageformat::{Arguments, Formatter, Message, Syntax};
use wasm_bindgen::prelude::wasm_bindgen;

#[wasm_bindgen]
pub fn written(language: &str, message: &str, count: i32) -> Option<String> {
    let message = Message::parse(message, Syntax::Two).ok()?;
    let arguments = Arguments::new()
        .with("count", i64::from(count))
        .with("day", "2026-01-02");
    let formatter = Formatter::new(language.parse().ok()?);
    Some(formatter.format(&message, &arguments).to_string())
}
"""


def version(lock: str, name: str) -> str:
    """The version of the package `name` in the lockfile `lock`."""
    found = re.search(rf'^name = "{re.escape(name)}"\nversion = "([^"]+)"$', lock, re.MULTILINE)
    if found is None:
        raise SystemExit(f"locale-sizes: Cargo.lock names no {name}")
    return found[1]


def known(asked: list[str]) -> list[str]:
    """The languages of LANGUAGES that `asked` names, in the order asked, or
    all of them where it names none: each the list's own name, and never the
    argument, as it goes into a command and into the name of a directory."""
    if none := [language for language in asked if language not in LANGUAGES]:
        raise SystemExit(f"locale-sizes: {len(none)} of the languages asked for are none of {', '.join(LANGUAGES)}")
    chosen = [language for one in asked for language in LANGUAGES if language == one]
    return list(dict.fromkeys(chosen)) or LANGUAGES


def growing(languages: list[str]) -> list[list[str]]:
    """The first of `languages`, the first two, the first four and so on,
    and all of them."""
    counts = {len(languages)}
    count = 1
    while count < len(languages):
        counts.add(count)
        count *= 2
    return [languages[:count] for count in sorted(counts)]


def manifest(crates: dict[str, list[str]], bindgen: str) -> str:
    """The manifest of a module over `crates` of the repository, each with
    its features: a workspace of its own, so nothing of it is in the
    repository's."""
    paths = [f"{name} = {{ path = {json.dumps(str(ROOT / 'crates' / name))}, features = {json.dumps(features)} }}"
             for name, features in crates.items()]
    return "\n".join([
        "[package]", 'name = "locale-sizes"', 'version = "0.0.0"', 'edition = "2024"', "publish = false", "",
        "[lib]", 'crate-type = ["cdylib"]', "",
        "[dependencies]", *paths,
        f'wasm-bindgen = "={bindgen}"', "",
        "[workspace]", "",
    ])


def table(rows: list[dict]) -> str:
    """The sizes, a row for each module, with what a language adds to the
    module of the same parts before it."""
    lines = ["| data | languages | bytes | gzipped | gzipped, for each language more | written in the last |",
             "| --- | --- | ---: | ---: | ---: | --- |"]
    before = None
    for row in rows:
        grown = before is not None and before["part"] == row["part"] and row["languages"]
        each = round((row["gzipped"] - before["gzipped"]) / (len(row["languages"]) - len(before["languages"]))) if grown else None
        lines.append(f"| {row['part']} | {', '.join(row['languages']) or EVERY} | {row['bytes']} | {row['gzipped']} "
                     f"| {'' if each is None else each} | {row['written']} |")
        before = row
    return "\n".join(["## What a language adds to a wasm module", "", *lines, ""])


def run(*command: str, cwd: pathlib.Path = ROOT, stderr: int | None = None, **env: str) -> str:
    """What `command` writes to its standard output. It has to pass. What it
    writes to its standard error is shown, or kept for whoever hands `stderr`
    a pipe."""
    done = subprocess.run(command, cwd=cwd, env={**os.environ, **env}, stdout=subprocess.PIPE, stderr=stderr,
                          text=True, check=True)
    return done.stdout


def data(languages: list[str]) -> pathlib.Path:
    """ICU4X's data for `languages` alone, as the code its crates are built
    with in place of their own."""
    out = WORK / "data" / "-".join(languages)
    run("icu4x-datagen", "--markers", "all", "--locales", *languages, "--format", "baked", "--overwrite",
        "--out", str(out))
    return out


def module(crates: dict[str, list[str]], source: str, bindgen: str, asked: list, *,
           stderr: int | None = None, **env: str) -> dict:
    """The module of the Rust `source` over `crates`, built, shrunk and
    measured, with what its function `written` answers to `asked`."""
    probe = WORK / "probe"
    (probe / "src").mkdir(parents=True, exist_ok=True)
    (probe / "Cargo.toml").write_text(manifest(crates, bindgen))
    (probe / "src/lib.rs").write_text(source)
    # The versions the repository is built with, whatever is newest.
    shutil.copyfile(ROOT / LOCK, probe / LOCK)
    run("cargo", "build", "--release", "--target", "wasm32-unknown-unknown", cwd=probe, stderr=stderr,
        **PROFILE, CARGO_TARGET_DIR=str(WORK / "target"), **env)
    out = WORK / "module"
    shutil.rmtree(out, ignore_errors=True)
    run("wasm-bindgen", "--target", "nodejs", "--remove-name-section", "--remove-producers-section",
        "--out-dir", str(out), "--out-name", "module", str(LINKED))
    shrunk = out / "module_bg.wasm"
    run("wasm-opt", *OPTIMIZER, str(shrunk), "-o", str(shrunk))
    script = f"console.log(require({json.dumps(str(out / 'module.js'))}).written(...{json.dumps(asked)}))"
    held = shrunk.read_bytes()
    return {"bytes": len(held), "gzipped": len(gzip.compress(held, 9)), "written": run("node", "-e", script).strip()}


def built(part: str, languages: list[str], bindgen: str) -> dict:
    """The module of `part` for `languages`, or for every one where there is
    none, built and measured."""
    env = {"ICU4X_DATA_DIR": str(data(languages))} if languages else {}
    asked = [languages[-1] if languages else "nl", "{$count :number}", 1234567]
    measured = module({"lunarlight-messageformat": PARTS[part]}, PROBE, bindgen, asked, **env)
    return {"part": part, "languages": languages, **measured}


def asking(languages: list[str]) -> str:
    """The probe, asking for the dates of `languages` where it is built."""
    return f"{PROBE}\nlunarlight_messageformat::dates_in!({', '.join(map(json.dumps, languages))});\n"


def split(languages: list[str], bindgen: str) -> dict:
    """The module with numbers and lists in every language and the dates of
    `languages`, asked for a date in the last of them, and for a number in a
    language it has no dates of."""
    env = date_languages.made(WORK / "data" / f"dates-{'-'.join(languages)}", languages)
    features = {"lunarlight-messageformat": PARTS[DATED]}
    dated = module(features, asking(languages), bindgen, [languages[-1], "{$day :date}", 0], **env)
    other = module(features, asking(languages), bindgen, ["pt", "{$count :number}", 1234567], **env)
    if other["written"] != "1.234.567":
        raise SystemExit(f"locale-sizes: a number in a language with no dates is written {other['written']!r}")
    refused(languages, bindgen, env)
    return {"part": FEW, "languages": languages, **dated}


def refused(languages: list[str], bindgen: str, env: dict[str, str]) -> None:
    """Holds a program that asks for the dates of a language beside
    `languages` to failing where it is built, naming the language."""
    try:
        module({"lunarlight-messageformat": PARTS[DATED]}, asking([*languages, "pt"]), bindgen, [],
               stderr=subprocess.PIPE, **env)
    except subprocess.CalledProcessError as failed:
        if "this build carries no dates in pt" in failed.stderr:
            return
        raise SystemExit(f"locale-sizes: the build failed for another reason:\n{failed.stderr}") from failed
    raise SystemExit("locale-sizes: a build with no dates in pt took a program that asks for them")


def over(rows: list[dict]) -> list[str]:
    """What is said of each module past its budget."""
    return [f"locale-sizes: dates in {', '.join(row['languages'])}: {row['gzipped']} bytes gzipped, of {most}"
            for row in rows if row["part"] == FEW and row["gzipped"] > (most := BUDGETS[tuple(row["languages"])])]


def tools(lock: str) -> None:
    """Holds the tools to the versions of the lockfile, and installs the
    generator of ICU4X's data where it is not there."""
    run(".github/scripts/wasm-bindgen.sh")
    wanted = version(lock, "icu_datetime_data")
    held = shutil.which("icu4x-datagen") and run("icu4x-datagen", "--version")
    if wanted not in (held or "").split():
        run("cargo", "install", "--locked", "icu4x-datagen", "--version", wanted)


def written(text: str) -> None:
    """Writes `text`, and to the step summary where a job has one."""
    print(text)
    if summary := os.environ.get("GITHUB_STEP_SUMMARY"):
        with open(summary, "a", encoding="utf-8") as file:
            file.write(text)


def main() -> None:
    languages = known(sys.argv[1:])
    lock = (ROOT / LOCK).read_text()
    tools(lock)
    bindgen = version(lock, "wasm-bindgen")
    rows = [built(part, some, bindgen) for part in PARTS for some in [*growing(languages), []]]
    rows += [split(list(some), bindgen) for some in BUDGETS]
    written(table(rows))
    if past := over(rows):
        raise SystemExit("\n".join(past))


if __name__ == "__main__":
    main()
