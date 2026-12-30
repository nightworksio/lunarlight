"""A message written as a pseudo-localised one beyond what the vectors ask:
the bounds and the presets held to the crate's, each bound at and past it,
and each refusal by its class, its kind and its words."""

from __future__ import annotations

import pytest

from lunarlight.messageformat import Message, Pseudo, PseudoRefused, Unreadable
from lunarlight_testing import tables

MF1 = "mf1"
EXPANDED = "expanded"
ACCENTED = "accented"
SHARE = "share_out_of_bounds"
SHARE_SAID = "the text is lengthened by 200 in 100 at most"
LONG = "bracket_too_long"
LONG_SAID = "a bracket is 16 bytes at most"
CHARACTER = "bracket_character"
CHARACTER_SAID = "a bracket holds no control character and none of {}#'\\|.<>:"


def test_the_bounds_are_the_crates() -> None:
    held = tables("messageformat")
    assert held["PSEUDO_MOST_SHARE"] == Pseudo.MOST_SHARE
    assert held["PSEUDO_MOST_BRACKET_BYTES"] == Pseudo.MOST_BRACKET_BYTES


def test_a_preset_is_the_options_the_crate_gives_it() -> None:
    presets = tables("messageformat")["PSEUDO_PRESETS"]
    assert list(presets) == [ACCENTED, "bracketed", EXPANDED]
    for name, options in presets.items():
        own = Pseudo(options["accents"], options["share"], options["open"], options["close"])
        for text in ("Hello {$name}!", "{{}}", ""):
            assert Pseudo.preset(name).write(text) == own.write(text), name


def test_a_message_is_written_in_the_syntax_it_is_read_in() -> None:
    expanded = Pseudo.preset(EXPANDED)
    assert expanded.write("Hello {name}!", MF1) == "[Ĥéļļö~~ {name}!~]"
    assert expanded.write("Hello, {$name}!") == "[Ĥéļļö,~~~ {$name}!~]"
    assert Pseudo.preset(ACCENTED).write("Hi") == "Ĥí"
    assert Pseudo.preset("bracketed").write("Hi", "mf2") == "[Hi]"
    assert Pseudo(False, 200, "(", ")").write("ab", MF1) == "(ab~~~~)"
    assert Pseudo(True, 0, "", "").write("ab") == "áƀ"
    longest = "é" * 8
    assert Pseudo(False, 0, longest, longest).write("a") == f"{longest}a{longest}"


def test_a_plain_message_of_laravel_is_written_by_its_segments() -> None:
    expanded = Pseudo.preset(EXPANDED)
    assert expanded.laravel("{0} None|[1,*] Some :n") == "{0} [Ñöñé~~]|[1,*] [Šöɱé~~ :n]"
    assert expanded.laravel("Hi :Name") == "[Ĥí~ :Name]"
    # What no syntax of a message reads is a text of Laravel.
    assert expanded.laravel("{a") == "[{á~]"
    assert Pseudo.preset("bracketed").laravel("5") == "5"
    assert Pseudo.preset("bracketed").laravel("5 a") == "[5 a]"


def test_a_text_is_written_around_what_it_keeps() -> None:
    expanded = Pseudo.preset(EXPANDED)
    assert expanded.keeping("Hello {{name}}!", [(6, 14)]) == "[Ĥéļļö {{name}}!~~~]"
    assert expanded.keeping("a%s", iter([(1, 3)])) == "[á~%s]"
    assert expanded.keeping("a", []) == "[á~]"


def test_a_message_is_written_around_what_it_keeps_in_its_texts() -> None:
    expanded = Pseudo.preset(EXPANDED)
    assert expanded.write_keeping("Hi &amp; {name}", [(3, 8)], "mf1") == "[Ĥí~ &amp; {name}]"
    assert expanded.write_keeping("a \\{x\\} b", [(2, 7)]) == "[á \\{x\\} ƀ~]"
    assert expanded.write_keeping("a", []) == expanded.write("a")
    assert expanded.laravel_keeping("Hi %s, :name", [(3, 5)]) == "[Ĥí %s,~~ :name]"
    assert expanded.laravel_keeping("a", iter([])) == expanded.laravel("a")
    with pytest.raises(PseudoRefused, match="the ranges to keep"):
        expanded.write_keeping("ab", [(2, 1)])
    with pytest.raises(PseudoRefused, match="the ranges to keep"):
        expanded.laravel_keeping("ab", [(-1, 1)])
    # A message is read before its ranges are looked at.
    with pytest.raises(Unreadable):
        expanded.write_keeping("{", [(-1, 1)], "mf1")
    with pytest.raises(TypeError, match=r"^a place is a whole number$"):
        expanded.write_keeping("ab", [(0, 1.0)])  # type: ignore[list-item]
    with pytest.raises(TypeError, match=r"^a place is a whole number$"):
        expanded.laravel_keeping("ab", [("0", 1)])  # type: ignore[list-item]


@pytest.mark.parametrize("keep", [[(2, 1)], [(0, 3)], [(-1, 1)], [(0, 10**30)], [(0, 1), (0, 1)]])
def test_a_range_out_of_its_place_is_refused(keep: list[tuple[int, int]]) -> None:
    expanded = Pseudo.preset(EXPANDED)
    with pytest.raises(PseudoRefused) as refused:
        expanded.keeping("ab", keep)
    said = "the ranges to keep are in order, within the text and between its characters"
    assert (refused.value.kind, str(refused.value)) == ("keep_out_of_place", said)


@pytest.mark.parametrize("place", [True, 1.0, "1", None])
def test_a_place_that_is_no_whole_number_is_a_type_error(place: object) -> None:
    expanded = Pseudo.preset(EXPANDED)
    for one in ((place, 1), (0, place)):
        with pytest.raises(TypeError, match=r"^a place is a whole number$"):
            expanded.keeping("ab", [one])  # type: ignore[list-item]


@pytest.mark.parametrize(
    ("share", "opening", "closing", "kind", "said"),
    [
        (201, "", "", SHARE, SHARE_SAID),
        (-1, "", "", SHARE, SHARE_SAID),
        (10**30, "{", "", SHARE, SHARE_SAID),
        (0, "x" * 17, "", LONG, LONG_SAID),
        (0, "", "é" * 8 + "x", LONG, LONG_SAID),
        (0, "<{", "", CHARACTER, CHARACTER_SAID),
        (0, "", "\0", CHARACTER, CHARACTER_SAID),
    ],
)
def test_options_past_their_bounds_are_refused_by_their_kind(
    share: int, opening: str, closing: str, kind: str, said: str
) -> None:
    with pytest.raises(PseudoRefused) as refused:
        Pseudo(True, share, opening, closing)
    assert (refused.value.kind, str(refused.value)) == (kind, said)
    assert isinstance(refused.value, ValueError)


@pytest.mark.parametrize("share", [True, 1.0, "1", None])
def test_a_share_that_is_no_whole_number_is_a_type_error(share: object) -> None:
    with pytest.raises(TypeError, match=r"^a share is a whole number$"):
        Pseudo(True, share, "", "")  # type: ignore[arg-type]


def test_a_preset_or_a_syntax_there_is_not_is_a_value_error() -> None:
    with pytest.raises(ValueError, match=r"^loud is no preset$") as refused:
        Pseudo.preset("loud")
    assert not isinstance(refused.value, PseudoRefused | Unreadable)
    accented = Pseudo.preset(ACCENTED)
    with pytest.raises(ValueError, match=r"^mf3 is no syntax; it is mf1 or mf2$") as refused:
        accented.write("{", "mf3")
    assert not isinstance(refused.value, PseudoRefused | Unreadable)


@pytest.mark.parametrize(("text", "syntax"), [("{a {b} c} {} {d", MF1), (".match $a * {{}}", "mf2")])
def test_a_message_that_cannot_be_read_is_the_unreadable_it_is_where_it_is_parsed(text: str, syntax: str) -> None:
    expanded = Pseudo.preset(EXPANDED)
    with pytest.raises(Unreadable) as parsed:
        Message.parse(text, syntax)
    with pytest.raises(Unreadable) as refused:
        expanded.write(text, syntax)
    assert (refused.value.kind, str(refused.value)) == (parsed.value.kind, str(parsed.value))
    assert refused.value.errors == parsed.value.errors
    assert refused.value.errors != []


def test_what_would_be_written_too_long_is_refused() -> None:
    most = tables("messageformat")["MESSAGE_MOST_BYTES"]
    accented = Pseudo.preset(ACCENTED)
    # An accented letter is two bytes.
    assert len(accented.write("a" * (most // 2), MF1).encode()) == most
    longer = "a" * (most // 2 + 1)
    with pytest.raises(PseudoRefused) as refused:
        accented.write(longer, MF1)
    assert refused.value.kind == "pseudo_too_long"
    assert str(refused.value) == f"the pseudo-localised message is longer than {most} bytes"
    assert len(accented.laravel("a" * (most // 2)).encode()) == most
    with pytest.raises(PseudoRefused) as refused:
        accented.laravel(longer)
    assert refused.value.kind == "pseudo_too_long"
