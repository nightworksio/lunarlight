"""Writes the presigned results of AWS's Signature Version 4 test suite as vectors.

    python3 -I convert.py <aws-c-auth>/tests/aws-signing-test-suite/v4

Each case of `../../sign/suite/` is a request of the suite, read from its
`request.txt`; this takes that request again, with the `query-*` results of
the same case in the suite as its answer: the canonical request, the string
to sign and the URL. The URL's parameters keep the values the suite's
`query-signed-request.txt` gives them, in the order the README names.
"""

import json
import pathlib
import sys

HERE = pathlib.Path(__file__).resolve().parent
SIGNED = HERE.parent.parent / "sign" / "suite"
ORDER = [
    "X-Amz-Algorithm",
    "X-Amz-Credential",
    "X-Amz-Date",
    "X-Amz-Expires",
    "X-Amz-SignedHeaders",
    "X-Amz-Signature",
]


def text(path):
    return path.read_text(encoding="utf-8")


def main(suite):
    for source in sorted(SIGNED.glob("*.json")):
        vector = json.loads(text(source))
        name = source.stem
        case = suite / name
        context = json.loads(text(case / "context.json"))
        line = text(case / "query-signed-request.txt").split("\n", 1)[0]
        target = line.split(" ", 1)[1].rsplit(" ", 1)[0]
        query = target.split("?", 1)[1]
        given = dict(pair.split("=", 1) for pair in query.split("&") if pair.startswith("X-Amz-"))
        signing = vector["input"]["sign"]
        added = signing["rules"]["session"] == "added"
        token = "X-Amz-Security-Token" in given
        order = list(ORDER)
        if token and not added:
            order.insert(order.index("X-Amz-SignedHeaders"), "X-Amz-Security-Token")
        if token and added:
            order.append("X-Amz-Security-Token")
        assert sorted(order) == sorted(given), name
        url = signing["url"]
        separator = "&" if "?" in url and not url.endswith(("?", "&")) else ("" if "?" in url else "?")
        url += separator + "&".join(f"{key}={given[key]}" for key in order)
        presign = dict(signing)
        presign["expires"] = context["expiration_in_seconds"]
        presign["hash"] = "hashed"
        out = {
            "component": "aws",
            "case": f"presign/suite/{name}",
            "input": {"presign": presign},
            "expect": {
                "ok": {
                    "canonical_request": text(case / "query-canonical-request.txt"),
                    "string_to_sign": text(case / "query-string-to-sign.txt"),
                    "url": url,
                }
            },
        }
        written = json.dumps(out, indent=2, ensure_ascii=False) + "\n"
        (HERE / f"{name}.json").write_text(written, encoding="utf-8")


if __name__ == "__main__":
    main(pathlib.Path(sys.argv[1]))
