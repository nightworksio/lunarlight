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
        raise FunctionError("syntax_error")


def test_what_a_function_raises_else_is_raised_once() -> None:
    calls = 0

    def broken(call: Call) -> str:
        nonlocal calls
        calls += 1
        raise RuntimeError("the price list is gone")

    formatter = Formatter("en", False, {"own": broken})
    message = Message.parse("{$x :own} {$x :own}")
    with pytest.raises(RuntimeError, match="the price list is gone"):
        formatter.format(message, {"x": 1})
    assert calls == 1


def test_a_function_is_a_message_function_or_a_callable() -> None:
    with pytest.raises(TypeError, match="a function is a MessageFunction or a callable"):
        Formatter("en", False, {"own": 1})  # type: ignore[dict-item]
    message = Message.parse(".local $x = {x :own}\n.match $x\nx {{x}}\n* {{other}}")
    selects: Resolved = {"value": "x", "text": "x", "selects": True}
    formatter = Formatter("en", False, {"own": lambda call: selects})
    with pytest.raises(TypeError, match="a function that selects is a MessageFunction"):
        formatter.format(message)


@pytest.mark.parametrize(
    ("answer", "raised", "said"),
    [
        (1, TypeError, "a function answers text or what it resolved to"),
        ({"text": "x"}, TypeError, "a function resolves to a value"),
        ({"value": None, "text": "x"}, TypeError, "a function resolves to a value"),
        ({"value": "x", "text": "x", "colour": "red"}, TypeError, "colour is no field of what a function resolved to"),
        ({"value": "x"}, TypeError, "a function resolves to a text or the error that stops it"),
        ({"value": "x", "text": {"error": "bad_option", "more": 1}}, TypeError, "a text or the error that stops it"),
        ({"value": "x", "text": {}}, TypeError, "a text or the error that stops it"),
        ({"value": "x", "text": {"a": "bad_option"}}, TypeError, "a text or the error that stops it"),
        ({"value": "x", "text": {"z": "bad_option"}}, TypeError, "a text or the error that stops it"),
        ({"value": "x", "text": {"error": 1}}, TypeError, "a text or the error that stops it"),
        ({"value": "x", "text": {"error": "wrong"}}, ValueError, "wrong is no kind of error a function gives"),
        ({"value": "x", "text": "x", "options": None}, TypeError, "the options are a mapping of Inputs"),
        ({"value": "x", "text": "x", "options": {"a": "b"}}, TypeError, "an option is an Input"),
        ({"value": "x", "text": "x", "options": {"a": Input("b", None)}}, TypeError, "a mapping of Inputs"),  # type: ignore[arg-type]
        ({"value": "x", "text": "x", "direction": 5}, TypeError, "a direction is ltr or rtl"),
        ({"value": "x", "text": "x", "direction": "up"}, ValueError, "up is no direction; it is ltr or rtl"),
        ({"value": "x", "text": "x", "selects": 1}, TypeError, "whether a value selects is true or false"),
        ({"value": "x", "text": "x", "selects": None}, TypeError, "whether a value selects is true or false"),
        ({"value": "x", "text": "x", "errors": None}, TypeError, "a list of strings was expected"),
        ({"value": "x", "text": "x", "errors": "bad_option"}, TypeError, "a list of strings was expected"),
        ({"value": "x", "text": "x", "errors": ["wrong"]}, ValueError, "wrong is no kind of error a function gives"),
        ({"value": object(), "text": {"error": "wrong"}}, ValueError, "wrong is no kind of error a function gives"),
        ({"value": object(), "text": "x"}, TypeError, "a message takes a text, a list of texts or a number"),
    ],
)
def test_what_no_function_answers_is_refused(answer: object, raised: type[Exception], said: str) -> None:
    calls = 0

    def own(call: Call) -> Resolved:
        nonlocal calls
        calls += 1
        answered: Resolved = answer  # type: ignore[assignment]
        return answered

    formatter = Formatter("en", False, {"own": own})
    message = Message.parse("{$x :own} {$x :own}")
    with pytest.raises(raised, match=said):
        formatter.format(message, {"x": 1})
    assert calls == 1


def test_a_direction_that_is_none_is_none() -> None:
    def own(call: Call) -> Resolved:
        return {"value": "x", "text": "y", "direction": None}

    assert Formatter("en", False, {"own": own}).format(Message.parse("{$x :own}"), {"x": 1}).parts == [{"value": "y"}]


@pytest.mark.parametrize(
    ("selected", "said"),
    [
        (("x",), "a function selects with a Selection"),
        (Selection("x"), "a list of strings was expected"),
        (Selection(["x"], None), "a list of strings was expected"),  # type: ignore[arg-type]
        (Selection([1]), "a list of strings was expected"),  # type: ignore[list-item]
    ],
)
def test_what_no_selector_answers_is_refused(selected: object, said: str) -> None:
    class Own:
        def format(self, call: Call) -> Resolved:
            return {"value": "x", "text": "x", "selects": True}

        def select(self, value: Input, keys: list[str], locale: str) -> Selection:
            answered: Selection = selected  # type: ignore[assignment]
            return answered

    message = Message.parse(".local $x = {x :own}\n.match $x\nx {{x}}\n* {{other}}")
    formatter = Formatter("en", False, {"own": Own()})
    with pytest.raises(TypeError, match=said):
        formatter.format(message)
