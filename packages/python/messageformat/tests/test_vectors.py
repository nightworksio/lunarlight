"""Every vector of ``vectors/messageformat/`` a binding answers, through this
package as the bridge's own runner answers it, and the constants of the
crate's ``tables.json``. The functions of the conformance suite, which its
README describes, are the application's own: this test answers them as an
application's callable does."""

from __future__ import annotations

from collections.abc import Callable, Iterable
from typing import Any

from lunarlight.messageformat import (
    FUNCTION_ERROR_KINDS,
    Call,
    Formatter,
    FunctionError,
    Message,
    Number,
    PluralForms,
    PluralRules,
    Resolved,
    Unevaluable,
    Unreadable,
    is_function_error,
)
from lunarlight_testing import answer_every, shared, tables, texts, vector


def each(asked: dict[str, Any], answer: Callable[[str, Any], Any]) -> dict[str, Any]:
    """What ``answer`` gives for each entry of an object, under its name."""
    return {name: answer(name, one) for name, one in asked.items()}


def under_texts(given: Any, answer: Callable[[str], Any]) -> dict[str, Any]:
    """What ``answer`` gives for each of the texts, under the text."""
    held = texts(given)
    assert held is not None
    return {text: answer(text) for text in held}


def errors(found: Iterable[Any]) -> list[list[Any]]:
    return [[one.kind, one.start, one.end] for one in found]


def findings(found: Iterable[Any]) -> list[list[Any]]:
    # The category a slip of a key meant follows the place, where there is one.
    return [[one.kind, one.name, one.start, one.end] + ([] if one.meant is None else [one.meant]) for one in found]


def parse(text: str, syntax: str) -> Any:
    try:
        Message.parse(text, syntax)
    except Unreadable as refused:
        return errors(refused.errors)
    return True


def arguments(message: Message) -> Any:
    return {name: [one.kinds, one.start, one.end] for name, one in message.arguments().items()}


def plural(asked: dict[str, Any], rules: Callable[[str], PluralRules]) -> Any:
    return each(asked, lambda locale, numbers: under_texts(numbers, rules(locale).category))


def plural_samples(asked: dict[str, Any]) -> Any:
    kinds = {"cardinal": PluralRules.cardinal, "ordinal": PluralRules.ordinal}
    return each(asked, lambda kind, locales: {locale: kinds[kind](locale).samples() for locale in locales})


def plural_forms(read: Callable[[], PluralForms | None]) -> Any:
    try:
        forms = read()
    except Unreadable as refused:
        return errors(refused.errors)[0]
    return None if forms is None else str(forms)


def plural_evaluate(asked: dict[str, Any]) -> Any:
    def counted(forms: PluralForms, count: str) -> Any:
        try:
            form = forms.form(count)
        except ValueError as refused:
            return str(refused)
        try:
            value: Any = str(forms.evaluate(count))
        except Unevaluable as refused:
            value = refused.kind
        return [value, form]

    return each(
        asked, lambda value, counts: under_texts(counts, lambda count: counted(PluralForms.parse(value), count))
    )


FIELDS = {
    "unevaluable": ["kind", "count", "error"],
    "out_of_range": ["kind", "count", "value"],
    "unused_form": ["kind", "form"],
    "shared_form": ["kind", "form", "categories"],
    "split_category": ["kind", "category", "forms"],
}


def plural_categories(asked: dict[str, Any]) -> Any:
    def mapped(locale: str, value: str) -> Any:
        mapping = PluralForms.parse(value).categories(locale)
        listed = [[finding.get(field) for field in FIELDS[finding["kind"]]] for finding in mapping["findings"]]
        return {"forms": mapping["forms"], "names": mapping["names"], "findings": listed}

    return each(asked, lambda locale, values: under_texts(values, lambda value: mapped(locale, value)))


def conformance(call: Call) -> Resolved | None:
    """The functions of the conformance suite, as an application's callable
    answers a call of one."""
    kinds = {"test:function": (True, True), "test:format": (True, False), "test:select": (False, True)}
    if call.name not in kinds:
        return None
    kind_writes, kind_chooses = kinds[call.name]
    operand = call.operand or {}
    written = operand_number(operand)
    options = called_options(operand, call.options)
    text, keys = rounded(written, options.get("decimalPlaces", ""))
    fails = options.get("fails", "")
    can_write, can_choose = FAILS.get(fails, (True, True))
    writes, chooses = kind_writes and can_write, kind_chooses and can_choose
    resolved: Resolved = {
        "value": {"number": written},
        "options": options,
        "chooses": keys if chooses else None,
        "errors": [] if fails in FAILS else ["bad_option"],
    }
    if writes:
        resolved["text"] = text
    else:
        resolved["text_error"] = "bad_option"
    return resolved


FAILS: dict[str, tuple[bool, bool]] = {
    "": (True, True),
    "never": (True, True),
    "format": (False, True),
    "select": (True, False),
    "always": (False, False),
}
"""What the conformance functions' ``fails`` option leaves one able to do,
by its value: write, and choose."""


def operand_number(operand: dict[str, Any]) -> str:
    """The number a conformance function is called on, as text, and a bad
    operand where the operand holds none."""
    held = operand.get("value")
    if isinstance(held, dict) and isinstance(held.get("number"), str):
        written: str = held["number"]
    elif isinstance(held, str):
        written = held
    else:
        raise FunctionError("bad_operand")
    # A text that is no number is a bad operand, as MF2 reads a number.
    try:
        PluralRules.cardinal("en").category(written)
    except ValueError:
        raise FunctionError("bad_operand") from None
    return written


def called_options(operand: dict[str, Any], given: dict[str, Any]) -> dict[str, str]:
    """The options a conformance function is called with: the operand's
    own, where every one of them is a text, under those ``given``."""
    options: dict[str, str] = {}
    if isinstance(operand.get("options"), dict) and all(isinstance(one, str) for one in operand["options"].values()):
        options.update(operand["options"])
    options.update(given)
    return options


def rounded(written: str, places: str) -> tuple[str, list[str]]:
    """``written`` as a conformance function writes it to ``places`` decimal
    places, and the keys it chooses for it, which only 1 has; a bad option
    where ``places`` is neither 0 nor 1."""
    whole, _, fraction = written.partition(".")
    fraction = fraction or "0"
    if places in ("", "0"):
        text, keys = whole, ["1"]
    elif places == "1":
        text, keys = f"{whole}.{fraction[:1]}", ["1.0", "1"]
    else:
        raise FunctionError("bad_option")
    return text, keys if written == "1" else []


def written(asked: dict[str, Any], syntax: str, expected: dict[str, Any]) -> Any:
    """What is asked of a message that is written: all that ``expected`` has."""
    arguments = {
        name: Number(value["number"]) if isinstance(value, dict) else value
        for name, value in (asked.get("arguments") or {}).items()
    }
    formatter = Formatter(asked.get("locale", "en"), asked.get("isolate"), conformance)
    try:
        formatted = formatter.format(Message.parse(asked["message"], syntax), arguments)
        answer = {"text": formatted.text, "parts": formatted.parts, "errors": formatted.errors}
    except Unreadable as refused:
        answer = {"text": "", "parts": [], "errors": refused.errors}
    kinds = [one.kind for one in answer["errors"]]

    def one(question: str, wanted: Any) -> Any:
        if question in ("text", "parts"):
            return answer[question]
        if question == "errors":
            return errors(answer["errors"])
        if question == "an_error":
            return wanted if any(kind in kinds for kind in wanted) else kinds
        raise AssertionError(f"{question} is nothing to ask")

    return each(expected, one)


def answer(given: dict[str, Any], expected: Any) -> Any:
    syntax = given.get("syntax", "mf2")
    ((asked, held),) = [(key, value) for key, value in given.items() if key != "syntax"]

    def read(text: str) -> Message:
        return Message.parse(text, syntax)

    if asked == "parse":
        return under_texts(held, lambda text: parse(text, syntax))
    if asked == "arguments":
        return under_texts(held, lambda text: arguments(read(text)))
    if asked == "check":
        return each(
            held, lambda locale, messages: under_texts(messages, lambda text: findings(read(text).check(locale)))
        )
    if asked == "compare":
        return each(
            held,
            lambda source, messages: under_texts(messages, lambda text: findings(read(text).compare(read(source)))),
        )
    if asked == "format":
        assert len(held) == len(expected)
        return [written(one, syntax, wanted) for one, wanted in zip(held, expected, strict=True)]
    if asked == "cardinal":
        return plural(held, PluralRules.cardinal)
    if asked == "ordinal":
        return plural(held, PluralRules.ordinal)
    if asked == "plural_forms":
        return under_texts(held, lambda text: plural_forms(lambda: PluralForms.parse(text)))
    if asked == "plural_header":
        return under_texts(held, lambda text: plural_forms(lambda: PluralForms.from_header(text)))
    if asked == "plural_evaluate":
        return plural_evaluate(held)
    if asked == "plural_categories":
        return plural_categories(held)
    if asked == "plural_samples":
        return plural_samples(held)
    raise AssertionError(f"{asked} is nothing to ask")


def test_every_vector_is_answered_as_it_expects() -> None:
    def one(case_text: tuple[str, str]) -> tuple[Any, Any]:
        case, text = case_text
        given, expected = vector(text, "messageformat", case)
        return expected, {"ok": answer(given, expected["ok"])}

    assert answer_every(((case, (case, text)) for case, text in shared("messageformat")), one) > 0


def test_the_constants_are_the_crates() -> None:
    assert list(FUNCTION_ERROR_KINDS) == tables("messageformat")["FUNCTION_ERROR_KINDS"]
    assert all(is_function_error(kind) for kind in FUNCTION_ERROR_KINDS)
    assert not is_function_error("no_such_kind")
