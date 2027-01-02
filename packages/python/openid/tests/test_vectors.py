"""Every vector of ``vectors/openid/``, answered through this package as
the bridge's own runner answers it, and the constants and words of the
crate's ``tables.json``.

A token is checked as the package is handed one, by a clock that tells
the vector's ``now``, with the issuer's keys as the vector writes them. A
token whose vector says ``screen`` is screened first, with no keys."""

from __future__ import annotations

import ast
from datetime import datetime
from itertools import pairwise
from pathlib import Path
from typing import Any

import lunarlight.openid
from lunarlight.openid import Clock, IdToken, Reason, Refused, Rules, Timing, check, is_algorithm, screen
from lunarlight.secret import Secret
from lunarlight_testing import answer_every, read, tables, vector, without_seams

RULED: tuple[str, ...] = (
    "issuers",
    "audiences",
    "profile",
    "party",
    "nonce",
    "access_token",
    "code",
    "require_hashes",
    "algorithms",
    "leeway",
    "max_age",
    "lifetime",
    "fewest_rsa_bits",
    "claims",
)
"""The members of a vector's input that are rules of the token."""


def stopped(given: dict[str, Any]) -> Clock:
    """A clock stopped at the vector's ``now``, which RFC 3339 writes in
    either case of its letters."""
    told = datetime.fromisoformat(given["now"].upper())
    return lambda: told


def rules(given: dict[str, Any]) -> Rules:
    """The rules a vector states, with what was issued with the token, the
    access token and the code, held as secrets."""
    stated = {name: given[name] for name in RULED if name in given}
    for name in ("access_token", "code"):
        if name in stated:
            stated[name] = Secret(stated[name])
    return Rules(**stated)


def checked(given: dict[str, Any]) -> IdToken:
    """The token a vector writes, held to its rules at its ``now``, screened
    first where it says so."""
    held = rules(given)
    if given.get("screen") is True:
        screen(given["token"], rules=held, clock=stopped(given))
    return check(given["token"], jwks=given.get("jwks"), rules=held, clock=stopped(given))


def answer(given: dict[str, Any]) -> Any:
    try:
        token = checked(given)
    except Refused as refused:
        if refused.timing is None:
            return {"error": refused.kind}
        return {"error": refused.kind, "timing": str(refused.timing)}
    return {"ok": {"id": token.id}}


def test_every_vector_is_answered_as_it_expects() -> None:
    def one(case_text: tuple[str, str]) -> tuple[Any, Any]:
        case, text = case_text
        given, expected = vector(without_seams(text), "openid", case)
        return expected, answer(given)

    assert answer_every(((case, (case, text)) for case, text in read("openid")), one) > 170


def test_the_constants_are_the_crates() -> None:
    held = tables("openid")
    assert [reason.value for reason in Reason] == [row[0] for row in held["REFUSALS"]]
    assert [timing.value for timing in Timing] == [row[0] for row in held["TIMINGS"]]
    assert held["ALGORITHMS"]
    for name in held["ALGORITHMS"]:
        assert is_algorithm(name), name
    for name in ("HS256", "none", "rs256", ""):
        assert not is_algorithm(name), name


def documented(name: str) -> list[list[str]]:
    """The value of each member of the enumeration ``name``, with what the
    package's source says of it."""
    source = Path(str(lunarlight.openid.__file__)).read_text("utf-8")
    body = next(one.body for one in ast.parse(source).body if isinstance(one, ast.ClassDef) and one.name == name)
    return [
        [ast.literal_eval(member.value), ast.literal_eval(said.value)]
        for member, said in pairwise(body)
        if isinstance(member, ast.Assign) and isinstance(said, ast.Expr)
    ]


def test_what_a_reason_says_is_what_the_crate_s_catalog_does() -> None:
    held = tables("openid")
    assert documented("Reason") == held["REFUSALS"]
    assert documented("Timing") == [[name, f"It {said}."] for name, said in held["TIMINGS"]]
