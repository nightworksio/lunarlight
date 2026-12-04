"""Makes the vectors in this directory of Unicode's own tests of MessageFormat 2.

The tests are those of https://github.com/unicode-org/message-format-wg at
commit 16372a6a02f41728be472a5921ba7c91774edeac. Their licence is in LICENSE.txt.

    git clone https://github.com/unicode-org/message-format-wg somewhere
    git -C somewhere checkout 16372a6a02f41728be472a5921ba7c91774edeac
    python3 -I vectors/messageformat/conformance/convert.py somewhere

Every test is here but those of `:currency`: that function is optional, and
there is no data for it that all implementations have.
"""

import json
import pathlib
import re
import sys

LEFT_OUT = {":currency"}


def part(upstream):
    """A part as our vectors have it."""
    kind = upstream["type"]
    if kind == "text":
        return upstream["value"]
    if kind == "fallback":
        return {"fallback": upstream["source"]}
    if kind == "bidiIsolation":
        return {"isolate": upstream["value"]}
    if kind == "markup":
        ours = {upstream["kind"]: upstream["name"]}
        if "options" in upstream:
            ours["options"] = upstream["options"]
    elif kind == "number":
        # A number is read as its locale is, which is always en-US here.
        text = "".join(piece["value"] for piece in upstream["parts"])
        ours = {"value": text, "direction": "ltr"}
    else:
        ours = {"value": upstream["value"]}
        if "dir" in upstream:
            ours["direction"] = upstream["dir"]
    if "id" in upstream:
        ours["id"] = upstream["id"]
    return ours


def given(value):
    """There is no argument that is true or false, so it is text."""
    return json.dumps(value) if isinstance(value, bool) else value


def asked(test):
    ours = {"message": test["src"], "locale": test["locale"]}
    if "params" in test:
        ours["arguments"] = {each["name"]: given(each["value"]) for each in test["params"]}
    if test.get("bidiIsolation") == "none":
        ours["isolate"] = False
    if re.search(r":(date|time|datetime)\b", test["src"]):
        ours["needs"] = "dates"
    elif test["locale"] == "fr":
        ours["needs"] = "numbers"
    return ours


def expected(test):
    ours = {}
    if "exp" in test:
        ours["text"] = test["exp"]
    if "expParts" in test:
        ours["parts"] = [part(each) for each in test["expParts"]]
    errors = [each["type"].replace("-", "_") for each in test.get("expErrors", [])]
    ours["an_error" if errors else "errors"] = errors
    return ours


def lines(values):
    """One value on each line."""
    values = [json.dumps(value, ensure_ascii=False) for value in values]
    return "[\n      " + ",\n      ".join(values) + "\n    ]"


def main(suite, here):
    tests = pathlib.Path(suite, "test", "tests")
    for path in sorted(tests.rglob("*.json")):
        file = json.loads(path.read_text("utf-8"))
        found = [{**file.get("defaultTestProperties", {}), **test} for test in file["tests"]]
        found = [test for test in found if not LEFT_OUT & set(test.get("tags", []))]
        if not found:
            continue
        case = f"conformance/{path.stem}"
        (here / f"{path.stem}.json").write_text(
            f"""{{
  "component": "messageformat",
  "case": "{case}",
  "input": {{
    "syntax": "mf2",
    "format": {lines(map(asked, found))}
  }},
  "expect": {{
    "ok": {lines(map(expected, found))}
  }}
}}
""",
            "utf-8",
        )


main(sys.argv[1], pathlib.Path(__file__).parent)
