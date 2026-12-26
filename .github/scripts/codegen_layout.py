"""Writes the lines lunarlight-codegen's two layouts are held to, each as its formatter writes it:

    python3 .github/scripts/codegen_layout.py [--check] [<file>]

The generator writes Rust as rustfmt does and TypeScript as Prettier does, and the crate's tests
and the TypeScript package's hold both layouts to the file this writes,
crates/lunarlight-codegen/tests/fixtures/layout.json. A case of it is a type as wide as a schema's
names make it, in a place the generator writes one, and the lines the formatter breaks it into.

A model of each layout is here, and says the lines it expects before the formatter is asked. A
type is swept over every width its layout can turn at, and the widths each side of a turn are
kept: the last the formatter wrote one way and the first it wrote the next. So the file holds the
edges, a few hundred cases of the thousands asked, and each is the formatter's own answer. A width
the formatter writes another way than the model is no case of the file. UNHELD names each, and one
it does not name is an error, as is any other case the two disagree on.

rustfmt is the one on the path, which is the pinned toolchain's from inside the repository, and
Prettier the TypeScript packages'. RUSTFMT and PRETTIER are the versions the file is made with, and
either at another version is refused: a layout is a version's, so a newer formatter arrives with
the file it writes. With --check nothing is written, and the exit status is 1 where the file is
not what would be, each case that differs named. It is 2 where the file could not be made."""
import argparse
import json
import pathlib
import re
import subprocess
import sys
import tempfile
from collections.abc import Callable
from typing import Any, NamedTuple

ROOT = pathlib.Path(__file__).resolve().parents[2]
FIXTURE = ROOT / "crates/lunarlight-codegen/tests/fixtures/layout.json"
# The formatters the file is made with. test_codegen_layout.py holds Prettier's to the one
# packages/ts/pnpm-lock.yaml installs; rustfmt's is the one of rust-toolchain.toml's toolchain.
RUSTFMT = "1.10.0"
PRETTIER = "3.10.3"
PRETTIER_PROGRAM = ROOT / "packages/ts/node_modules/.bin/prettier"
# The columns each formatter keeps a line within, and the step it indents by.
RUST_WIDTH = 100
TS_WIDTH = 80
RUST_STEP = "    "
TS_STEP = "  "
# The files a formatter is handed at once, so that no command outgrows what a system lets one be.
BATCH = 400

Formatter = Callable[[list[str]], list[str]]


class Refused(Exception):
    """The file cannot be made: a formatter is another version, or wrote what no model says."""


# ---------------------------------------------------------------------------------------- Rust

class Ty(NamedTuple):
    """A Rust type: a name, a generic of `head` over `parts`, or a tuple of `parts`."""
    head: str
    parts: tuple = ()
    is_tuple: bool = False

    def flat(self) -> str:
        """The type on one line. A tuple of one keeps its comma."""
        inner = ", ".join(part.flat() for part in self.parts)
        if self.is_tuple:
            return f"({inner},)" if len(self.parts) == 1 else f"({inner})"
        return f"{self.head}<{inner}>" if self.parts else self.head

    def tight(self) -> bool:
        """Whether no tuple within is wider than rustfmt writes one on a line."""
        wide = self.is_tuple and len(self.parts) > 1 and len(", ".join(part.flat() for part in self.parts)) > 60
        return not wide and all(part.tight() for part in self.parts)

    def written(self) -> object:
        """The type as a case of the file holds it."""
        if self.is_tuple:
            return {"tuple": [part.written() for part in self.parts]}
        if not self.parts:
            return self.head
        return {"generic": self.head, "parts": [part.written() for part in self.parts]}


def generic(head: str, *parts: Ty) -> Ty:
    return Ty(head, parts)


def tupled(*parts: Ty) -> Ty:
    return Ty("", parts, True)


def broken(ty: Ty, indent: int, offset: int, suffix: str) -> list[str]:
    """The lines of `ty` where its first starts at column `offset`, that line without its
    indentation and each other indented whole. `suffix` follows the last on its line. A tuple that
    is all a type or a tuple holds is opened on the line of what holds it."""
    flat = ty.flat()
    if not ty.parts or (offset + len(flat) + len(suffix) <= RUST_WIDTH and ty.tight()):
        return [flat + suffix]
    opened, closed = ("(", ")") if ty.is_tuple else (ty.head + "<", ">")
    within = ty
    while len(within.parts) == 1 and within.parts[0].is_tuple:
        closed = ")" + ("," if within.is_tuple else "") + closed
        opened += "("
        within = within.parts[0]
    lines = [opened]
    for part in within.parts:
        inner = broken(part, indent + 4, indent + 4, ",")
        lines += [" " * (indent + 4) + inner[0], *inner[1:]]
    return [*lines, " " * indent + closed + suffix]


def fits(lines: list[str]) -> bool:
    return all(len(line) <= RUST_WIDTH for line in lines)


def assigned(lead: str, ty: Ty, indent: int, suffix: str) -> list[str]:
    """`lead`, a space and `ty`, as rustfmt lays out what follows a `:` or a `=`: on the line of
    the lead where that fits, on the next where it fits there alone or unbroken, and as it is
    where neither does."""
    first = " " * indent + lead
    same = broken(ty, indent, len(first) + 1, suffix)
    same = [f"{first} {same[0]}", *same[1:]]
    if len(same) == 1 and fits(same):
        return same
    below = broken(ty, indent + 4, indent + 4, suffix)
    below = [" " * (indent + 4) + below[0], *below[1:]]
    if fits(below) and (not fits(same) or len(below) == 1):
        return [first, *below]
    return same if fits(same) else [f"{first} {ty.flat()}{suffix}"]


def variant(name: str, ty: Ty) -> list[str]:
    """The variant `name` of the one field `ty`, in an enum."""
    one = f"{RUST_STEP}{name}({ty.flat()}),"
    if len(one) <= RUST_WIDTH and ty.tight():
        return [one]
    inner = broken(ty, 8, 8, ",")
    lines = [f"{RUST_STEP}{name}(", RUST_STEP * 2 + inner[0], *inner[1:], f"{RUST_STEP}),"]
    return lines if fits(lines) else [one]


def wrapped(name: str, ty: Ty) -> list[str]:
    """The struct `name` of the one field `ty`, which has no name. rustfmt lets the field's line
    be a column wider than any other, and writes two spaces after its `pub` where the type is
    broken."""
    one = f"pub struct {name}(pub {ty.flat()});"
    if len(one) <= RUST_WIDTH and ty.tight():
        return [one]
    opened = f"pub struct {name}("
    inner = broken(ty, 4, 7, ",")
    if len(inner) == 1:
        return [opened, f"{RUST_STEP}pub {inner[0]}", ");"] if len(inner[0]) <= RUST_WIDTH - 7 else [one]
    inner = broken(ty, 4, 9, ",")
    lines = [opened, f"{RUST_STEP}pub  {inner[0]}", *inner[1:], ");"]
    return lines if fits(lines) else [one]


def attribute(levels: int, kind: str, said: str) -> list[str]:
    """`#[serde(said)]` on what is of `kind`, `levels` deep. A field's has a column less than an
    item's."""
    whole = f"#[serde({said})]"
    most = RUST_WIDTH if kind == "item" else RUST_WIDTH - 1
    return [whole] if 4 * levels + len(whole) <= most else ["#[serde(", RUST_STEP + said, ")]"]


def derive(traits: list[str]) -> list[str]:
    """`#[derive(traits)]`: on a line, its traits on a line, or a trait to a line."""
    together = ", ".join(traits)
    whole = f"#[derive({together})]"
    if len(whole) <= RUST_WIDTH - 4:
        return [whole]
    if 4 + len(together) <= RUST_WIDTH:
        return ["#[derive(", f"{RUST_STEP}{together},", ")]"]
    return ["#[derive(", *(f"{RUST_STEP}{each}," for each in traits), ")]"]


PARTS = re.compile(r"\d+|\D")


def placed(part: str) -> tuple:
    """Where a part of a name stands among others: `_` before all else, and digits where a zero
    would stand, by their number."""
    if part.isdecimal():
        digits = part.lstrip("0")
        return ord("0"), len(digits), digits
    return (-1 if part == "_" else ord(part)),


def version(name: str) -> tuple:
    """What rustfmt orders the names of a `use` by: its parts, each a run of digits or one other
    character, and then, of two that differ in their zeros alone, the one with more first."""
    parts = PARTS.findall(name)
    return [placed(part) for part in parts], [-len(part) for part in parts if part.isdecimal()]


# ---------------------------------------------------------------------------------- TypeScript

ATOM, UNION, MAP, LIST, TUPLE = "atom", "union", "map", "list", "tuple"
KEY = "[key: string]:"


class Type(NamedTuple):
    """A TypeScript type: an atom's text, a union's or a tuple's types, or what a map or a list
    is of."""
    kind: str
    of: Any

    def flat(self) -> str:
        """The type on one line."""
        if self.kind == ATOM:
            return self.of
        if self.kind == UNION:
            return " | ".join(each.flat() for each in self.of)
        if self.kind == MAP:
            return f"{{ {KEY} {self.of.flat()} }}"
        if self.kind == TUPLE:
            return f"[{', '.join(each.flat() for each in self.of)}]"
        return f"({self.of.flat()})[]" if self.of.kind == UNION else f"{self.of.flat()}[]"

    def simple(self) -> bool:
        """Whether it is a name or a list of one."""
        return self.kind == ATOM or (self.kind == LIST and self.of.kind == ATOM)

    def inline(self) -> bool:
        """Whether a union holds it on a line of its own: what is simple, a map of it or a
        tuple of it."""
        if self.kind == MAP:
            return self.of.simple()
        if self.kind == TUPLE:
            return all(each.simple() for each in self.of)
        return self.simple()

    def written(self) -> object:
        """The type as a case of the file holds it."""
        if self.kind == ATOM:
            return self.of
        if self.kind in (UNION, TUPLE):
            return {self.kind: [each.written() for each in self.of]}
        return {self.kind: self.of.written()}


NULL = Type(ATOM, "null")


class Place(NamedTuple):
    """Where a type is written: after `lead`, which ends with `=` or `:`, `indent` columns in,
    in an alias or in a member."""
    lead: str
    indent: int
    alias: bool

    def pad(self) -> str:
        return " " * self.indent

    def deeper(self) -> str:
        return " " * (self.indent + 2)


def kept(place: Place, ty: Type) -> list[str] | None:
    """A type Prettier has nowhere to break: an alias goes to the next line and a member stays.
    What it does with a member whose key is in brackets is not held."""
    if place.alias:
        return [place.pad() + place.lead, f"{place.deeper()}{ty.flat()};"]
    return None if place.lead.startswith("[") else [f"{place.pad()}{place.lead} {ty.flat()};"]


def braced(place: Place, ty: Type, closing: str) -> list[str] | None:
    """The map `ty`, its one member on a line between the braces."""
    inner = laid(Place(KEY, place.indent + 2, False), ty.of)
    return None if inner is None else [f"{place.pad()}{place.lead} {{", *inner, place.pad() + closing]


def barred(place: Place, ty: Type) -> list[str] | None:
    """The union `ty` on the line after its lead, or a type to a line, each after a bar."""
    if not all(each.inline() for each in ty.of):
        return None
    below = f"{place.deeper()}{ty.flat()};"
    if len(below) <= TS_WIDTH:
        return [place.pad() + place.lead, below]
    lines = [f"{place.deeper()}| {each.flat()}" for each in ty.of]
    lines[-1] += ";"
    if any(len(line) > TS_WIDTH for line in lines) and not all(each.simple() for each in ty.of):
        return None
    return [place.pad() + place.lead, *lines]


def united(place: Place, ty: Type) -> list[str] | None:
    """A union. One of a single type and `null` is that type's layout with ` | null` after it."""
    held = [each for each in ty.of if each != NULL]
    if len(held) != 1:
        return barred(place, ty)
    if held[0].kind == MAP:
        return braced(place, held[0], "} | null;") if ty.of == (held[0], NULL) else None
    if held[0].kind == ATOM:
        return kept(place, ty)
    return barred(place, ty) if held[0].simple() else None


def arrayed(place: Place, ty: Type) -> list[str] | None:
    """A list: one of a union breaks inside its parentheses, and one of a name has no break."""
    if ty.of.kind == ATOM:
        return kept(place, ty)
    if ty.of.kind != UNION:
        return None
    below = place.deeper() + ty.of.flat()
    inner = [below] if len(below) <= TS_WIDTH else [f"{place.deeper()}| {each.flat()}" for each in ty.of.of]
    return [f"{place.pad()}{place.lead} (", *inner, f"{place.pad()})[];"]


def listed(place: Place, ty: Type) -> list[str]:
    """A tuple, a type to a line."""
    return [f"{place.pad()}{place.lead} [", *(f"{place.deeper()}{each.flat()}," for each in ty.of), f"{place.pad()}];"]


BREAKS = {
    ATOM: kept,
    UNION: united,
    MAP: lambda place, ty: braced(place, ty, "};"),
    LIST: arrayed,
    TUPLE: listed,
}


def laid(place: Place, ty: Type) -> list[str] | None:
    """The lines of `ty` at `place`, then `;`, or None where Prettier lays it out by a rule this
    does not hold, which the generator writes under `// prettier-ignore`."""
    one = f"{place.pad()}{place.lead} {ty.flat()};"
    return [one] if len(one) <= TS_WIDTH else BREAKS[ty.kind](place, ty)


def either(lead: str, held: str) -> list[str]:
    """The alias of an open type: `held` after `lead`, or on the next line."""
    one = f"{lead} {held};"
    return [one] if len(one) <= TS_WIDTH else [lead, f"{TS_STEP}{held};"]


# --------------------------------------------------------------------------------- the cases

class Asked(NamedTuple):
    """One thing a formatter is asked: the case the file holds of it, the file the formatter is
    handed, what the model says it makes of that, the shape a sweep tells its turns by, and
    whether the file holds it where it is no sweep's."""
    case: dict
    source: str
    expected: str
    shape: tuple = ()
    held: bool = True


class Run(NamedTuple):
    """Cases asked together. A sweep keeps those each side of a turn, and passes over a width the
    formatter writes another way. Any other keeps those marked, and the formatter writes every one
    of them as the model does."""
    asked: list
    swept: bool = False


def text(lines: list[str]) -> str:
    return "\n".join(lines) + "\n"


def inside(opened: str, lines: list[str]) -> list[str]:
    return [opened, *lines, "}"]


STRING = "::std::string::String"
OPTION, BOX, VEC = "::std::option::Option", "::std::boxed::Box", "::std::vec::Vec"
BTREE = "::std::collections::BTreeMap"


# The shapes more than one table names, each by the words a case of the file is named with.
A_NAME, A_MAP = "a name", "a map"
AN_OPTION_OF_A_BOX = "an option of a box"
A_LIST_OF_A_TUPLE = "a list of a tuple"
A_TUPLE_OF_THREE = "a tuple of three"


def long(width: int) -> Ty:
    """A name of `width` columns."""
    return Ty("super::" + "A" * (width - 7))


RUST_SHAPES = {
    A_NAME: long,
    "an option": lambda width: generic(OPTION, long(width)),
    AN_OPTION_OF_A_BOX: lambda width: generic(OPTION, generic(BOX, long(width))),
    A_MAP: lambda width: generic(BTREE, Ty(STRING), long(width)),
    A_LIST_OF_A_TUPLE: lambda width: generic(VEC, tupled(Ty(STRING), long(width))),
    "a tuple of two": lambda width: tupled(Ty(STRING), long(width)),
    A_TUPLE_OF_THREE: lambda width: tupled(Ty(STRING), Ty("bool"), long(width)),
    "a tuple of one": lambda width: tupled(long(width)),
    "a tuple of one tuple": lambda width: tupled(tupled(Ty(STRING), long(width))),
    "an option of a list of a tuple": lambda width: generic(OPTION, generic(VEC, tupled(Ty(STRING), Ty(STRING),
                                                                                         long(width)))),
    "a map of a map": lambda width: generic(BTREE, Ty(STRING), generic(BTREE, Ty(STRING), long(width))),
    "a tuple of tuples": lambda width: tupled(tupled(Ty(STRING), Ty(STRING)), tupled(long(width), Ty("bool"))),
}
ASSIGNED, VARIANT, WRAPPED = "assigned", "variant", "wrapped"
FIELD = "pub a_field_with_a_name_as_long_as_a_schema_made_it:"
# A field whose name leaves no line room to open a type after it.
ROOMLESS = f"pub a_field_of_a_name_no_line_has_room_to_open_a_type_after{'_and_on' * 3}:"


class Sweep(NamedTuple):
    """A place a Rust type is swept in: the call that writes it, how deep, the lead or the name
    before it, the widths, and the shapes swept there, every one where none is named."""
    call: str
    levels: int
    said: str
    widths: range
    shapes: tuple = ()


RUST_SWEEPS = (
    Sweep(ASSIGNED, 1, "pub a:", range(8, 112)),
    Sweep(ASSIGNED, 1, FIELD, range(8, 100), (A_NAME, AN_OPTION_OF_A_BOX, A_TUPLE_OF_THREE)),
    Sweep(ASSIGNED, 1, ROOMLESS, range(8, 100), (A_MAP, AN_OPTION_OF_A_BOX, A_LIST_OF_A_TUPLE, A_NAME)),
    Sweep(ASSIGNED, 0, "pub type Name =", range(8, 112)),
    Sweep(VARIANT, 1, "Name", range(8, 112)),
    Sweep(WRAPPED, 0, "Name", range(8, 112), (A_NAME, "an option", A_MAP, A_TUPLE_OF_THREE,
                                              A_LIST_OF_A_TUPLE)),
)
# The widths rustfmt writes another way than the model, and so than the generator: a tuple of one
# that reaches the width, whose comma rustfmt counts in some places and not in others.
UNHELD = {
    "rust": frozenset({
        "assigned: pub a:, a tuple of one, 86 wide",
        "assigned: pub a:, a tuple of one, 88 wide",
        "assigned: pub type Name =, a tuple of one, 92 wide",
        "variant: Name, a tuple of one, 88 wide",
    }),
    "typescript": frozenset(),
}


def enumerated(name: str, ty: Ty) -> tuple[list[str], list[str]]:
    """What rustfmt is handed of the variant `name` of `ty`, and what the model says it writes."""
    opened = "pub enum A {"
    return inside(opened, [f"{RUST_STEP}{name}({ty.flat()}),"]), inside(opened, variant(name, ty))


def rust_lines(sweep: Sweep, ty: Ty) -> tuple[list[str], list[str]]:
    """What rustfmt is handed of `ty` in the place of `sweep`, and what the model says it writes."""
    flat = ty.flat()
    if sweep.call == WRAPPED:
        return [f"pub struct {sweep.said}(pub {flat});"], wrapped(sweep.said, ty)
    if sweep.call == VARIANT:
        return enumerated(sweep.said, ty)
    suffix = "," if sweep.levels else ";"
    one = [f"{RUST_STEP * sweep.levels}{sweep.said} {flat}{suffix}"]
    mine = assigned(sweep.said, ty, 4 * sweep.levels, suffix)
    return (inside("pub struct A {", one), inside("pub struct A {", mine)) if sweep.levels else (one, mine)


def rust_swept(sweep: Sweep, label: str, width: int) -> Asked:
    ty = RUST_SHAPES[label](width)
    source, mine = rust_lines(sweep, ty)
    lines = [line[4 * sweep.levels:] for line in (mine[1:-1] if sweep.levels else mine)]
    said = {"lead" if sweep.call == ASSIGNED else "name": sweep.said}
    case = {"case": f"{sweep.said}, {label}, {width} wide", "call": sweep.call, "levels": sweep.levels,
            "type": ty.written(), "lines": lines, **said}
    if sweep.call == ASSIGNED:
        case["suffix"] = "," if sweep.levels else ";"
    return Asked(case, text(source), text(mine), (len(lines), lines[0][:len(sweep.said) + 3].rstrip("A")))


def rust_sweeps() -> list[Run]:
    return [Run([rust_swept(sweep, label, width) for width in sweep.widths], True)
            for label in RUST_SHAPES for sweep in RUST_SWEEPS if not sweep.shapes or label in sweep.shapes]


def rust_named() -> Run:
    """A variant whose own name is as wide as the line."""
    asked = []
    for width in (60, 70, 73, 74, 75, 80):
        source, mine = enumerated("N" * width, Ty(STRING))
        case = {"case": f"a variant named in {width}", "call": VARIANT, "levels": 1, "name": "N" * width,
                "type": STRING, "lines": [line[4:] for line in mine[1:-1]]}
        asked.append(Asked(case, text(source), text(mine)))
    return Run(asked)


ATTRIBUTED = (
    (0, "item", "{}\npub enum A {{\n    B,\n}}\n"),
    (1, "item", "pub enum A {{\n    {}\n    B,\n}}\n"),
    (1, "field", "pub struct A {{\n    {}\n    pub a: bool,\n}}\n"),
)


def rust_attributes() -> Run:
    """An attribute each side of the width, of a name in ASCII and of one beyond it, which is as
    wide as its characters are many."""
    asked = []
    for levels, kind, around in ATTRIBUTED:
        for letter in ("a", "é"):
            for width in range(70, 84):
                said = f'rename = "{letter * width}"'
                whole = f"#[serde({said})]"
                lines = attribute(levels, kind, said)
                total = 4 * levels + len(whole)
                case = {"case": f"an attribute on {kind} {levels} deep, {total} wide, of {letter}",
                        "call": "attribute", "levels": levels, "kind": kind, "said": said, "lines": lines}
                expected = around.format(f"\n{RUST_STEP * levels}".join(lines))
                asked.append(Asked(case, around.format(whole), expected, held=98 <= total <= 102))
    return Run(asked)


def rust_derives() -> Run:
    """A derive each side of its two turns, which rustfmt writes so from one line and leaves so."""
    asked = []
    for count in (2, 3):
        for width in range(40, 100):
            traits = ["::std::fmt::Debug"] * (count - 1) + ["T" * width]
            lines = derive(traits)
            whole = f"#[derive({', '.join(traits)})]"
            case = {"case": f"a derive of {count}, {len(whole)} wide", "call": "derive", "traits": traits,
                    "lines": lines}
            expected = text([*lines, "pub struct A;"])
            asked.append(Asked(case, text([whole, "pub struct A;"]), expected,
                               held=len(whole) in (95, 96, 97, 98, 106, 107, 108, 109)))
            asked.append(Asked(case, expected, expected, held=False))
    return Run(asked)


STEMS = ("a", "a0", "a001", "a01", "a02", "a1", "a10", "a1b", "a2", "a2b", "a_", "a_2", "a__b", "a_a", "a_b", "aa",
         "ab", "ab10", "ab2", "ab_c", "abc", "b", "option1", "option10", "option2", "reach_option1",
         "reach_option10", "reach_option9", "x64", "x8", "x86_32", "x86_64", "z10", "z9", "a00", "a1_0", "a01_1",
         "a1_1", "a0001", "a010", "a9", "a09")


def rust_order() -> Run:
    """The order rustfmt puts the modules of a `use` in."""
    ordered = sorted(STEMS, key=version)
    case = {"case": "the order of a use", "call": "version", "sorted": ordered}
    used = "pub use self::{}::T;"
    return Run([Asked(case, text([used.format(stem) for stem in STEMS]),
                      text([used.format(stem) for stem in ordered]))])


def rust_runs() -> list[Run]:
    return [*rust_sweeps(), rust_named(), rust_attributes(), rust_derives(), rust_order()]


def name(width: int) -> Type:
    return Type(ATOM, "N" * width)


def atom(said: str) -> Type:
    return Type(ATOM, said)


def union(*types: Type) -> Type:
    return Type(UNION, types)


def mapped(ty: Type) -> Type:
    return Type(MAP, ty)


def many(ty: Type) -> Type:
    return Type(LIST, ty)


def tuple_of(*types: Type) -> Type:
    return Type(TUPLE, types)


OTHER = atom("Other")
TEXT = atom("string")
TS_SHAPES = {
    A_NAME: name,
    "a list": lambda width: many(name(width)),
    "a name or null": lambda width: union(name(width), NULL),
    "a list or null": lambda width: union(many(name(width)), NULL),
    "a union of two": lambda width: union(name(width), OTHER),
    "a union of four": lambda width: union(atom('"calm"'), name(width), atom("number"), many(OTHER)),
    "a union with null": lambda width: union(TEXT, name(width), NULL),
    "a list of a union": lambda width: many(union(name(width), OTHER)),
    "a list of a union of three": lambda width: many(union(name(width), atom("AnotherNameOfAType"),
                                                           atom("AThirdNameOfAType"))),
    A_MAP: lambda width: mapped(name(width)),
    "a map or null": lambda width: union(mapped(name(width)), NULL),
    "a map of a union": lambda width: mapped(union(name(width), OTHER, atom('"a word of a set"'))),
    "a map of a map": lambda width: mapped(mapped(name(width))),
    "a tuple": lambda width: tuple_of(name(width), many(TEXT)),
    "a union with a map": lambda width: union(name(width), mapped(TEXT)),
    "a union with a tuple and a map": lambda width: union(name(width), tuple_of(atom("number"), TEXT),
                                                           mapped(atom("AnotherNameOfATypeThatIsLong"))),
    "a tuple of a union": lambda width: tuple_of(union(name(width), NULL), TEXT),
    "a list of a map": lambda width: many(mapped(name(width))),
    "null or a map": lambda width: union(NULL, mapped(name(width))),
    "a tuple or null": lambda width: union(tuple_of(name(width), TEXT), NULL),
    "a list of a list of a union": lambda width: many(many(union(name(width), OTHER))),
}
ALIAS, COMPUTED = "alias", "computed"
# How a type is stated, how deep, and the lead before it.
LEADS = (
    (ALIAS, 0, "export type Name ="),
    ("member", 1, "name:"),
    ("member", 1, '"a-name-in-quotes"?:'),
    ("index", 1, KEY),
    (COMPUTED, 1, '["__proto__"]:'),
)
IGNORE = "// prettier-ignore"


def ts_swept(label: str, stated: str, levels: int, lead: str, width: int) -> Asked:
    """A statement at one width. One the model does not hold is written under IGNORE, on one line,
    and Prettier is handed it so; any other it is handed on one line."""
    ty = TS_SHAPES[label](width)
    place = Place(lead, 2 * levels, stated == ALIAS)
    one = f"{place.pad()}{lead} {ty.flat()};"
    # A member whose name is computed has no layout but its one line.
    if stated != COMPUTED:
        mine = laid(place, ty)
    elif len(one) <= TS_WIDTH:
        mine = [one]
    else:
        mine = None
    ignored = [place.pad() + IGNORE, one]
    source, mine = (ignored, ignored) if mine is None else ([one], mine)
    lines = [line[2 * levels:] for line in mine]
    case = {"case": f"{lead} {label}, {width} wide", "call": "statement", "levels": levels, "lead": lead,
            "stated": stated, "type": ty.written(), "lines": lines}
    if levels:
        source, mine = inside("export interface I {", source), inside("export interface I {", mine)
    shape = (len(lines), lines[0][:len(lead) + 3].rstrip("N"), lines[-1][:6].rstrip("N"))
    return Asked(case, text(source), text(mine), shape)


def ts_sweeps() -> list[Run]:
    return [Run([ts_swept(label, stated, levels, lead, width) for width in range(4, 100)], True)
            for label in TS_SHAPES for stated, levels, lead in LEADS]


def ts_either() -> Run:
    """The alias of an open type each side of the width."""
    asked = []
    held = "_Unrecognised | { [key: string]: unknown }"
    for width in range(4, 80):
        lead = f"export type {'N' * width} ="
        one = f"{lead} {held};"
        lines = either(lead, held)
        case = {"case": f"either, {len(one)} wide", "call": "either", "lead": lead, "held": held, "lines": lines}
        asked.append(Asked(case, text([one]), text(lines), held=79 <= len(one) <= 82))
    return Run(asked)


def ts_runs() -> list[Run]:
    return [*ts_sweeps(), ts_either()]


# ------------------------------------------------------------------------------- the making

def turns(shapes: list) -> list[int]:
    """The places of a sweep each side of a turn: two neighbours of other shapes. None is a width
    the formatter writes another way, and no turn is counted across one."""
    found = set()
    for at in range(1, len(shapes)):
        if None not in shapes[at - 1:at + 1] and shapes[at - 1] != shapes[at]:
            found |= {at - 1, at}
    return sorted(found)


def chosen(run: Run, answers: list[str], unheld: set) -> list[dict]:
    """The cases of `run` the file holds, `answers` what the formatter wrote of each. A width of
    a sweep it wrote another way than the model is added to `unheld`."""
    agreed = [asked.expected == answer for asked, answer in zip(run.asked, answers)]
    apart = [(asked, answer) for asked, answer, same in zip(run.asked, answers, agreed) if not same]
    if run.swept:
        unheld.update(f"{asked.case['call']}: {asked.case['case']}" for asked, _ in apart)
        return [run.asked[at].case for at in turns([asked.shape if same else None
                                                    for asked, same in zip(run.asked, agreed)])]
    if apart:
        asked, answer = apart[0]
        raise Refused(f"{asked.case['case']}: the model says\n{asked.expected}and the formatter writes\n{answer}")
    return [asked.case for asked in run.asked if asked.held]


def cases(language: str, runs: list[Run], formatter: Formatter) -> list[dict]:
    """The cases of `runs` the file holds, each as `formatter` writes it."""
    answers = formatter([asked.source for run in runs for asked in run.asked])
    unheld: set = set()
    found, at = [], 0
    for run in runs:
        found += chosen(run, answers[at:at + len(run.asked)], unheld)
        at += len(run.asked)
    if unheld != UNHELD[language]:
        odd = sorted(unheld ^ UNHELD[language])
        raise Refused(f"UNHELD names other widths than the {language} formatter writes its own way: {odd}")
    return found


def written(found: dict[str, list[dict]]) -> str:
    """The file: a case to a line, so that a change of one is a line of a diff."""
    def block(each: list[dict]) -> str:
        return "[\n" + ",\n".join("    " + json.dumps(case, ensure_ascii=False) for case in each) + "\n  ]"
    return "{\n" + ",\n".join(f'  "{language}": {block(each)}' for language, each in found.items()) + "\n}\n"


def made(rustfmt: Formatter, prettier: Formatter) -> str:
    """The file, as the two formatters write its cases."""
    return written({"rust": cases("rust", rust_runs(), rustfmt),
                    "typescript": cases("typescript", ts_runs(), prettier)})


def differences(old: str, new: str) -> list[str]:
    """Each case one of two files holds and the other does not, or holds another way."""
    def held(file: str) -> dict[str, str]:
        return {f"{language}, {case['call']}: {case['case']}": json.dumps(case, sort_keys=True)
                for language, each in json.loads(file).items() for case in each}
    before, after = held(old), held(new)
    return sorted(case for case in before.keys() | after.keys() if before.get(case) != after.get(case))


# --------------------------------------------------------------------------- the formatters

def stated_version(said: str) -> str | None:
    """The version a formatter's `--version` says: its first word that is three numbers between
    dots, without what a `-` adds to them, as `1.10.0-stable` adds the channel."""
    for word in said.split():
        numbers = word.partition("-")[0]
        parts = numbers.split(".")
        if len(parts) == 3 and all(part.isascii() and part.isdigit() for part in parts):
            return numbers
    return None


def pinned(program: str, pin: str, said: str) -> None:
    """Refuses a formatter whose `--version` says another version than the file is made with."""
    if stated_version(said) != pin:
        raise Refused(f"{program} is {said.strip() or 'of no version'}, and the file is made with {pin}")


def formatted(command: list[str], ending: str, sources: list[str], cwd: pathlib.Path | None = None) -> list[str]:
    """Each of `sources` as `command` rewrites a file of it. The files are in a directory of their
    own outside the repository, where no configuration of the repository's is read, and the
    command is run from `cwd`, or from there."""
    with tempfile.TemporaryDirectory() as scratch:
        paths = [pathlib.Path(scratch, f"{at}.{ending}") for at in range(len(sources))]
        for path, source in zip(paths, sources):
            path.write_text(source, encoding="utf-8")
        for start in range(0, len(paths), BATCH):
            subprocess.run([*command, *map(str, paths[start:start + BATCH])], cwd=cwd or scratch, check=True,
                           stdout=subprocess.DEVNULL)
        return [path.read_text(encoding="utf-8") for path in paths]


def version_of(program: str) -> str:
    """What `program` says its version is, asked from inside the repository, where rustup answers
    for the toolchain rust-toolchain.toml pins."""
    return subprocess.run([program, "--version"], cwd=ROOT, capture_output=True, text=True, check=True).stdout


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description="Writes the lines lunarlight-codegen's layouts are held to.")
    parser.add_argument("--check", action="store_true", help="write nothing, and exit 1 where the file differs")
    parser.add_argument("file", nargs="?", type=pathlib.Path, default=FIXTURE)
    given = parser.parse_args(argv)
    # Each formatter is one this file names, and nothing the tool is called with names another.
    prettier = str(PRETTIER_PROGRAM)
    try:
        pinned("rustfmt", RUSTFMT, version_of("rustfmt"))
        pinned("Prettier", PRETTIER, version_of(prettier))
        file = made(lambda sources: formatted(["rustfmt", "--edition", "2024"], "rs", sources, ROOT),
                    lambda sources: formatted([prettier, "--no-config", "--write", "--log-level", "silent"], "ts",
                                              sources))
    except (Refused, OSError, subprocess.CalledProcessError) as error:
        print(f"codegen_layout.py: {error}", file=sys.stderr)
        return 2
    if not given.check:
        given.file.write_text(file, encoding="utf-8")
        return 0
    held = given.file.read_text(encoding="utf-8")
    if held == file:
        return 0
    print(f"{given.file} is not what rustfmt {RUSTFMT} and Prettier {PRETTIER} write:", file=sys.stderr)
    for case in differences(held, file):
        print(f"  {case}", file=sys.stderr)
    return 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
