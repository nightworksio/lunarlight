"""What `lunarlight-said` adds to a wasm module that takes `lunarlight-secret`
alone, measured: python3 .github/scripts/said_sizes.py

Three modules bind a secret to a host and answer whether it could be: one
says no more, one says why in English, and one says it as the JSON of a
message too. What the second is larger by is the cost of the sentences, and
the third of the JSON. Each is built as locale_sizes.py builds a module.

A second table names the largest functions the last module has and the first
has not, by their size as they are linked, which shows what the arithmetic
of a number of 128 bits weighs there, if anything. Both are written to the
step summary where a job has one.

It needs what locale_sizes.py needs, but for icu4x-datagen."""
import locale_sizes

MOST = 25

BOUND = """use lunarlight_secret::{BoundError, Secret};
use wasm_bindgen::prelude::wasm_bindgen;

fn bound(host: &str) -> Result<Secret<String>, BoundError> {
    let key: Secret<String> = Secret::named("KEY", "not-a-real-key");
    key.only_to([host])
}

#[wasm_bindgen]
"""

# What each module says of a host that is none, beside the crates it takes.
PROBES = {
    "says nothing": (["lunarlight-secret"], """pub fn written(host: &str) -> bool {
    bound(host).is_err()
}
"""),
    "its English": (["lunarlight-secret"], """pub fn written(host: &str) -> Option<String> {
    bound(host).err().map(|error| error.to_string())
}
"""),
    "its English and its JSON": (["lunarlight-secret", "lunarlight-said"], """pub fn written(host: &str) -> Option<String> {
    use lunarlight_said::Says as _;
    bound(host).err().map(|error| format!("{error} {}", error.said().json()))
}
"""),
}


class Reader:
    """The bytes of a wasm module, read in their order."""

    def __init__(self, held: bytes):
        self.held = held
        self.at = 0

    def left(self) -> bool:
        return self.at < len(self.held)

    def take(self, count: int) -> bytes:
        taken = self.held[self.at:self.at + count]
        if len(taken) != count:
            raise ValueError("the module ends within a part of it")
        self.at += count
        return taken

    def number(self) -> int:
        """A number in LEB128, of no more bytes than one of 64 bits has."""
        value = 0
        for at in range(10):
            byte = self.take(1)[0]
            value |= (byte & 0x7F) << (7 * at)
            if byte < 0x80:
                return value
        raise ValueError("a number is longer than any there is")

    def sized(self) -> "Reader":
        return Reader(self.take(self.number()))

    def text(self) -> str:
        return self.take(self.number()).decode()


def imported(section: Reader) -> int:
    """How many functions the import section `section` names, which come
    before the module's own."""
    functions = 0
    for _ in range(section.number()):
        section.text()
        section.text()
        kind = section.take(1)[0]
        if kind == 0:
            section.number()
            functions += 1
        elif kind == 3:
            section.take(2)
        else:
            # A table has a type before its limits, a memory limits alone.
            section.take(1 if kind == 1 else 0)
            for _ in range(1 + (section.number() & 1)):
                section.number()
    return functions


def functions(module: bytes) -> dict[str, int]:
    """The bytes of each function of `module`, by the name its name section
    gives it, two of one name together."""
    held = Reader(module)
    held.take(8)
    before, sizes, names = 0, [], {}
    while held.left():
        kind = held.take(1)[0]
        section = held.sized()
        if kind == 2:
            before = imported(section)
        elif kind == 10:
            sizes = [len(section.sized().held) for _ in range(section.number())]
        elif kind == 0 and section.text() == "name":
            while section.left():
                part, named = section.take(1)[0], section.sized()
                if part == 1:
                    names = {named.number(): named.text() for _ in range(named.number())}
    found: dict[str, int] = {}
    for at, size in enumerate(sizes, before):
        name = names.get(at, f"function {at}")
        found[name] = found.get(name, 0) + size
    return found


def table(rows: list[dict], added: dict[str, int]) -> str:
    lines = ["## What `said` adds where `secret` is taken alone", "",
             "| a refused host | bytes | gzipped | gzipped, more than nothing said | answered |",
             "| --- | ---: | ---: | ---: | --- |"]
    lines += [f"| {row['probe']} | {row['bytes']} | {row['gzipped']} | {row['gzipped'] - rows[0]['gzipped']} "
              f"| {row['written'].replace('|', '&#124;')} |" for row in rows]
    lines += ["", f"The {MOST} largest functions the last has and the first has not, as they are linked:", "",
              "| function | bytes |", "| --- | ---: |"]
    largest = sorted(added.items(), key=lambda one: (-one[1], one[0]))
    lines += [f"| `{name}` | {size} |" for name, size in largest[:MOST]]
    return "\n".join([*lines, ""])


def main() -> None:
    lock = (locale_sizes.ROOT / "Cargo.lock").read_text()
    locale_sizes.run(".github/scripts/wasm-bindgen.sh")
    bindgen = locale_sizes.version(lock, "wasm-bindgen")
    rows, linked = [], []
    for probe, (crates, says) in PROBES.items():
        measured = locale_sizes.module({name: [] for name in crates}, BOUND + says, bindgen, ["not a host"])
        rows.append({"probe": probe, **measured})
        linked.append(functions(locale_sizes.LINKED.read_bytes()))
    added = {name: size for name, size in linked[-1].items() if name not in linked[0]}
    locale_sizes.written(table(rows, added))


if __name__ == "__main__":
    main()
