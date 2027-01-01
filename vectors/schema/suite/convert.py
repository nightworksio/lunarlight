"""Makes the vectors in this directory of the JSON Schema Test Suite's cases.

The cases are those of https://github.com/json-schema-org/JSON-Schema-Test-Suite
at commit c03f61e290a7f2d36f31ec16d2570c391c594797. Their licence is in
LICENSE.txt.

    git clone https://github.com/json-schema-org/JSON-Schema-Test-Suite somewhere
    git -C somewhere checkout c03f61e290a7f2d36f31ec16d2570c391c594797
    python3 -I vectors/schema/suite/convert.py somewhere

Every case of `validation/tests` and `validation/tests/optional` that is
compatible with 2020-12, as the suite's README says, is here, but those of
`optional/content.json`: the `content` keywords are annotations here. A case
tagged `format-assertion` is the suite's case of a format asserted, and its
vector says `"formats": true`, which checks it with formats asserted, as a
caller asks for; every other case checks `format` as an annotation. Of the
cases of formats, a test is left out where SKIPPED says why: where this
crate refuses on purpose what the suite takes.

Each case is a vector of its own, in a directory named as the suite's
file and a file named by the case's description, which expects whether each
of its tests is valid, or its schema's refusal.

Each schema and each value is written as the JSON text it is, its members
in their order and its numbers as they are spelled, so a number of more
digits than a double holds is read as it is written.

A case whose schema the reader refuses expects the refusal rather than the
suite's answers: a keyword not taken, a dialect other than 2020-12, a
pattern with a Unicode property, a `$ref` to a value that is not a schema.
Which one, and where, is worked out here
in the order the reader finds them: every document in turn, each schema
before the schemas in it, `$id` first and then each keyword as it is
written; and then, when every document is found, each schema's keywords
in the same order. Anything else this finds that the reader would refuse
stops the conversion, so that no case is expected to pass that cannot.
"""

import json
import pathlib
import re
import sys

DIALECT = "https://json-schema.org/draft/2020-12/schema"

TAKEN = set(
    """$ref type const enum multipleOf maximum exclusiveMaximum minimum
    exclusiveMinimum maxLength minLength pattern maxItems minItems uniqueItems
    prefixItems items contains minContains maxContains maxProperties
    minProperties required dependentRequired properties patternProperties
    additionalProperties propertyNames dependentSchemas allOf anyOf oneOf not if
    then else $schema $id $anchor $defs $comment title description default
    deprecated readOnly writeOnly examples format contentEncoding
    contentMediaType contentSchema""".split()
)
ONE = set("items contains additionalProperties propertyNames not if then else contentSchema".split())
LIST = set("prefixItems allOf anyOf oneOf".split())
NAMED = set("properties patternProperties dependentSchemas $defs".split())

LEFT_OUT = {"optional/content.json"}

# The tests of a format left out, by file, case and test, each with why.
UTS46 = (
    "UTS 46's mapping is not taken: a label is checked as it is written, a U-label as RFC 5890 "
    "and 5891 define it, in NFC and of PVALID characters, so what the mapping would change is refused"
)
SUBSET = "regex takes the crate's subset of ECMA 262 patterns, which refuses lookaround and backreferences"
HIDDEN = "a control character is not taken in an address, as no character that hides or reorders text is"
SKIPPED = {
    ("format-idn-email.json", "validation of an internationalized e-mail addresses",
     "a C1 control in the local part is valid"): HIDDEN,
    ("format-idn-email.json", "validation of an internationalized e-mail addresses",
     "a domain label that is not in Unicode NFC is valid"): UTS46,
    ("format-idn-hostname.json", "validation of internationalized host names", "fullwidth digits are mapped to ASCII digits"): UTS46,
    ("format-idn-hostname.json", "validation of internationalized host names", "a zero width space is ignored by the mapping"): UTS46,
    ("format-idn-hostname.json", "validation of internationalized host names", "a non-NFC U-label is valid after UTS 46 normalisation"): UTS46,
    ("format-idn-hostname.json", "validation of internationalized host names", "a label of 63 fullwidth characters is valid after mapping"): UTS46,
    ("format-idn-hostname.json", "validation of internationalized host names",
     "an ACE prefix produced by the mapping step is decoded as an A-label"): UTS46,
    ("format-uri-template.json", "validation of URI-Templates", "an apostrophe in a literal is valid"):
        "RFC 6570's grammar of a literal (section 2.1) leaves out %x27, the apostrophe",
    ("optional/format-regex.json", "ECMA 262 named groups and backreferences are valid",
     "an ECMA 262 named backreference \\k<name>"): SUBSET,
    ("optional/format-regex.json", "ECMA 262 lookbehind is valid, including variable width",
     "a variable-width lookbehind (ES2018)"): SUBSET,
}

BASE = "lunarlight:/"

# What no pattern may use: a Unicode property, lookaround, a backreference.
UNTAKEN_PATTERN = re.compile(r"\\[pPk]|\(\?<?[=!]|\\[1-9]")
ANCHOR = re.compile(r"^[A-Za-z_][-A-Za-z0-9._]*$")


class Number:
    """A number as it is written."""

    def __init__(self, written):
        self.written = written


def read(text):
    return json.loads(text, parse_int=Number, parse_float=Number)


def text(value):
    """`value` as JSON text, every string escaped to ASCII."""
    if isinstance(value, Number):
        return value.written
    if isinstance(value, dict):
        return "{" + ", ".join(f"{json.dumps(key)}: {text(each)}" for key, each in value.items()) + "}"
    if isinstance(value, list):
        return "[" + ", ".join(text(each) for each in value) + "]"
    return json.dumps(value)


def compatible(compatibility, version=2020):
    """The suite README's own reading of `compatibility`."""
    if compatibility is None:
        return True
    valid = True
    for constraint in compatibility.split(","):
        constraint = constraint.strip()
        operator = "<=" if constraint.startswith("<=") else "=" if constraint.startswith("=") else ""
        number = int(constraint[len(operator):])
        if operator == "":
            valid = version >= number
        elif operator == "<=":
            valid = version <= number
        else:
            valid = version == number
        if version <= number:
            break
    return valid


# RFC 3986: a reference resolved against a base.
PARTS = re.compile(r"^(([^:/?#]+):)?(//([^/?#]*))?([^?#]*)(\?([^#]*))?(#(.*))?$")


def split(uri):
    match = PARTS.match(uri)
    return match.group(2), match.group(4), match.group(5), match.group(7), match.group(9)


def without_dots(path):
    out = []
    while path:
        if path.startswith("../"):
            path = path[3:]
        elif path.startswith("./"):
            path = path[2:]
        elif path.startswith("/./"):
            path = path[2:]
        elif path == "/.":
            path = "/"
        elif path.startswith("/../"):
            path = path[3:]
            if out:
                out.pop()
        elif path == "/..":
            path = "/"
            if out:
                out.pop()
        elif path in (".", ".."):
            path = ""
        else:
            start = 1 if path.startswith("/") else 0
            end = path.find("/", start)
            end = len(path) if end < 0 else end
            out.append(path[:end])
            path = path[end:]
    return "".join(out)


def resolve(base, reference):
    scheme, authority, path, query, fragment = split(reference)
    b_scheme, b_authority, b_path, b_query, _ = split(base)
    if scheme is not None:
        target = (scheme, authority, without_dots(path), query)
    elif authority is not None:
        target = (b_scheme, authority, without_dots(path), query)
    elif path == "":
        target = (b_scheme, b_authority, b_path, query if query is not None else b_query)
    elif path.startswith("/"):
        target = (b_scheme, b_authority, without_dots(path), query)
    else:
        if b_authority is not None and b_path == "":
            merged = "/" + path
        else:
            merged = b_path[: b_path.rfind("/") + 1] + path
        target = (b_scheme, b_authority, without_dots(merged), query)
    scheme, authority, path, query = target
    uri = scheme + ":"
    if authority is not None:
        uri += "//" + authority
    uri += path
    if query is not None:
        uri += "?" + query
    if fragment is not None:
        uri += "#" + fragment
    return uri


def token(name):
    return name.replace("~", "~0").replace("/", "~1")


def pointer(path):
    return "".join("/" + token(str(part)) for part in path)


class Refused(Exception):
    def __init__(self, kind, document, path, keyword):
        super().__init__(kind)
        # Each place it names that is not empty, as every error of a vector.
        self.answer = {"error": kind}
        if document:
            self.answer["document"] = document
        if path:
            self.answer["at"] = pointer(path)
        if keyword is not None:
            self.answer["keyword"] = keyword


class Reader:
    """Where the reader refuses the documents, found as it finds it."""

    def __init__(self, documents):
        self.documents = documents
        self.places = []
        self.found = {}
        self.resources = {}
        self.anchors = {}

    def name(self, document):
        return self.documents[document][0]

    def walk(self, document, node, path, base, keyword):
        if isinstance(node, bool):
            self.place(document, node, path, base)
            return
        if not isinstance(node, dict):
            raise Refused("invalid", self.name(document), path, keyword)
        if "$id" in node:
            resolved = resolve(base, node["$id"])
            uri, _, fragment = resolved.partition("#")
            if fragment:
                raise Refused("invalid", self.name(document), path + ("$id",), "$id")
            if uri in self.resources:
                raise Refused("duplicate", self.name(document), path + ("$id",), "$id")
            self.resources[uri] = len(self.places)
            base = uri
        here = self.place(document, node, path, base)
        for key, value in node.items():
            at = path + (key,)
            if key not in TAKEN:
                raise Refused("untaken", self.name(document), at, key)
            if key == "$schema" and value.removesuffix("#") != DIALECT:
                raise Refused("dialect", self.name(document), at, key)
            if key == "$anchor":
                if not ANCHOR.match(value) or (base, value) in self.anchors:
                    raise Exception(f"an anchor the reader refuses: {value}")
                self.anchors[(base, value)] = here
            elif key in ONE:
                self.walk(document, value, at, base, key)
            elif key in LIST:
                if not isinstance(value, list) or not value:
                    raise Refused("invalid", self.name(document), at, key)
                for index, item in enumerate(value):
                    self.walk(document, item, at + (index,), base, key)
            elif key in NAMED:
                if not isinstance(value, dict):
                    raise Refused("invalid", self.name(document), at, key)
                for named, item in value.items():
                    self.walk(document, item, at + (named,), base, key)

    def place(self, document, node, path, base):
        self.found[(document, path)] = len(self.places)
        self.places.append((document, node, path, base))
        return len(self.places) - 1

    def reference(self, base, reference):
        """Whether the reader finds a schema by `reference`."""
        uri, _, fragment = resolve(base, reference).partition("#")
        if uri not in self.resources:
            return "remote"
        resource = self.resources[uri]
        fragment = unquote(fragment)
        if not fragment:
            return None
        if not fragment.startswith("/"):
            return None if (uri, fragment) in self.anchors else "unresolved"
        document, node, path, _ = self.places[resource]
        for part in fragment[1:].split("/"):
            part = part.replace("~1", "/").replace("~0", "~")
            if isinstance(node, dict) and part in node:
                node = node[part]
                path = path + (part,)
            elif isinstance(node, list) and re.fullmatch(r"0|[1-9][0-9]*", part) and int(part) < len(node):
                node = node[int(part)]
                path = path + (int(part),)
            else:
                return "unresolved"
        return None if (document, path) in self.found else "unresolved: not a schema"

    def compile(self):
        for document, node, path, base in self.places:
            if not isinstance(node, dict):
                continue
            for key, value in node.items():
                at = path + (key,)
                if key == "$ref":
                    kind = self.reference(base, value)
                    if kind == "unresolved: not a schema":
                        raise Refused("unresolved", self.name(document), at, key)
                    if kind:
                        raise Exception(f"a reference the reader does not find: {value} ({kind})")
                elif key == "pattern" and UNTAKEN_PATTERN.search(value):
                    raise Refused("pattern", self.name(document), at, key)
                elif key == "patternProperties":
                    for named in value:
                        if UNTAKEN_PATTERN.search(named):
                            raise Refused("pattern", self.name(document), at + (named,), key)


def unquote(fragment):
    """A fragment's percent escapes read, as the reader reads them."""
    out = bytearray()
    at = 0
    while at < len(fragment):
        if fragment[at] == "%":
            out.append(int(fragment[at + 1 : at + 3], 16))
            at += 3
        else:
            out.extend(fragment[at].encode("utf-8"))
            at += 1
    return out.decode("utf-8")


def answered(case):
    """What `case` expects: its schema's refusal, or whether each test is valid."""
    documents = [("", case["schema"])] + list(case.get("externalSchemas", {}).items())
    reader = Reader(documents)
    try:
        for index, (name, schema) in enumerate(documents):
            uri = resolve(BASE, name).partition("#")[0]
            if uri in reader.resources:
                raise Exception(f"a document named twice: {name}")
            reader.resources[uri] = len(reader.places)
            reader.walk(index, schema, (), uri, None)
        reader.compile()
    except Refused as refused:
        return refused.answer
    return {"ok": [test["valid"] for test in case["tests"]]}


USED = set()


def asserted(case):
    return "format-assertion" in case.get("tags", [])


def taken(name, case):
    """`case` without the tests SKIPPED leaves out."""
    tests = []
    for test in case["tests"]:
        key = (name, case["description"], test["description"])
        if key in SKIPPED:
            USED.add(key)
        else:
            tests.append(test)
    return {**case, "tests": tests}


def asked(case):
    ours = {"description": case["description"], "schema": text(case["schema"])}
    if "externalSchemas" in case:
        ours["external"] = [[uri, text(schema)] for uri, schema in case["externalSchemas"].items()]
    if asserted(case):
        ours["formats"] = True
    ours["tests"] = [{"description": test["description"], "data": text(test["data"])} for test in case["tests"]]
    return ours


def slug(description):
    """A case's file name: its description in lower case, a dash for each run of anything else
    than a letter or a digit, cut at a dash to at most 72 characters."""
    named = re.sub(r"[^a-z0-9]+", "-", description.lower()).strip("-")
    if len(named) > 72:
        named = named[:72]
        named = named[: named.rfind("-")] if "-" in named else named
    return named or "case"


def main(suite, here):
    tests = pathlib.Path(suite, "validation", "tests")
    for path in sorted(tests.rglob("*.json")):
        name = path.relative_to(tests).as_posix()
        if name.startswith("proposals/") or name in LEFT_OUT:
            continue
        cases = [
            taken(name, case)
            for case in read(path.read_text("utf-8"))["tests"]
            if compatible(case.get("compatibility"))
        ]
        if not cases:
            continue
        stem = name.removesuffix(".json")
        # A vector of each case, named by its description: a second of one
        # name is numbered from 2.
        named = set()
        for case in cases:
            base = slug(case["description"])
            each, number = base, 2
            while each in named:
                each, number = f"{base}-{number}", number + 1
            named.add(each)
            vector = {
                "component": "schema",
                "case": f"suite/{stem}/{each}",
                "input": asked(case),
                "expect": answered(case),
            }
            target = here / stem / f"{each}.json"
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_text(json.dumps(vector, indent=2, ensure_ascii=False) + "\n", "utf-8")


main(sys.argv[1], pathlib.Path(__file__).parent)
if USED != set(SKIPPED):
    sys.exit(f"tests SKIPPED names that the suite does not hold: {sorted(set(SKIPPED) - USED)}")
