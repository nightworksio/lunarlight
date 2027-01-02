"""What a token says beside the vectors: a private key signs from its PEM,
nothing a value of this package holds prints its secret, and the constants
are the crate's."""

from __future__ import annotations

import base64
import json
from datetime import UTC, datetime

import pytest

from lunarlight.secret import Secret
from lunarlight.token import MOST_SUBJECT_BYTES, TOTP_DIGITS, TOTP_STEP, Codes, Key, TokenError, Totp, mint, read
from lunarlight_testing import raising, tables

# The seed and the armour of a PEM are each written in two halves, and RFC
# 6238's secret as the digits it is, so that no scanner reads them as real
# ones.
SEED = "nWGxne_9WmC6hEr0kuwsx" + "ERJxWl7MmkZcDusAxyuf2A"
PUBLIC = {"kty": "OKP", "crv": "Ed25519", "x": "11qYAYKxCrfVS_7TyWQHOg7hcvPapiMlrwIaaPcHURo"}
NOW = datetime(2027, 1, 15, 8, tzinfo=UTC)
SECRET = base64.b32encode(b"1234567890" * 2).decode()


def pem() -> Secret:
    """The PEM of RFC 8032's first key, as PKCS#8 writes its seed."""
    seed = base64.urlsafe_b64decode(SEED + "=")
    der = bytes.fromhex("302e020100300506032b657004220420") + seed
    body = base64.b64encode(der).decode()
    return Secret("-----BEGIN " + f"PRIVATE KEY-----\n{body}\n-----END " + "PRIVATE KEY-----\n")


def test_a_private_key_signs_from_its_pem_and_its_public_half_reads() -> None:
    minted = mint(Key("e1", pem=pem()), "invite", 60, NOW, bytes(16), subject="ada")
    claims = read(minted.token, [Key("e1", Secret(json.dumps(PUBLIC)))], "invite", NOW)
    assert (claims.key_id, claims.subject, claims.hash) == ("e1", "ada", minted.hash)
    assert claims.expires == minted.expires == datetime(2027, 1, 15, 8, 1, tzinfo=UTC)


def test_nothing_held_prints_its_secret() -> None:
    codes = Codes(Secret("k" * 32), 8)
    totp = Totp.from_base32(SECRET.lower())
    assert repr(codes) == "Codes(digits=8)"
    assert repr(totp) == "Totp(digits=None)"
    assert repr(totp.digits(7)) == "Totp(digits=7)"
    assert totp.base32().expose() == SECRET
    assert SECRET not in repr(totp.uri("Notes", "ada"))


def test_no_traceback_of_a_refusal_shows_what_was_handed_as_a_text() -> None:
    # Each is written in two halves, as a traceback shows the lines it is of.
    shown = raising(lambda: Totp.from_base32("no-base32" + "-at-all"))
    assert "TokenError" in shown
    assert "no-base32-at-all" not in shown.lower()
    past = raising(lambda: Totp.from_base32(SECRET).check(NOW, "9182" + "7364", after=-1))
    assert "TokenError" in past
    assert "91827364" not in past


def test_half_of_a_character_is_in_no_secret_and_no_code() -> None:
    # An error of Python's own would carry the whole of either.
    with pytest.raises(TokenError) as refused:
        Totp.from_base32(SECRET + "\udcff")
    assert refused.value.kind == "bad_secret"
    assert Totp.from_base32(SECRET).check(NOW, "12345\udcff") is None


def test_what_is_written_wrong_is_refused() -> None:
    with pytest.raises(TokenError) as refused:
        Totp.from_base32("not base32")
    assert refused.value.kind == "bad_secret"
    totp = Totp.from_base32(SECRET)
    for issuer in ("No:tes", "", "n" * (MOST_SUBJECT_BYTES + 1)):
        with pytest.raises(TokenError) as label:
            totp.uri(issuer, "ada")
        assert label.value.kind == "bad_label"
    assert "issuer=" + "n" * MOST_SUBJECT_BYTES in totp.uri("n" * MOST_SUBJECT_BYTES, "a").expose()
    key, naive, nonce = Key("e1", pem=pem()), datetime(2027, 1, 15), bytes(16)
    with pytest.raises(ValueError, match="time zone"):
        mint(key, "invite", 60, naive, nonce)


def test_the_constants_are_the_crates() -> None:
    crate = tables("token")
    assert (
        crate["MOST_SUBJECT_BYTES"],
        crate["TOTP_STEP"],
        crate["TOTP_DIGITS"],
    ) == (MOST_SUBJECT_BYTES, TOTP_STEP, TOTP_DIGITS)
