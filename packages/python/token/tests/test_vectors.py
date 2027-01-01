"""Every vector of ``vectors/token/``, answered through this package as the
bridge's own runner answers it: every key, token and code a secret, handed
beside the request, and every instant a ``datetime``."""

from __future__ import annotations

import json
from datetime import datetime
from typing import Any

from lunarlight.secret import Secret
from lunarlight.token import Codes, Key, TokenError, Totp, hash_hex_holds, hash_holds, hash_of, mint, random_token, read
from lunarlight_testing import answer_every, files, vector


def at(written: str) -> datetime:
    """The instant a vector writes in RFC 3339."""
    return datetime.fromisoformat(written)


def shown(moment: datetime) -> str:
    """An instant as a vector writes it: to the second, in UTC."""
    return moment.strftime("%Y-%m-%dT%H:%M:%SZ")


def key(entry: dict[str, Any]) -> Key:
    """A key ``{ "id", "jwk" }`` with its JWK a secret."""
    return Key(entry["id"], Secret(json.dumps(entry["jwk"])))


def codes(given: dict[str, Any]) -> Codes:
    """The codes the case names: their key a secret, and their digits."""
    return Codes(Secret(json.dumps(given["key"])), given.get("digits"))


def totp(given: dict[str, Any]) -> Totp:
    """The TOTP secret the case names, of the digits it names."""
    secret = Totp.from_base32(given["secret"])
    return secret.digits(given["digits"]) if "digits" in given else secret


def answered(case: str, given: dict[str, Any]) -> Any:
    """What this package answers ``given``, or raises."""
    kind = case.split("/")[0]
    if kind == "mint":
        named = {name: given[name] for name in ("subject", "issuer", "audience") if name in given}
        minted = mint(
            key(given["signing"]),
            given["purpose"],
            given["lasts"],
            at(given["now"]),
            bytes.fromhex(given["nonce"]),
            **named,
        )
        return {
            "token": minted.token.expose(),
            "hash": minted.hash,
            "issued": shown(minted.issued),
            "expires": shown(minted.expires),
        }
    if kind in ("read", "once"):
        asked = {name: given[name] for name in ("leeway", "issuer", "audience", "written") if name in given}
        claims = read(
            Secret(given["token"]), [key(entry) for entry in given["keys"]], given["purpose"], at(given["now"]), **asked
        )
        return {
            **claims._asdict(),
            "issued": shown(claims.issued),
            "expires": shown(claims.expires),
            "until": shown(claims.until),
        }
    if kind == "hash":
        if case.startswith("hash/read/"):
            return hash_holds(Secret(given["token"]), given["written"])
        if case.startswith("hash/hex/"):
            return hash_hex_holds(Secret(given["token"]), given["hex"])
        return hash_of(Secret(given["token"]))
    if kind == "random":
        drawn = random_token(bytes.fromhex(given["drawn"]))
        return {"token": drawn.token.expose(), "hash": drawn.hash}
    if case.startswith("code/mint/"):
        code = codes(given).mint(given["purpose"], given["subject"], bytes.fromhex(given["drawn"]))
        # The code minted is kept as the keeping of it writes it.
        assert codes(given).kept(given["purpose"], given["subject"], code.code) == code.kept, case
        return {"code": code.code.expose(), "kept": code.kept}
    if kind == "code":
        return codes(given).holds(given["kept"], given["purpose"], given["subject"], Secret(given["presented"]))
    assert kind == "totp", f"{case}: no such kind of case"
    if case.startswith("totp/uri/"):
        return totp(given).uri(given["issuer"], given["account"]).expose()
    if case.startswith("totp/check/"):
        after = {"after": given["after"]} if "after" in given else {}
        return totp(given).check(at(given["now"]), given["presented"], **after)
    if case.startswith("totp/base32/"):
        secret = Totp.from_base32(given["secret"])
        # A secret as it is written works out the same code as the spelling
        # that was read.
        assert Totp.from_base32(secret.base32().expose()).code(0).expose() == secret.code(0).expose(), case
        return secret.base32().expose()
    return totp(given).code(given.get("step", 0)).expose()


def answer(case: str, given: dict[str, Any]) -> Any:
    """The answer this package gives ``given``, in the shape of its
    ``expect``."""
    try:
        return {"ok": answered(case, given)}
    except TokenError as refused:
        return {"error": refused.kind}


def test_every_vector_is_answered_as_it_expects() -> None:
    every = dict(files("token"))
    cases = [name.removesuffix(".json") for name in every if name.endswith(".json")]

    def one(case: str) -> tuple[Any, Any]:
        given, expected = vector(every[f"{case}.json"].decode(), "token", case)
        return expected, answer(case, given)

    assert answer_every(((case, case) for case in cases), one) > 0
