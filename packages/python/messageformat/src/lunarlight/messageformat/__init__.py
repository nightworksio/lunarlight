"""Reading, checking and writing translated messages, in ICU MessageFormat
(``mf1``) and MessageFormat 2 (``mf2``), CLDR's plural rules, and gettext's
``Plural-Forms``, with the engine of the Rust crate
``lunarlight-messageformat``, reached through ``lunarlight-native``.

A :class:`Message` is read once and then asked about: its arguments, what a
translator should look at in it, and how it differs from its source. A
:class:`Formatter` writes it for a locale, with arguments, and asks the
application's own functions through a callable. A place is the first byte
of the message in UTF-8 and the one after the last, as in the vectors.
"""

from __future__ import annotations

import json
from collections.abc import Callable, Mapping, Sequence
from decimal import Decimal
from typing import Any, Final, NamedTuple, TypedDict, final

import lunarlight_native
from lunarlight_native import Failed, Failure
from lunarlight_native import _native as native

__all__ = [
    "FUNCTION_ERROR_KINDS",
    "VERSION",
    "Argument",
    "Call",
    "Error",
    "Finding",
    "Formatted",
    "Formatter",
    "FunctionError",
    "Message",
    "Number",
    "PluralForms",
    "PluralRules",
    "Resolved",
    "Unevaluable",
    "Unreadable",
    "is_function_error",
]

VERSION: Final = "0.0.0"
"""The version of this package, which every package of one release shares."""

lunarlight_native.require("messageformat", VERSION)

FUNCTION_ERROR_KINDS: Final = (
    "too_long",
    "too_deep",
    "variant_key_mismatch",
    "missing_fallback_variant",
    "missing_selector_annotation",
    "duplicate_declaration",
    "duplicate_option_name",
    "duplicate_variant",
    "unresolved_variable",
    "unknown_function",
    "bad_selector",
    "bad_operand",
    "bad_option",
    "bad_variant_key",
    "unsupported_operation",
)
"""The kinds of error an application's function may answer with."""


class Error(NamedTuple):
    """Something wrong with a message, by its kind and its place."""

    kind: str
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


class Unreadable(ValueError):
    """A message or a ``Plural-Forms`` field that cannot be read, with every
    error found in it; its kind is the first's."""

    def __init__(self, kind: str, message: str, errors: Sequence[Error]) -> None:
        super().__init__(message)
        self.kind = kind
        self.errors = list(errors)


class Unevaluable(ArithmeticError):
    """A ``Plural-Forms`` expression that has no value for a count:
    ``division_by_zero`` or ``too_deep``."""

    def __init__(self, kind: str, message: str) -> None:
        super().__init__(message)
        self.kind = kind


class FunctionError(Exception):
    """What an application's function raises to refuse a call, by one of
    :data:`FUNCTION_ERROR_KINDS`, such as ``bad_operand``: the message is
    written with the error, as it is for a function of the engine's own."""

    def __init__(self, kind: str) -> None:
        if kind not in FUNCTION_ERROR_KINDS:
            raise ValueError(f"{kind} is no kind of error a function gives")
        super().__init__(kind)
        self.kind = kind


def _errors(written: Sequence[Mapping[str, Any]]) -> list[Error]:
    return [Error(one["kind"], one["start"], one["end"]) for one in written]


def _unreadable(said: Failed) -> Exception:
    return Unreadable(said.kind, said.message, _errors(said.detail.get("errors", [])))


def _unevaluable(said: Failed) -> Exception:
    return Unevaluable(said.kind, said.message)


_KINDS: Final[Mapping[str, Callable[[Failed], Exception]]] = {
    "division_by_zero": _unevaluable,
    "too_deep": _unevaluable,
}


def _raised(failure: Failure, kinds: Mapping[str, Callable[[Failed], Exception]] = _KINDS) -> Exception:
    return lunarlight_native.error(failure, kinds)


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
        return json.dumps(number, allow_nan=False)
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
            said = lunarlight_native.failed(failure)
            if said.kind in ("request", "fault"):
                raise _raised(failure) from None
            raise _unreadable(said) from None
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


def _findings(written: str) -> list[Finding]:
    return [
        Finding(one["kind"], one["name"], one["start"], one["end"], one.get("meant"))
        for one in json.loads(written)
    ]


class Call(NamedTuple):
    """A call of an application's function, as the engine asks it: the
    function's ``name``, the ``locale``, the resolved ``operand`` or
    ``None``, the ``options`` by name, and the names of those whose value is
    a variable's."""

    name: str
    locale: str
    operand: dict[str, Any] | None
    options: dict[str, Any]
    variable: list[str]


class Resolved(TypedDict, total=False):
    """What an application's function resolves to: the ``value`` another
    function is given, how it is written as ``text``, or ``text_error`` where
    it cannot be, the ``options`` another function is given with it, the
    keys it ``chooses`` best first, its ``direction``, ``ltr`` or ``rtl``,
    and the kinds of the ``errors`` wrong with it though there is an answer.
    Only ``value`` and ``text`` or ``text_error`` are needed."""

    value: Any
    text: str
    text_error: str
    options: dict[str, Any]
    chooses: list[str] | None
    direction: str | None
    errors: list[str]


Function = Callable[[Call], "Resolved | None"]
"""An application's function: what it resolves a call to, ``None`` where it
has no function of that name, or a :class:`FunctionError` raised."""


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
    MF1. ``functions`` are the application's own: a callable that answers
    every function the engine has not of its own, or a mapping of each by
    its name. A function is asked again with the same call each time the
    message is written, so it answers the same.
    """

    __slots__ = ("_functions", "_isolate", "_locale", "_named")

    def __init__(
        self,
        locale: str,
        isolate: bool | None = None,
        functions: Function | Mapping[str, Function] | None = None,
    ) -> None:
        self._locale = locale
        self._isolate = isolate
        self._named: list[str] | bool
        self._functions: Function | None
        if functions is None:
            self._named, self._functions = [], None
        elif isinstance(functions, Mapping):
            table = dict(functions)
            self._named = list(table)

            def call(asked: Call) -> Resolved | None:
                function = table.get(asked.name)
                return None if function is None else function(asked)

            self._functions = call
        else:
            self._named, self._functions = True, functions

    def format(self, message: Message, arguments: Mapping[str, Value] | None = None) -> Formatted:
        """``message`` written with ``arguments``, by name.

        :raises ValueError: where the locale is no language tag.
        """
        request: dict[str, Any] = {
            "locale": self._locale,
            "arguments": {name: _value(value) for name, value in (arguments or {}).items()},
            "functions": self._named,
        }
        if self._isolate is not None:
            request["isolate"] = self._isolate
        try:
            done = lunarlight_native.asked(message._native.format(json.dumps(request, allow_nan=False)), self._answer)
        except Failure as failure:
            raise _raised(failure) from None
        written = json.loads(str(done))
        return Formatted(written["text"], written["parts"], _errors(written["errors"]))

    def _answer(self, question: dict[str, Any]) -> dict[str, Any]:
        """The answer to the engine's question about a call of a function."""
        if self._functions is None:
            return {"ok": None}
        call = Call(
            question["name"],
            question["locale"],
            question.get("operand"),
            question.get("options") or {},
            question.get("variable") or [],
        )
        try:
            return {"ok": self._functions(call)}
        except FunctionError as refused:
            return {"error": refused.kind}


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
            said = lunarlight_native.failed(failure)
            if said.kind in ("request", "fault"):
                raise _raised(failure) from None
            raise _unreadable(said) from None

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

    def __repr__(self) -> str:
        return f"PluralForms({self._native.written()!r})"
