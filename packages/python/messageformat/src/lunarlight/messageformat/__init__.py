"""Reading, checking and writing translated messages, in ICU MessageFormat
(``mf1``) and MessageFormat 2 (``mf2``), CLDR's plural rules, and gettext's
``Plural-Forms``, with the engine of the Rust crate
``lunarlight-messageformat``, reached through ``lunarlight-native``.

A :class:`Message` is read once and then asked about: its arguments, what a
translator should look at in it, and how it differs from its source. A
:class:`Formatter` writes it for a locale, with arguments, and asks the
application's own functions by their names. A place is the first byte
of the message in UTF-8 and the one after the last, as in the vectors.
"""

from __future__ import annotations

import json
from collections.abc import Callable, Iterable, Mapping, Sequence
from decimal import Decimal
from types import MappingProxyType
from typing import Any, Final, NamedTuple, NotRequired, Protocol, TypedDict, final, runtime_checkable

import lunarlight_native
from lunarlight_native import Failed, Failure, Fault, Refusal, shown
from lunarlight_native import _native as native

__all__ = [
    "FUNCTION_ERROR_KINDS",
    "VERSION",
    "Argument",
    "Call",
    "Error",
    "Finding",
    "FormatFunction",
    "Formatted",
    "Formatter",
    "FunctionError",
    "Input",
    "Message",
    "MessageFunction",
    "Number",
    "PluralForms",
    "PluralRules",
    "Pseudo",
    "PseudoRefused",
    "Resolved",
    "Selection",
    "Unevaluable",
    "Unreadable",
    "is_function_error",
]

VERSION: Final = "0.0.0"
"""The version of this package, which every package of one release shares."""

lunarlight_native.require("messageformat", VERSION)

FUNCTION_ERROR_KINDS: Final = (
    "bad_selector",
    "bad_operand",
    "bad_option",
    "bad_variant_key",
    "unsupported_operation",
)
"""The kinds of error an application's function fails by: MF2's five."""


class Error(NamedTuple):
    """Something wrong with a message, by its kind and its place: the line
    its first byte is on, from 1, and its bytes of UTF-8 from ``start`` to
    ``end``. A message's lines end at ``\\n``, ``\\r\\n`` and a lone ``\\r``,
    and a ``Plural-Forms`` header's at ``\\n`` and ``\\r\\n``, as gettext
    splits it."""

    kind: str
    line: int
    start: int
    end: int


class Finding(NamedTuple):
    """What someone should look at in a message: its kind, the name it is
    about, its place, and for a slip of a key the category it meant."""

    kind: str
    name: str
    start: int
    end: int
    meant: str | None = None


class Argument(NamedTuple):
    """An argument of a message: the kinds of value it is taken for, and the
    first place it stands."""

    kinds: list[str]
    start: int
    end: int


class Unreadable(Refusal, ValueError):
    """A message or a ``Plural-Forms`` field that cannot be read, with every
    error found in it; its kind is the first's."""

    def __init__(self, kind: str, message: str, errors: Sequence[Error]) -> None:
        super().__init__(kind, message)
        self.errors = list(errors)


class Unevaluable(Refusal, ArithmeticError):
    """A ``Plural-Forms`` expression that has no value for a count:
    ``division_by_zero`` or ``too_deep``."""

    def __init__(self, kind: str, message: str) -> None:
        super().__init__(kind, message)


class FunctionError(Refusal):
    """What an application's function raises where it cannot answer, by one
    of :data:`FUNCTION_ERROR_KINDS`, such as ``bad_operand``: the message is
    written with the error, as it is for a function of the engine's own."""

    def __init__(self, kind: str) -> None:
        if kind not in FUNCTION_ERROR_KINDS:
            raise ValueError(f"{kind} is no kind of error a function gives")
        super().__init__(kind, kind)


class PseudoRefused(Refusal, ValueError):
    """Options of a :class:`Pseudo` past their bounds, a message it would
    write too long, or a range to keep out of its place:
    ``share_out_of_bounds``, ``bracket_too_long``, ``bracket_character``,
    ``pseudo_too_long`` or ``keep_out_of_place``."""

    def __init__(self, kind: str, message: str) -> None:
        super().__init__(kind, message)


def _errors(written: Sequence[Mapping[str, Any]]) -> list[Error]:
    return [Error(one["kind"], one["line"], one["start"], one["end"]) for one in written]


def _unreadable(said: Failed) -> Unreadable:
    return Unreadable(said.kind, said.message, _errors(said.detail.get("errors", [])))


def _unevaluable(said: Failed) -> Unevaluable:
    return Unevaluable(said.kind, said.message)


_KINDS: Final[Mapping[str, Callable[[Failed], Unevaluable]]] = {
    "division_by_zero": _unevaluable,
    "too_deep": _unevaluable,
}


def _pseudo_refused(said: Failed) -> PseudoRefused:
    return PseudoRefused(said.kind, said.message)


_PSEUDO_KINDS: Final[Mapping[str, Callable[[Failed], PseudoRefused]]] = {
    "share_out_of_bounds": _pseudo_refused,
    "bracket_too_long": _pseudo_refused,
    "bracket_character": _pseudo_refused,
    "pseudo_too_long": _pseudo_refused,
    "keep_out_of_place": _pseudo_refused,
}


def _raised(failure: Failure) -> Unevaluable | Fault | ValueError:
    return lunarlight_native.error(failure, _KINDS)


def is_function_error(kind: str) -> bool:
    """Whether ``kind`` names an error an application's function may answer
    with."""
    return native.messageformat_is_function_error(kind)


@final
class Number:
    """A number as MF2 writes one, held as its text, so that ``1.0`` stays
    ``1.0``: ``1e3`` is ``1000``.

    :raises ValueError: where ``text`` writes no number, or one with more
        digits than a message takes.
    """

    __slots__ = ("_text",)

    def __init__(self, text: str | int | Decimal) -> None:
        try:
            self._text = native.messageformat_number(str(text))
        except Failure as failure:
            raise _raised(failure) from None

    def __str__(self) -> str:
        return self._text

    @shown
    def __repr__(self) -> str:
        return f"Number({self._text!r})"

    def __eq__(self, other: object) -> bool:
        return isinstance(other, Number) and other._text == self._text

    def __hash__(self) -> int:
        return hash(self._text)


def _number(number: int | float | str | Decimal | Number) -> str:
    """A number as the engine reads one, from its text."""
    if isinstance(number, bool):
        raise TypeError("a bool is no number")
    if isinstance(number, float):
        return json.dumps(number)
    return str(number)


@final
class Message:
    """A message that was read, and has nothing wrong with it."""

    __slots__ = ("_native",)

    _native: native.Message

    def __init__(self) -> None:
        raise TypeError("a Message is read with Message.parse")

    @classmethod
    def parse(cls, text: str, syntax: str = "mf2") -> Message:
        """The message ``text`` writes, in ``syntax``: ``mf1`` or ``mf2``.

        :raises Unreadable: with every error, where the message has one.
        :raises ValueError: for another syntax.
        """
        message = cls.__new__(cls)
        try:
            message._native = native.Message.parse(text, syntax)
        except Failure as failure:
            raise lunarlight_native.error(failure, {}, default=_unreadable) from None
        return message

    def arguments(self) -> dict[str, Argument]:
        """Its arguments, by name."""
        written = json.loads(self._native.arguments())
        return {name: Argument(one["kinds"], one["start"], one["end"]) for name, one in written.items()}

    def check(self, locale: str) -> list[Finding]:
        """What someone should look at in it, written for ``locale``.

        :raises ValueError: where ``locale`` is no language tag.
        """
        try:
            return _findings(self._native.check(locale))
        except Failure as failure:
            raise _raised(failure) from None

    def compare(self, source: Message) -> list[Finding]:
        """What someone should look at in it, as a translation of ``source``."""
        return _findings(self._native.compare(source._native))


@final
class Pseudo:
    """How a message is written as a pseudo-localised one of the same
    syntax: its letters accented where ``accents`` is true, each text
    lengthened by ``share`` in 100, and ``open`` and ``close`` written
    around all it says.

    :raises TypeError: where ``share`` is no whole number.
    :raises PseudoRefused: where the share or a bracket is past its bounds.
    """

    MOST_SHARE: Final = 200
    """The most a text is lengthened by, in 100."""

    MOST_BRACKET_BYTES: Final = 16
    """The longest bracket, in bytes of UTF-8."""

    __slots__ = ("_options",)

    def __init__(self, accents: bool, share: int, open: str, close: str) -> None:
        if isinstance(share, bool) or not isinstance(share, int):
            raise TypeError("a share is a whole number")
        self._options = self._read({"accents": accents, "share": share, "open": open, "close": close})

    @classmethod
    def preset(cls, name: str) -> Pseudo:
        """The options the preset ``name`` names: ``accented``, ``bracketed``
        or ``expanded``.

        :raises ValueError: where there is no such preset.
        """
        pseudo = cls.__new__(cls)
        pseudo._options = cls._read({"preset": name})
        return pseudo

    @staticmethod
    def _read(options: Mapping[str, Any]) -> str:
        """The options as the engine reads them, held once it has written
        the empty message with them."""
        written = json.dumps(options)
        _pseudo("", "mf2", written)
        return written

    def write(self, text: str, syntax: str = "mf2") -> str:
        """``text``, a message in ``syntax``, written as a pseudo-localised
        message in the same syntax.

        :raises Unreadable: with every error, where the message has one.
        :raises ValueError: for another syntax.
        :raises PseudoRefused: where what would be written is longer than a
            message that is read.
        """
        return _pseudo(text, syntax, self._options)

    def laravel(self, text: str) -> str:
        """``text``, a plain message of Laravel, written as a
        pseudo-localised one: each segment by itself, and the condition it
        begins with, the ``|`` between two and every ``:name`` as they are.

        :raises PseudoRefused: where the message is, or would be written,
            longer than a message that is read.
        """
        try:
            return native.messageformat_pseudo_laravel(text, self._options)
        except Failure as failure:
            raise lunarlight_native.error(failure, _PSEUDO_KINDS) from None

    def keeping(self, text: str, keep: Iterable[tuple[int, int]]) -> str:
        """``text``, in a syntax of the caller's own, written as a
        pseudo-localised one around the ranges to ``keep``, in their order:
        each the first of its bytes in UTF-8 and the one after its last.

        :raises TypeError: where a place is no whole number.
        :raises PseudoRefused: where a range is out of order, past the end
            or within a character, or the text is, or would be written,
            longer than a message that is read.
        """
        try:
            return native.messageformat_pseudo_keeping(text, _ranges(keep), self._options)
        except Failure as failure:
            raise lunarlight_native.error(failure, _PSEUDO_KINDS) from None

    def write_keeping(self, text: str, keep: Iterable[tuple[int, int]], syntax: str = "mf2") -> str:
        """``text``, a message in ``syntax``, written as :meth:`write` writes
        it, but for what of its texts is in the ranges to ``keep``, as
        :meth:`keeping` takes them: that is written as it is, with the
        escapes of the syntax, and is not lengthened for. A character is in
        a range by the byte the source writes it at.

        :raises TypeError: where a place is no whole number.
        :raises Unreadable: with every error, where the message has one.
        :raises ValueError: for another syntax.
        :raises PseudoRefused: once the message is read, where a range is
            out of place, or what would be written is too long.
        """
        ranges = _ranges(keep)
        try:
            return native.messageformat_pseudo_write_keeping(text, syntax, ranges, self._options)
        except Failure as failure:
            raise lunarlight_native.error(failure, _PSEUDO_KINDS, default=_unreadable) from None

    def laravel_keeping(self, text: str, keep: Iterable[tuple[int, int]]) -> str:
        """``text``, a plain message of Laravel, written as :meth:`laravel`
        writes it, but for what is in the ranges to ``keep``, as
        :meth:`keeping` takes them: that is written as it is, and is not
        lengthened for.

        :raises TypeError: where a place is no whole number.
        :raises PseudoRefused: where the message is too long, and then where
            a range is out of place, or it would be written too long.
        """
        try:
            return native.messageformat_pseudo_laravel_keeping(text, _ranges(keep), self._options)
        except Failure as failure:
            raise lunarlight_native.error(failure, _PSEUDO_KINDS) from None


def _ranges(keep: Iterable[tuple[int, int]]) -> str:
    """The ranges to keep as the engine reads them.

    :raises TypeError: where a place is no whole number.
    """
    ranges = [[start, end] for start, end in keep]
    if any(isinstance(place, bool) or not isinstance(place, int) for one in ranges for place in one):
        raise TypeError("a place is a whole number")
    return json.dumps(ranges)


def _pseudo(text: str, syntax: str, options: str) -> str:
    try:
        return native.messageformat_pseudo(text, syntax, options)
    except Failure as failure:
        raise lunarlight_native.error(failure, _PSEUDO_KINDS, default=_unreadable) from None


def _findings(written: str) -> list[Finding]:
    return [Finding(one["kind"], one["name"], one["start"], one["end"], one["meant"]) for one in json.loads(written)]


class Input(NamedTuple):
    """A value as a function is given it: the ``value``, a text, a list of
    texts or a :class:`Number`, and the ``options`` the function that
    resolved it gives the next with it, each an input itself. A function
    answers its options as inputs too, whose value is any value a message
    takes."""

    value: Value
    options: Mapping[str, Input] = MappingProxyType({})


class Call(NamedTuple):
    """A call of an application's function, as the engine asks it: the
    ``locale``, the ``operand`` or ``None``, the ``options`` by name, each
    resolved as an operand is, and the names of those whose value is a
    variable's."""

    locale: str
    operand: Input | None
    options: dict[str, Input]
    variable: list[str]


class Resolved(TypedDict):
    """What an application's function resolves a value to: the ``value``
    another function is given, how it is written as ``text``, or ``{"error":
    kind}`` where it cannot be, the ``options`` another function is given
    with it, its ``direction``, ``ltr`` or ``rtl``, whether it ``selects``, and
    the kinds of the ``errors`` wrong with it though there is an answer. A
    ``direction`` that is ``None`` is none; any other field that is ``None``,
    or of another name, is refused."""

    value: Value
    text: str | dict[str, str]
    options: NotRequired[Mapping[str, Input]]
    direction: NotRequired[str | None]
    selects: NotRequired[bool]
    errors: NotRequired[list[str]]


class Selection(NamedTuple):
    """What a selector answers: the keys it ``matches``, best first, and those
    it finds ``bad``, each a ``bad_variant_key`` error at every variant that
    has it."""

    matches: Sequence[str]
    bad: Sequence[str] = ()


FormatFunction = Callable[[Call], "str | Resolved"]
"""An application's function that only formats: what it resolves a call to,
text alone where that selects nothing, or a :class:`FunctionError` raised."""


@runtime_checkable
class MessageFunction(Protocol):
    """An application's function: ``format`` resolves a call, as a
    :data:`FormatFunction` does, and ``select`` is asked of a value it
    resolved and said it ``selects`` by, with the keys of the variants and
    the locale the message is written for, by whose rules a key such as a
    plural category is matched. Each raises a :class:`FunctionError` where it
    cannot answer."""

    def format(self, call: Call) -> str | Resolved: ...

    def select(self, value: Input, keys: list[str], locale: str) -> Selection: ...


class Formatted(NamedTuple):
    """A message as it was written: its ``text``, its ``parts``, a text
    itself and every other an object of one of ``value``, ``isolate``,
    ``fallback``, ``open``, ``close`` and ``standalone``, and the ``errors``
    found while writing it."""

    text: str
    parts: list[Any]
    errors: list[Error]


Value = str | int | float | Decimal | Number | Sequence[str]
"""A value a message is given: a text, a list of texts, or a number. A
float is read as JSON reads one, so ``1.0`` may be written as ``1``: a
number whose spelling matters is a :class:`Number` or a ``Decimal``."""


def _value(value: Value) -> Any:
    if isinstance(value, str):
        return value
    if isinstance(value, Number | Decimal):
        return {"number": str(value)}
    if isinstance(value, int | float) and not isinstance(value, bool):
        # As JSON writes a number: one whose spelling matters, such as
        # `1.0`, is a Number.
        return value
    if isinstance(value, Sequence) and all(isinstance(item, str) for item in value):
        return list(value)
    raise TypeError(f"a message takes a text, a list of texts or a number, not {type(value).__name__}")


@final
class Formatter:
    """What writes messages for a ``locale``.

    Where ``isolate`` is ``None``, the characters that keep the direction of
    a value from moving the text around it are written in MF2 and not in
    MF1. ``functions`` are the application's own, by their names: each a
    :class:`MessageFunction`, or a :data:`FormatFunction` that only formats.
    A function is asked again with the same call each time the message is
    written, so it answers the same.

    :raises TypeError: where a function is neither.
    """

    __slots__ = ("_functions", "_isolate", "_locale")

    def __init__(
        self,
        locale: str,
        isolate: bool | None = None,
        functions: Mapping[str, MessageFunction | FormatFunction] | None = None,
    ) -> None:
        self._locale = locale
        self._isolate = isolate
        self._functions = dict(functions or {})
        for function in self._functions.values():
            if not isinstance(function, MessageFunction) and not callable(function):
                raise TypeError("a function is a MessageFunction or a callable")

    def format(self, message: Message, arguments: Mapping[str, Value] | None = None) -> Formatted:
        """``message`` written with ``arguments``, by name.

        :raises ValueError: where the locale is no language tag.
        """
        request: dict[str, Any] = {
            "locale": self._locale,
            "arguments": {name: _value(value) for name, value in (arguments or {}).items()},
            "functions": list(self._functions),
        }
        if self._isolate is not None:
            request["isolate"] = self._isolate
        try:
            done = lunarlight_native.asked(message._native.format(json.dumps(request)), self._answer)
        except Failure as failure:
            raise _raised(failure) from None
        written = json.loads(str(done))
        return Formatted(written["text"], written["parts"], _errors(written["errors"]))

    def _answer(self, question: dict[str, Any]) -> dict[str, Any]:
        """The answer to the engine's question about a call of a function."""
        function = self._functions[question["name"]]
        calls = {"select": _selected, "format": _written}
        try:
            return {"ok": calls[question["call"]](function, question)}
        except FunctionError as refused:
            return {"error": refused.kind}


def _selected(function: MessageFunction | FormatFunction, question: dict[str, Any]) -> Any:
    """What ``function`` selects by, as ``question`` asks it."""
    if not isinstance(function, MessageFunction):
        raise TypeError("a function that selects is a MessageFunction")
    return _selection(function.select(_input(question["value"]), list(question["keys"]), question["locale"]))


def _written(function: MessageFunction | FormatFunction, question: dict[str, Any]) -> Any:
    """What ``function`` resolves the call ``question`` tells it of to."""
    operand = question["operand"]
    call = Call(
        question["locale"],
        None if operand is None else _input(operand),
        {name: _input(option) for name, option in question["options"].items()},
        question["variable"],
    )
    return _resolved(function.format(call) if isinstance(function, MessageFunction) else function(call))


def _input(given: Mapping[str, Any]) -> Input:
    """An input the engine handed out: a number as a :class:`Number`."""
    value = given["value"]
    if isinstance(value, dict):
        value = Number(value["number"])
    return Input(value, {name: _input(option) for name, option in given["options"].items()})


_RESOLVED: Final = frozenset({"value", "text", "options", "direction", "selects", "errors"})
"""The fields of what a function resolved to: one of another name is
refused, as the bridge refuses it, so that a field written wrong is not
taken for one left out."""


def _given(given: object) -> dict[str, Any]:
    """An input a function answered, as the engine reads one, its value read
    last."""
    if not isinstance(given, Input):
        raise TypeError("an option is an Input")
    options = _options(given.options)
    return {"value": _value(given.value), "options": options}


def _options(options: object) -> dict[str, Any]:
    """The options a function answered, by name, each an input."""
    if not isinstance(options, Mapping):
        raise TypeError("the options are a mapping of Inputs")
    return {name: _given(one) for name, one in options.items()}


def _texts(listed: object) -> list[str]:
    """A list of strings a function answered: of keys, or of kinds."""
    if isinstance(listed, str) or not isinstance(listed, Sequence) or not all(isinstance(one, str) for one in listed):
        raise TypeError("a list of strings was expected")
    return list(listed)


def _kind(name: str) -> str:
    """``name``, where it is a kind of error a function gives."""
    if name not in FUNCTION_ERROR_KINDS:
        raise ValueError(f"{name} is no kind of error a function gives")
    return name


def _text(text: object) -> str | dict[str, str]:
    """How a resolved value is written: its text, or ``{"error": kind}``."""
    if isinstance(text, str):
        return text
    if isinstance(text, Mapping) and list(text) == ["error"] and isinstance(text["error"], str):
        return {"error": _kind(text["error"])}
    raise TypeError("a function resolves to a text or the error that stops it")


def _direction(direction: object) -> str:
    """The direction of a resolved value: ``ltr`` or ``rtl``."""
    if not isinstance(direction, str):
        raise TypeError("a direction is ltr or rtl")
    if direction not in ("ltr", "rtl"):
        raise ValueError(f"{direction} is no direction; it is ltr or rtl")
    return direction


def _resolved(answered: object) -> Any:
    """What a function resolved a value to, as the engine reads it: text
    alone, or the value with its text, and what it has besides. It is read
    as the bridge reads it, in the order of the fields, the value last, so
    that the first thing wrong with it is the one refused: a ``direction``
    that is ``None`` is none, and any other field that is ``None``, or of
    another type than its own, is refused."""
    if isinstance(answered, str):
        return answered
    if not isinstance(answered, Mapping):
        raise TypeError("a function answers text or what it resolved to")
    for name in answered:
        if name not in _RESOLVED:
            raise TypeError(f"{name} is no field of what a function resolved to")
    if answered.get("value") is None:
        raise TypeError("a function resolves to a value")
    resolved: dict[str, Any] = {}
    if "options" in answered:
        resolved["options"] = _options(answered["options"])
    resolved["text"] = _text(answered.get("text"))
    if answered.get("direction") is not None:
        resolved["direction"] = _direction(answered["direction"])
    if "selects" in answered:
        if not isinstance(answered["selects"], bool):
            raise TypeError("whether a value selects is true or false")
        resolved["selects"] = answered["selects"]
    if "errors" in answered:
        resolved["errors"] = [_kind(name) for name in _texts(answered["errors"])]
    resolved["value"] = _value(answered["value"])
    return resolved


def _selection(selected: object) -> dict[str, list[str]]:
    """What a selector answered, as the engine reads it: the keys it
    matches, best first, and those it finds bad, neither of them ``None``."""
    if not isinstance(selected, Selection):
        raise TypeError("a function selects with a Selection")
    return {"matches": _texts(selected.matches), "bad": _texts(selected.bad)}


@final
class PluralRules:
    """The plural rules of a locale, cardinal (``1 file``) or ordinal
    (``1st``)."""

    __slots__ = ("_native",)

    _native: native.PluralRules

    def __init__(self) -> None:
        raise TypeError("PluralRules are made with PluralRules.cardinal or PluralRules.ordinal")

    @classmethod
    def _made(cls, make: Callable[[str], Any], locale: str) -> PluralRules:
        rules = cls.__new__(cls)
        try:
            rules._native = make(locale)
        except Failure as failure:
            raise _raised(failure) from None
        return rules

    @classmethod
    def cardinal(cls, locale: str) -> PluralRules:
        """The rules by which ``locale`` counts."""
        return cls._made(native.PluralRules.cardinal, locale)

    @classmethod
    def ordinal(cls, locale: str) -> PluralRules:
        """The rules by which ``locale`` orders."""
        return cls._made(native.PluralRules.ordinal, locale)

    def category(self, number: int | float | str | Decimal | Number) -> str:
        """The category of ``number``, such as ``one`` or ``other``, read as
        MF2 writes a number: ``1.0`` is not ``1``.

        :raises ValueError: where it writes no number.
        """
        try:
            return self._native.category(_number(number))
        except Failure as failure:
            raise _raised(failure) from None

    def categories(self) -> dict[str, str]:
        """Its categories, each with the rule that chooses it."""
        categories: dict[str, str] = json.loads(self._native.categories())
        return categories

    def samples(self) -> dict[str, Any]:
        """CLDR's samples of the numbers each category is for, by category:
        ``integers`` and ``decimals``, each as CLDR writes them, and
        ``more_integers`` and ``more_decimals``, whether CLDR's list goes on
        past them."""
        samples: dict[str, Any] = json.loads(self._native.samples())
        return samples


def _count(count: int | str) -> str:
    if isinstance(count, bool):
        raise TypeError("a bool is no count")
    return str(count)


@final
class PluralForms:
    """What a ``Plural-Forms`` field says: how many forms a language has,
    and which of them a count takes. A count and a value are 64-bit
    unsigned numbers."""

    __slots__ = ("_native",)

    _native: native.PluralForms

    def __init__(self) -> None:
        raise TypeError("PluralForms are read with PluralForms.parse")

    @classmethod
    def _read(cls, read: Callable[[str], Any], text: str) -> Any:
        try:
            return read(text)
        except Failure as failure:
            raise lunarlight_native.error(failure, {}, default=_unreadable) from None

    @classmethod
    def _of(cls, held: Any) -> PluralForms:
        forms = cls.__new__(cls)
        forms._native = held
        return forms

    @classmethod
    def parse(cls, value: str) -> PluralForms:
        """The value of a field, ``nplurals=N; plural=EXPR;``.

        :raises Unreadable: with the error and its place.
        """
        return cls._of(cls._read(native.PluralForms.parse, value))

    @classmethod
    def from_header(cls, header: str) -> PluralForms | None:
        """The field of a PO header, the ``msgstr`` of the entry with an empty
        ``msgid``, or ``None`` where it has none.

        :raises Unreadable: with its place in the header, and where the field
            is there twice.
        """
        held = cls._read(native.PluralForms.from_header, header)
        return None if held is None else cls._of(held)

    @property
    def nplurals(self) -> int:
        """How many forms the language has."""
        return self._native.nplurals()

    def evaluate(self, count: int | str) -> int:
        """The value of the expression for ``count``.

        :raises ValueError: where ``count`` is no count.
        :raises Unevaluable: where the expression has no value for it.
        """
        try:
            return int(self._native.evaluate(_count(count)))
        except Failure as failure:
            raise _raised(failure) from None

    def form(self, count: int | str) -> int:
        """The form gettext takes for ``count``: the value of the expression,
        or the first form where it has none or it is not below
        :attr:`nplurals`.

        :raises ValueError: where ``count`` is no count.
        """
        try:
            return self._native.form(_count(count))
        except Failure as failure:
            raise _raised(failure) from None

    def categories(self, locale: str) -> dict[str, Any]:
        """How the forms go with the cardinal categories CLDR gives
        ``locale``: ``forms``, the categories of each form; ``names``, the
        category that names each form, or ``None``; ``findings``, where the
        field and CLDR disagree; and ``agrees``, whether there is none.

        :raises ValueError: where ``locale`` is no language tag.
        """
        try:
            mapping: dict[str, Any] = json.loads(self._native.categories(locale))
        except Failure as failure:
            raise _raised(failure) from None
        return mapping

    def __str__(self) -> str:
        """The field as it is written back, with the parentheses C needs and
        no others."""
        return self._native.written()

    @shown
    def __repr__(self) -> str:
        return f"PluralForms({self._native.written()!r})"
