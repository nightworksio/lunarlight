"""Every vector of ``vectors/messageformat/`` a binding answers, through this
package as the bridge's own runner answers it, and the constants of the
crate's ``tables.json``. The functions of the conformance suite, which its
README describes, are the application's own: this test answers them as an
application's ``MessageFunction`` does."""

from __future__ import annotations

import re
from collections.abc import Callable, Iterable, Mapping
from typing import Any

from lunarlight.messageformat import (
    FUNCTION_ERROR_KINDS,
    Call,
    Formatter,
    FunctionError,
    Input,
    Message,
    MessageFunction,
    Number,
    PluralForms,
    PluralRules,
    Pseudo,
    PseudoRefused,
    Resolved,
    Selection,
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
    return [[one.kind, one.line, one.start, one.end] for one in found]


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


def pseudo(groups: list[dict[str, Any]], syntax: str) -> Any:
    """Each message of each group as its options write it, or why it is not
    written: the kind, and for a message that cannot be read its first
    error."""

    def written(options: dict[str, Any], text: str) -> Any:
        try:
            held = Pseudo.preset(options["preset"]) if "preset" in options else Pseudo(**options)
            return held.laravel(text) if syntax == "laravel" else held.write(text, syntax)
        except PseudoRefused as refused:
            return [refused.kind]
        except Unreadable as refused:
            return errors(refused.errors)[0]

    def answered(group: dict[str, Any]) -> Any:
        return under_texts(group["messages"], lambda text: written(group["options"], text))

    return [answered(group) for group in groups]


def pseudo_keeping(groups: list[dict[str, Any]], syntax: str | None) -> Any:
    """Each text of each group as its options write it around the ranges
    under it, or why it is not written: a text of no syntax where
    ``syntax`` is None, and otherwise a message of it or of Laravel."""

    def written(options: dict[str, Any], text: str, keep: list[Any]) -> Any:
        try:
            held = Pseudo.preset(options["preset"]) if "preset" in options else Pseudo(**options)
            if syntax is None:
                return held.keeping(text, keep)
            if syntax == "laravel":
                return held.laravel_keeping(text, keep)
            return held.write_keeping(text, keep, syntax)
        except PseudoRefused as refused:
            return [refused.kind]
        except Unreadable as refused:
            return errors(refused.errors)[0]

    def answered(group: dict[str, Any]) -> Any:
        return each(group["messages"], lambda text, keep: written(group["options"], text, keep))

    return [answered(group) for group in groups]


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


class Conformance:
    """A function of the conformance suite: ``test:function`` writes and
    selects, ``test:format`` only writes, and ``test:select`` only selects."""

    def __init__(self, writes: bool, selects: bool) -> None:
        self.writes = writes
        self.selects = selects

    def format(self, call: Call) -> Resolved:
        if call.operand is None:
            raise FunctionError("bad_operand")
        number = operand_number(call.operand.value)
        options = {**call.operand.options, **call.options}
        whole, _, fraction = str(number).partition(".")
        places = option(options, "decimalPlaces")
        if places in ("", "0"):
            text = whole
        elif places == "1":
            text = f"{whole}.{(fraction or '0')[:1]}"
        else:
            raise FunctionError("bad_option")
        fails = option(options, "fails")
        writes = self.writes and fails not in ("format", "always")
        return {
            "value": number,
            "options": options,
            "text": text if writes else {"error": "bad_option"},
            "selects": self.selects,
            "errors": [] if fails in ("", "never", "select", "format", "always") else ["bad_option"],
        }

    def select(self, value: Input, keys: list[str], locale: str) -> Selection:
        if option(value.options, "fails") in ("select", "always"):
            raise FunctionError("bad_selector")
        number = str(operand_number(value.value))
        best = ["1.0", "1"] if option(value.options, "decimalPlaces") == "1" else ["1"]
        return Selection([key for key in best if number == "1" and key in keys], [key for key in keys if bad(key)])


class Localed:
    """``:test:locale``, which selects by the locale it is given: it writes
    the text or number it is given as it is, and matches the key that is the
    locale."""

    def format(self, call: Call) -> Resolved:
        value = call.operand.value if call.operand is not None else None
        if not isinstance(value, str | Number):
            raise FunctionError("bad_operand")
        return {"value": value, "text": str(value), "selects": True}

    def select(self, value: Input, keys: list[str], locale: str) -> Selection:
        return Selection([key for key in keys if key == locale])


class Answering:
    """``:test:answer``, which answers what a message holds as it is: its
    ``answer`` when it is asked to format, and its ``selection`` when it is
    asked to select."""

    def __init__(self, answer: Any, selection: Selection | None) -> None:
        self.answer = answer
        self.selection = selection

    def format(self, call: Call) -> Resolved:
        answered: Resolved = self.answer
        return answered

    def select(self, value: Input, keys: list[str], locale: str) -> Selection:
        assert self.selection is not None
        return self.selection


def held_input(given: Any) -> Any:
    """An option an answer holds, as the Input a function answers it as, or
    as it is where it is no value with options of its own, or a field of
    another name beside it: an Input holds neither."""
    if not isinstance(given, dict) or "value" not in given or not set(given) <= {"value", "options"}:
        return given
    return Input(given["value"], held_options(given.get("options", {})))


def held_options(given: Any) -> Any:
    """The options an answer holds, each an Input where it is one."""
    if not isinstance(given, dict):
        return given
    return {name: held_input(one) for name, one in given.items()}


def held_answer(given: Any) -> Any:
    """An answer a message holds, its options as Inputs, and otherwise as it
    is."""
    if not isinstance(given, dict) or "options" not in given:
        return given
    return {**given, "options": held_options(given["options"])}


CONFORMANCE: dict[str, MessageFunction] = {
    "test:function": Conformance(True, True),
    "test:format": Conformance(True, False),
    "test:select": Conformance(False, True),
    "test:locale": Localed(),
}
"""The functions of the conformance suite, and ``:test:locale``, by their
names."""


def operand_number(value: Any) -> Number:
    """The number a conformance function is called on, and a bad operand
    where the value is none."""
    if isinstance(value, Number):
        return value
    if not isinstance(value, str):
        raise FunctionError("bad_operand")
    try:
        return Number(value)
    except ValueError:
        raise FunctionError("bad_operand") from None


def option(options: Mapping[str, Input], name: str) -> str:
    """The text of an option: empty where it is not there, and ``[]`` where
    it is a list, which is none of the values an option of theirs takes."""
    given = options.get(name)
    if given is None:
        return ""
    if isinstance(given.value, str):
        return given.value
    if isinstance(given.value, list):
        return "[]"
    return str(given.value)


def bad(key: str) -> bool:
    """Whether ``key`` is no number, which a conformance function finds bad."""
    try:
        Number(key)
    except ValueError:
        return True
    return False


MISANSWERED = re.compile(
    "|".join(
        [
            "a function answers text or what it resolved to",
            "a function resolves to a value",
            "a function resolves to a text or the error that stops it",
            "the options are a mapping of Inputs",
            "an option is an Input",
            "a direction is ltr or rtl",
            "whether a value selects is true or false",
            "a list of strings was expected",
            "a function selects with a Selection",
            r"a message takes a text, a list of texts or a number, not \w+",
            ".+ is no field of what a function resolved to",
            ".+ is no kind of error a function gives",
            ".+ is no direction; it is ltr or rtl",
        ]
    )
)
"""What this package refuses an answer of a function's with where it has
no shape an answer has, each of which the bridge refuses as a ``request``.
A refusal said otherwise, such as of a number no message is given, is of
another kind, and fails the vector."""


def misanswered(refusal: Exception) -> bool:
    """Whether ``refusal`` is this package's refusal of an answer in no shape
    an answer has."""
    return type(refusal) in (TypeError, ValueError) and MISANSWERED.fullmatch(str(refusal)) is not None


def outcome(formatter: Formatter, text: str, syntax: str, arguments: dict[str, Any]) -> dict[str, Any]:
    """What formatting ``text`` comes to: its text, parts and errors, the
    errors of a message that cannot be read, or a refusal as a ``request``
    where a function answered in no shape an answer has."""
    try:
        formatted = formatter.format(Message.parse(text, syntax), arguments)
        return {"text": formatted.text, "parts": formatted.parts, "errors": formatted.errors}
    except Unreadable as refused:
        return {"text": "", "parts": [], "errors": refused.errors}
    except (TypeError, ValueError) as refusal:
        if not misanswered(refusal):
            raise
        return {"text": "", "parts": [], "errors": [], "refused": "request"}


def questioned(answer: dict[str, Any]) -> Callable[[str, Any], Any]:
    """How each question a vector asks of a written message is answered from
    ``answer``."""
    kinds = [one.kind for one in answer["errors"]]

    def one(question: str, wanted: Any) -> Any:
        if question == "refused":
            return answer.get("refused")
        if question in ("text", "parts"):
            return answer[question]
        if question == "errors":
            return errors(answer["errors"])
        if question == "an_error":
            return wanted if any(kind in kinds for kind in wanted) else kinds
        raise AssertionError(f"{question} is nothing to ask")

    return one


def written(asked: dict[str, Any], syntax: str, expected: dict[str, Any]) -> Any:
    """What is asked of a message that is written: all that ``expected`` has."""
    arguments = {
        name: Number(value["number"]) if isinstance(value, dict) else value
        for name, value in (asked.get("arguments") or {}).items()
    }
    selection = asked.get("selection")
    if selection is not None and ("matches" not in selection or not set(selection) <= {"matches", "bad"}):
        # A Selection holds its matches and its bad keys, and nothing else.
        return expected
    answering = Answering(held_answer(asked.get("answer")), None if selection is None else Selection(**selection))
    formatter = Formatter(asked.get("locale", "en"), asked.get("isolate"), {**CONFORMANCE, "test:answer": answering})
    return each(expected, questioned(outcome(formatter, asked["message"], syntax, arguments)))


def answer(given: dict[str, Any], expected: Any) -> Any:
    syntax = given.get("syntax", "mf2")
    ((asked, held),) = [(key, value) for key, value in given.items() if key != "syntax"]

    def read(text: str) -> Message:
        return Message.parse(text, syntax)

    if asked == "parse":
        return under_texts(held, lambda text: parse(text, syntax))
    if asked == "arguments":
        return under_texts(held, lambda text: arguments(read(text)))
    if asked == "pseudo":
        return pseudo(held, syntax)
    if asked == "pseudo_laravel":
        return pseudo(held, "laravel")
    if asked == "pseudo_keeping":
        return pseudo_keeping(held, None)
    if asked == "pseudo_write_keeping":
        return pseudo_keeping(held, syntax)
    if asked == "pseudo_laravel_keeping":
        return pseudo_keeping(held, "laravel")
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
