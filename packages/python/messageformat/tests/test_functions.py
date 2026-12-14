"""An application's own functions beyond what the vectors ask: what a function
is given, how a selector is asked, and what a function raises."""

from __future__ import annotations

import pytest

from lunarlight.messageformat import (
    Call,
    Formatter,
    FunctionError,
    Input,
    Message,
    Number,
    Resolved,
    Selection,
)


class Gender:
    """A function that selects by the text it is given."""

    def __init__(self) -> None:
        self.asked: list[tuple[Input, list[str], str]] = []

    def format(self, call: Call) -> Resolved:
        value = call.operand.value if call.operand is not None else ""
        return {"value": value, "text": "x", "selects": True}

    def select(self, value: Input, keys: list[str], locale: str) -> Selection:
        self.asked.append((value, keys, locale))
        if value.value == "f":
            return Selection(["f", "x"], ["é"])
        return Selection(["x", "f"])


def test_a_function_that_selects_is_asked_of_with_the_keys_of_its_variants() -> None:
    gender = Gender()
    formatter = Formatter("en", False, {"shop:gender": gender})
    message = Message.parse(".local $g = {$who :shop:gender}\n.match $g\nf {{f}}\nx {{x}}\né {{é}}\n* {{other}}")
    chosen = formatter.format(message, {"who": "f"})
    assert chosen.text == "f"
    assert [error.kind for error in chosen.errors] == ["bad_variant_key"]
    assert gender.asked == [(Input("f", {}), ["f", "x", "é"], "en")]
    assert formatter.format(message, {"who": "m"}).text == "x"


def test_a_function_is_given_its_operand_and_options_each_as_a_value_and_its_options() -> None:
    calls: list[Call] = []

    def own(call: Call) -> Resolved:
        calls.append(call)
        return {"value": "v", "text": "v", "options": {"k": Input(Number("1.0"))}}

    def following(call: Call) -> str:
        calls.append(call)
        return "w"

    formatter = Formatter("en", False, {"own": own, "next": following})
    message = Message.parse(".local $a = {$x :own k=$y j=|w|} {{{$a :next}}}")
    assert formatter.format(message, {"x": 1, "y": "z"}).text == "w"
    first, second = calls
    assert first.locale == "en"
    assert first.operand == Input(Number("1"), {})
    assert first.options == {"j": Input("w", {}), "k": Input("z", {})}
    assert first.variable == ["k"]
    assert second.operand == Input("v", {"k": Input(Number("1.0"), {})})


def test_a_function_that_fails_says_why() -> None:
    def fails(call: Call) -> str:
        raise FunctionError("bad_option")

    formatted = Formatter("en", False, {"own": fails}).format(Message.parse("{$x :own} {$x :none}"), {"x": 1})
    assert formatted.text == "{$x} {$x}"
    assert [error.kind for error in formatted.errors] == ["bad_option", "unknown_function"]
    assert str(FunctionError("bad_operand")) == "bad_operand"
    with pytest.raises(ValueError, match="syntax_error is no kind of error a function gives"):
        FunctionError("syntax_error")


def test_what_a_function_raises_else_is_raised_once() -> None:
    calls = 0

    def broken(call: Call) -> str:
        nonlocal calls
        calls += 1
        raise RuntimeError("the price list is gone")

    with pytest.raises(RuntimeError, match="the price list is gone"):
        Formatter("en", False, {"own": broken}).format(Message.parse("{$x :own} {$x :own}"), {"x": 1})
    assert calls == 1


def test_a_function_is_a_message_function_or_a_callable() -> None:
    with pytest.raises(TypeError, match="a function is a MessageFunction or a callable"):
        Formatter("en", False, {"own": 1})  # type: ignore[dict-item]
    message = Message.parse(".local $x = {x :own}\n.match $x\nx {{x}}\n* {{other}}")
    selects: Resolved = {"value": "x", "text": "x", "selects": True}
    with pytest.raises(TypeError, match="a function that selects is a MessageFunction"):
        Formatter("en", False, {"own": lambda call: selects}).format(message)
