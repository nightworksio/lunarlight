"""The scripts that run a suite inside a host, which `conforms_in_node!`
drives: python3 -m unittest discover .github/scripts

The test reads the script's stdout and holds it to `it conforms` and
nothing else, so a process the script starts writes its own lines
elsewhere. Lambda's emulator, for one, writes a START, END and REPORT line
of each invocation, which would stand before the verdict.

Each call that starts a process is read, and one whose stdout this cannot
prove is not the script's own is refused: options passed through a
variable or a spread, a `stdio` that is not written out, and a `fork`
that is not silent, which shares the script's stdout by default."""
import pathlib
import re
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[2]

# A call of node:child_process that starts a process. `exec` is a call of
# its own only where nothing is before it, since `pattern.exec(text)` is
# a RegExp's.
CALL = re.compile(r"(?:(?<![\w$.])|(?<=\.)(?=spawn|execFile|fork))"
                  r"(spawnSync|spawn|execFileSync|execFile|execSync|exec|fork)\(")
# The calls whose options follow the command alone, and not its arguments.
COMMANDS = {"exec", "execSync"}
# What a stdout that is the script's own is written as.
OWN = {'"inherit"', "'inherit'", "1", "process.stdout"}


def uncommented(text: str) -> str:
    """`text` with its line comments blanked, so a quote in one is not read
    as a string's; every other character keeps its place. A comment is
    `//` at a line's start or after a space, and followed by one, which no
    regular expression of these scripts writes."""
    return re.sub(r"(?m)(^|(?<=\s))//(\s.*)?$", lambda found: " " * len(found.group(0)), text)


def string_end(text: str, start: int) -> int:
    """The place of the quote that closes the string at `start`."""
    place = start + 1
    while text[place] != text[start]:
        place += 2 if text[place] == "\\" else 1
    return place


def closing(text: str, start: int) -> int:
    """The place of the bracket that closes the one at `start`, past what
    strings and nested brackets hold."""
    depth, place, pairs = 0, start, {"(": ")", "[": "]", "{": "}"}
    while place < len(text):
        char = text[place]
        if char in "\"'`":
            place = string_end(text, place) if char != "`" else closing_template(text, place)
        elif char in pairs:
            depth += 1
        elif char in pairs.values():
            depth -= 1
            if depth == 0:
                return place
        place += 1
    raise ValueError(f"no bracket closes the one at {start}")


def closing_template(text: str, start: int) -> int:
    """The place of the backtick that closes the template at `start`, past
    what its `${…}` hold."""
    place = start + 1
    while text[place] != "`":
        if text.startswith("${", place):
            place = closing(text, place + 1)
        elif text[place] == "\\":
            place += 1
        place += 1
    return place


def parts(text: str) -> list[str]:
    """`text` parted at its commas outside brackets and strings, each part
    stripped, and an empty last one, after a trailing comma, left out."""
    found, start, place = [], 0, 0
    while place < len(text):
        char = text[place]
        if char in "([{\"'`":
            place = closing(text, place) if char in "([{" else (
                closing_template(text, place) if char == "`" else string_end(text, place))
        elif char == ",":
            found.append(text[start:place].strip())
            start = place + 1
        place += 1
    last = text[start:].strip()
    return found + [last] if last else found


def options(name: str, arguments: list[str]) -> str | None:
    """The options of a call of `name` with `arguments`: an object written
    out, None where it has none, and `?` where what holds them cannot be
    read here."""
    if name in COMMANDS:
        given = arguments[1:2]
    elif len(arguments) >= 3:
        given = arguments[2:3]
    elif len(arguments) == 2 and not arguments[1].startswith("["):
        given = arguments[1:2]
    else:
        given = []
    if not given:
        return None
    return given[0] if given[0].startswith("{") else "?"


def stdout(name: str, written: str | None) -> str | None:
    """Why a call of `name` with the options `written` may write to the
    script's stdout, or None where it cannot."""
    if written == "?":
        return "its options are not written out"
    if written is None:
        return "a fork shares the script's stdout" if name == "fork" else None
    written_out = parts(written[1:-1])
    if any(entry.startswith("...") for entry in written_out):
        return "its options spread what is not written out"
    entries = dict(entry.split(":", 1) if ":" in entry else (entry, entry) for entry in written_out)
    entries = {key.strip().strip("\"'"): value.strip() for key, value in entries.items()}
    if "stdio" not in entries:
        if name == "fork" and entries.get("silent") != "true":
            return "a fork that is not silent shares the script's stdout"
        return None
    stdio = entries["stdio"]
    if stdio in OWN:
        return "its stdio is the script's"
    if stdio.startswith("["):
        streams = parts(stdio[1:-1])
        return "its stdout is the script's" if len(streams) > 1 and streams[1] in OWN else None
    if stdio in ('"pipe"', "'pipe'", '"ignore"', "'ignore'"):
        return None
    return "its stdio is not written out"


def unproven(script: str) -> list[str]:
    """Each call in `script` that starts a process whose stdout may be the
    script's, with why."""
    found = []
    script = uncommented(script)
    for call in CALL.finditer(script):
        end = closing(script, call.end() - 1)
        reason = stdout(call.group(1), options(call.group(1), parts(script[call.end():end])))
        if reason:
            found.append(f"{script[call.start():end + 1]}: {reason}")
    return found


class HostScripts(unittest.TestCase):
    def test_a_process_that_writes_to_the_script_s_stdout_is_found(self):
        for call in [
            'spawn("rie", [program], {\n  stdio: ["ignore", "inherit", "inherit"],\n})',
            'spawn(program, [], { stdio: ["ignore", 1, "pipe"] })',
            'spawn(program, [], { stdio: "inherit" })',
            "spawnSync(program, [], { stdio: 'inherit' })",
            'execFileSync(program, ["a"], { stdio: [0, process.stdout, 2] })',
            'execSync("make", { stdio: "inherit" })',
            'child_process.spawn(program, [], { stdio: "inherit" })',
            'fork("./host.mjs")',
            'fork("./host.mjs", [], { cwd })',
        ]:
            with self.subTest(call=call):
                self.assertEqual(len(unproven(call)), 1)

    def test_options_it_cannot_read_are_refused(self):
        for call in [
            "spawn(program, [], options)",
            "spawn(program, options)",
            "spawn(program, [], { ...options })",
            "spawn(program, [], { stdio })",
            "spawn(program, [], { stdio: streams })",
        ]:
            with self.subTest(call=call):
                self.assertEqual(len(unproven(call)), 1)

    def test_a_process_whose_stdout_is_not_the_script_s_passes(self):
        for call in [
            'spawn(program, [], { stdio: ["ignore", 2, "inherit"] })',
            'spawn(program, [], { stdio: ["ignore", "ignore", "pipe"] })',
            'spawn("spin", up, { cwd: home, stdio: ["ignore", "ignore", "inherit"] })',
            'execFileSync("wasm-bindgen", ["--out-dir", `${out}/x`, JSON.parse(wasm)])',
            'execFileSync("cargo", ["build"], { cwd: crate, stdio: ["ignore", "pipe", "inherit"] })',
            'spawn(program, [], { stdio: "pipe" })',
            'fork("./host.mjs", [], { silent: true })',
            'spawn(program, [], {\n  // the script\'s own lines\n  stdio: ["ignore", 2, "inherit"],\n})',
            'spawn(program, [], { env: { ...process.env, A: "b" }, stdio: ["ignore", 2, 2] })',
            "const url = /http:/.exec(said)",
        ]:
            with self.subTest(call=call):
                self.assertEqual(unproven(call), [])

    def test_no_process_a_script_starts_writes_to_its_stdout(self):
        scripts = sorted(ROOT.glob("crates/*/tests/*.mjs"))
        self.assertTrue(scripts)
        for path in scripts:
            with self.subTest(script=str(path.relative_to(ROOT))):
                self.assertEqual(unproven(path.read_text()), [])


if __name__ == "__main__":
    unittest.main()
