"""Removing credentials from text, JSON and streams, with the engine of the
Rust crate ``lunarlight-redact``, reached through ``lunarlight-native``.

Three kinds of rule work together in a :class:`Redactor`: by key, by shape
and by known value. Four promises hold for every one of them: the rules
read the text as it arrived; redacting twice is redacting once, as a marker
already in the text is a wall no rule reads into or across; a
:class:`Stream` answers as :meth:`Redactor.text` does, wherever its input
was cut; and twice the text is twice the work, whatever is in it.

Beside the redactor are :class:`Gate`, which checks a text once more for
the secrets the caller holds before it is written and hands back a
:class:`Checked` text; :func:`spellings`, a known value as Base64 writes
it, where the redactor reads a URL's, a form's and JSON's escapes itself;
:class:`Learned`, the values learned while
the process runs, each held until it can no longer be valid; and
:class:`Alike`, whether a recorded value holds what is taken again, where a
service makes some values afresh on every run.

Every answer is the engine's, so it is the answer of the Rust crate, the
PHP extension and the TypeScript package to the cases of
``vectors/redact/``.
"""

from __future__ import annotations

import json
import time
from collections import Counter
from collections.abc import Callable, Iterable, Mapping, Sequence
from datetime import datetime
from enum import StrEnum
from typing import Any, Final, NamedTuple, final

import lunarlight_native
from lunarlight.secret import REDACTED, Lent, Secret, SecretText, instant
from lunarlight_native import Failed, Failure, Fault, Refusal, shown, whole
from lunarlight_native import _native as native

__all__ = [
    "LONGEST_LINE",
    "MARKER",
    "MOST_VALUES",
    "REFERENCE_MOST_BYTES",
    "REFERENCE_MOST_WORD_BYTES",
    "VERSION",
    "Alike",
    "Checked",
    "Checksum",
    "Gate",
    "Keys",
    "Leak",
    "Learned",
    "Redactor",
    "Report",
    "RuleError",
    "Shape",
    "Sighting",
    "Stream",
    "TooMany",
    "is_reference",
    "spelled",
    "spellings",
    "spellings_in_either_case",
]

VERSION: Final = "0.0.0"
"""The version of this package, which every package of one release shares."""

lunarlight_native.require("redact", VERSION)

MARKER: Final = REDACTED
"""What stands in place of what is removed, unless the rules name another."""

MOST_VALUES: Final[int] = native.REDACT_MOST_VALUES
"""How many values a redactor reads of one value, the value itself included,
before it refuses it as :class:`TooMany`."""

REFERENCE_MOST_BYTES: Final[int] = native.REDACT_REFERENCE_MOST_BYTES
"""The longest name of a secret, in bytes, that :func:`is_reference` holds
to be one."""

REFERENCE_MOST_WORD_BYTES: Final[int] = native.REDACT_REFERENCE_MOST_WORD_BYTES
"""The longest word, in bytes, of a name that :func:`is_reference` holds to
be one. A Base32 secret of 80 bits is 16 capitals, so none is one word."""

LONGEST_LINE: Final = 65536
"""The longest line, in bytes, a :class:`Stream` reads whole by default: a
credential in a longer one is redacted where it falls within one window."""


class RuleError(Refusal, ValueError):
    """Rules that cannot be made: a ``marker`` the redactor cannot have, a
    shape's ``pattern`` that cannot be read, with its ``name`` and the
    ``reason``, ``known`` values too many or too long to look for at once,
    a ``marker_key`` too short to draw markers with, or a ``replacement`` that
    cannot be written in place of a known value: ``kind`` is ``marker``,
    ``pattern``, ``known``, ``marker_key`` or ``replacement``."""

    def __init__(self, kind: str, message: str, *, marker: str = "", name: str = "", reason: str = "") -> None:
        super().__init__(kind, message)
        self.marker = marker
        self.name = name
        self.reason = reason


class TooMany(Refusal, ValueError):
    """A value that holds more values than a redactor reads, :data:`MOST_VALUES`.
    Its kind is ``too_many``."""

    def __init__(self, message: str) -> None:
        super().__init__("too_many", message)


class Leak(Refusal, ValueError):
    """A text that holds a secret the gate was given. The message names none.
    Its kind is ``leak``."""

    def __init__(self, message: str) -> None:
        super().__init__("leak", message)


def _rule(said: Failed) -> RuleError:
    return RuleError(
        said.kind,
        said.message,
        marker=str(said.detail.get("marker", "")),
        name=str(said.detail.get("name", "")),
        reason=str(said.detail.get("reason", "")),
    )


_KINDS: Final[Mapping[str, Callable[[Failed], RuleError | TooMany | Leak]]] = {
    "marker": _rule,
    "pattern": _rule,
    "known": _rule,
    "marker_key": _rule,
    "replacement": _rule,
    "too_many": lambda said: TooMany(said.message),
    "leak": lambda said: Leak(said.message),
}


def _raised(failure: Failure) -> ValueError | Fault:
    return lunarlight_native.error(failure, _KINDS)


class Checksum(StrEnum):
    """A sum the characters of a value hold to, asked of what a shape's
    pattern finds."""

    IBAN = "iban"
    BSN = "bsn"


@final
class Keys:
    """Which keys of a JSON value, a form or a settings line hold a
    credential, put together in an order of their own: where several hold
    one key, the first names it in the report."""

    __slots__ = ("_pieces",)

    def __init__(self, pieces: Sequence[Mapping[str, Any]] = ()) -> None:
        self._pieces: tuple[Mapping[str, Any], ...] = tuple(pieces)

    @classmethod
    def none(cls) -> Keys:
        """No key: a redactor of these redacts by shape and value alone."""
        return cls()

    @classmethod
    def credentials(cls) -> Keys:
        """The keys that name a credential, which ship."""
        return cls(({"set": "credentials"},))

    @classmethod
    def private_content(cls) -> Keys:
        """The keys that name what a person keeps private, such as a file's
        name, which ship."""
        return cls(({"set": "private_content"},))

    @classmethod
    def settings(cls) -> Keys:
        """The keys a settings file names a credential by."""
        return cls(({"set": "settings"},))

    def named(self, *names: str) -> Keys:
        """These keys and every key of ``names``, compared as a key is."""
        return Keys((*self._pieces, {"named": list(names)}))

    def holding(self, *words: str) -> Keys:
        """These keys and every key that holds one of ``words``."""
        return Keys((*self._pieces, {"holding": list(words)}))

    def ending(self, *endings: str) -> Keys:
        """These keys and every key that ends with one of ``endings``."""
        return Keys((*self._pieces, {"ending": list(endings)}))

    def and_(self, others: Keys) -> Keys:
        """These keys, and then ``others``."""
        return Keys((*self._pieces, *others._pieces))

    def holds(self, name: str) -> bool:
        """Whether one of these keys is ``name``: whether that name alone
        says that what is under it is to be removed, compared as a redactor
        of them compares a key. The value is not asked."""
        return native.redact_holds(json.dumps(self._written()), name)

    def _written(self) -> list[Mapping[str, Any]]:
        return list(self._pieces)


@final
class Shape:
    """A rule by shape: a pattern whose first group is the credential, or the
    whole match where it has none, checked when it is made.

    A ``proof`` is a text the pattern must find, so a pattern that finds
    nothing is refused rather than left to let everything through, or several,
    each of which it must find, and a ``checksum`` is asked of what it finds.
    """

    __slots__ = ("_name", "_written")

    def __init__(
        self,
        name: str,
        pattern: str,
        proof: str | Sequence[str] | None = None,
        checksum: Checksum | str | None = None,
    ) -> None:
        written: dict[str, Any] = {"name": name, "pattern": pattern}
        if proof is not None:
            written["proof"] = proof if isinstance(proof, str) else list(proof)
        if checksum is not None:
            written["checksum"] = str(checksum)
        self._name = name
        self._written: Mapping[str, Any] = _checked(written)

    @classmethod
    def segment_after(cls, name: str, prefix: str) -> Shape:
        """The segment of a URL's path after ``prefix``, as a service puts a
        key there."""
        shape = cls.__new__(cls)
        shape._name = name
        shape._written = _checked({"name": name, "after": prefix})
        return shape

    @classmethod
    def standard(cls) -> list[Shape]:
        """The shapes that ship, in their order: a list that adds to them or
        leaves some out starts from these."""
        try:
            names: list[str] = json.loads(native.redact_standard())
        except Failure as failure:
            raise _raised(failure) from None
        shapes = []
        for at, name in enumerate(names):
            shape = cls.__new__(cls)
            shape._name = name
            shape._written = {"standard": at}
            shapes.append(shape)
        return shapes

    @property
    def name(self) -> str:
        """What the report counts what it takes out by."""
        return self._name

    @shown
    def __repr__(self) -> str:
        return f"Shape({self._name!r})"


def _checked(written: Mapping[str, Any]) -> Mapping[str, Any]:
    try:
        native.redact_check_shape(json.dumps(written))
    except Failure as failure:
        raise _raised(failure) from None
    return written


class Report(Counter[str]):
    """How many things each rule took out, by the rule's name."""

    @classmethod
    def _read(cls, written: Mapping[str, int]) -> Report:
        report = cls()
        report.update(written)
        return report


class Sighting(NamedTuple):
    """A secret found in a text: the rule that found it and where it starts,
    and nothing of the secret, neither a part of it nor how long it is. It may
    be printed and logged."""

    rule: str
    """The rule, as a :class:`Report` names it: ``known:SMTP_PASSWORD`` by the
    name the secret was given, or ``shape:jwt``."""
    offset: int
    """The byte of the text's UTF-8 it starts at."""
    line: int
    """The line that is on, from 1, as an editor counts lines."""


def _rules(
    marker: str,
    keys: Keys | None,
    shapes: Iterable[Shape] | None,
    known: Iterable[Secret],
    named_known: bool,
    references: Keys | None = None,
    handed: Iterable[Secret] = (),
    marker_key: Secret | None = None,
    replaced: Mapping[str, Iterable[Secret]] | None = None,
    shortest_known: int | None = None,
) -> tuple[str, Lent]:
    """The rules, written as the engine reads them, what is left out being
    what ships, and the secrets they know, hand and draw markers with, lent
    beside them."""
    lent = Lent()
    rules: dict[str, Any] = {"marker": marker, "named_known": named_known}
    if keys is not None:
        rules["keys"] = keys._written()
    if shapes is not None:
        rules["shapes"] = [shape._written for shape in shapes]
    rules["known"] = [lent.place(secret) for secret in known]
    if replaced is not None:
        rules["replaced"] = [
            {"text": text, "known": [lent.place(secret) for secret in secrets]} for text, secrets in replaced.items()
        ]
    if shortest_known is not None:
        if isinstance(shortest_known, bool) or not isinstance(shortest_known, int) or shortest_known < 1:
            raise ValueError("the shortest known value is of 1 character or more")
        rules["shortest_known"] = shortest_known
    if references is not None:
        rules["references"] = references._written()
    rules["handed"] = [lent.place(secret) for secret in handed]
    if marker_key is not None:
        rules["marker_key"] = lent.place(marker_key)
    return json.dumps(rules), lent


def _counted(report: Report | None, written: Mapping[str, int]) -> None:
    if report is not None:
        report.update(written)


@final
class Redactor:
    """A redactor, made once from its rules and asked of every text, value
    and stream.

    Anything left out is what ships: the marker ``[REDACTED]``, the keys of
    :meth:`Keys.credentials` and :meth:`Keys.private_content`, and
    :meth:`Shape.standard`. Forgetting a rule must not be how a token is
    logged. ``known`` are the values to take out wherever they stand, each
    reported by its name where it has one.

    With ``named_known``, a known value with a name is written as
    ``[REDACTED:NAME]``, so a log says which secret was withheld without
    showing it. A name is shown where it is 1 to 64 ASCII letters, digits,
    ``-``, ``.`` and ``_``; any other, or none, is written as the marker, and
    so is one marker for values of different names.

    With ``replaced``, each secret listed under a text is replaced by that text
    in place of the marker, as written: ``{"<user>": [name]}``. One that
    ``known`` has too goes as this says.

    With ``shortest_known``, no known value of fewer characters is looked for:
    one letter stands for every such letter of a text. Such a value is
    **shown** wherever it is written, and :attr:`left_out` names each.

    With ``references``, a secret's name under one of those keys is left,
    and so is a marker ``[REDACTED:NAME]`` that names a secret: a text that
    tells a person how to set a secret up names it, as ``secret = "NAME"``,
    and one that shows a request whose secrets are withheld writes
    ``Authorization: Bearer [REDACTED:NAME]``. A name is told from a value
    by its form alone, which no random value takes: words of capitals, each
    with digits after it or none, or of digits, joined by ``_`` and
    beginning with a capital, a word at most 15 long and the name at most
    64. What else is under one of the keys goes as it would, and so does a
    marker with anything but such a name in it, or glued to what is around
    it. Name only the keys whose value is a name in what is redacted: under
    one, a password written in capitals would be left as a name is. A known
    value is removed wherever it is, also as a name.

    ``handed`` are values the caller shows a person on purpose, a token made
    for them or a link signed for them, each left where it stands alone,
    which a key, a shape or a known value would take. Each is matched as it
    is written, never by a pattern, and left only with no letter, digit or
    sign that goes on a value (``%+-./:@_~``, and ``=`` after it) on either
    side: glued to more, it is part of another value and goes as that goes.
    What a rule takes that reaches past it goes whole. A blank value is left
    out, and so is one of several lines.

    With ``marker_key``, each marker is drawn from the value it stands for,
    as ``[REDACTED:~1f0c9ae2]``, so a reader of a log sees that two places
    held one secret. It is an HMAC under that key, cut to 32 bits. Without
    the key it says nothing more, and no guess at a PIN or a password can be
    tried against it, as one can against a plain hash. Whoever holds the key
    can try them, and so can whoever has texts of their own redacted with it
    and reads what comes out. The key is 32 bytes of UTF-8 or more, and
    random: ``Secret(secrets.token_urlsafe(32))`` is one drawn for the
    process. What says nothing of sameness is written as the marker: a
    private key that goes on past its line, a line too long to be read, and
    in a value whatever under a key is no text.
    """

    __slots__ = ("_native",)

    _native: native.Redactor

    def __init__(
        self,
        *,
        marker: str = MARKER,
        keys: Keys | None = None,
        shapes: Iterable[Shape] | None = None,
        known: Iterable[Secret] = (),
        named_known: bool = False,
        references: Keys | None = None,
        handed: Iterable[Secret] = (),
        marker_key: Secret | None = None,
        replaced: Mapping[str, Iterable[Secret]] | None = None,
        shortest_known: int | None = None,
    ) -> None:
        try:
            rules, lent = _rules(
                marker, keys, shapes, known, named_known, references, handed, marker_key, replaced, shortest_known
            )
            self._native = native.Redactor(rules, lent.expose(), lent.names())
        except Failure as failure:
            raise _raised(failure) from None

    @classmethod
    def _of(cls, held: native.Redactor) -> Redactor:
        redactor = cls.__new__(cls)
        redactor._native = held
        return redactor

    @property
    def left_out(self) -> list[str | None]:
        """The name of each known value this looks for nowhere, as it is
        shorter than ``shortest_known`` says: ``None`` for one without a name,
        and never a value. Each is shown wherever it is written, so a caller
        that finds any here warns of it, or refuses to go on."""
        names: list[str | None] = json.loads(self._native.left_out())
        return names

    def text(self, text: str, report: Report | None = None) -> str:
        """``text`` without what the rules match, with what each rule took
        counted into ``report``."""
        answer = json.loads(self._native.text(whole(text)))
        _counted(report, answer["report"])
        return str(answer["text"])

    def texts(self, texts: Iterable[str], report: Report | None = None) -> list[str]:
        """Each of ``texts`` as :meth:`text` answers it, with one crossing
        into the engine for all of them."""
        given = [whole(text) for text in texts]
        answers = json.loads(self._native.texts(json.dumps(given)))
        if not isinstance(answers, list) or len(answers) != len(given):
            raise Fault("the engine answered another number of texts than it was handed")
        for answer in answers:
            _counted(report, answer["report"])
        return [str(answer["text"]) for answer in answers]

    def taken(self, text: str) -> list[Secret]:
        """What :meth:`text` takes out of ``text``: what each marker it writes
        stands for, in their order, each held as a secret."""
        return list(map(Secret, self._native.taken(whole(text))))

    def scan(self, text: str) -> list[Sighting]:
        """Every secret the rules find in ``text``, in the order they stand:
        what :meth:`taken` takes, told without a part of it, so a check that
        refuses a recording or a log says what leaked and may be read by
        anyone. A marker already in ``text`` is no secret."""
        found = json.loads(self._native.scan(whole(text)))
        if not isinstance(found, list):
            # No other answer tells a text as clean.
            raise Fault("the engine answered what is no list of secrets found")
        return [Sighting(**one) for one in found]

    def value(self, value: Any, report: Report | None = None) -> Any:
        """The JSON value ``value``, as :func:`json.dumps` writes it, without
        what the rules match, read back as :func:`json.loads` reads it.

        :raises TooMany: where it holds more than :data:`MOST_VALUES` values.
        """
        try:
            answer = json.loads(self._native.value(json.dumps(value)))
        except Failure as failure:
            raise _raised(failure) from None
        _counted(report, answer["report"])
        return answer["value"]

    def stream(self, longest_line: int | None = LONGEST_LINE) -> Stream:
        """A stream, which answers as :meth:`text` does wherever its input is
        cut, reading lines of up to ``longest_line`` bytes whole."""
        return Stream._of(self._native.stream(longest_line))


@final
class Stream:
    """A chunked scrubber of bytes, which answers as :meth:`Redactor.text`.

    One answer differs. What still has something in it after eight readings
    goes with its whole line, and beside a known value that spans lines a
    stream takes out the side it is on alone."""

    __slots__ = ("_native",)

    _native: native.Stream

    def __init__(self) -> None:
        raise TypeError("a Stream is made by Redactor.stream")

    @classmethod
    def _of(cls, held: native.Stream) -> Stream:
        stream = cls.__new__(cls)
        stream._native = held
        return stream

    def push(self, piece: bytes) -> bytes:
        """The redacted bytes that no later piece can change."""
        return self._native.push(piece)

    def finish(self) -> bytes:
        """The rest."""
        return self._native.finish()

    @property
    def report(self) -> Report:
        """What was removed so far, by rule."""
        return Report._read(json.loads(self._native.report()))


_PASSED: Final = object()


@final
class Checked:
    """A text a :class:`Gate` checked and found no secret in. Only a gate
    makes one, so a function that takes a ``Checked`` takes only a text that
    was checked."""

    __slots__ = ("_text",)

    def __init__(self, passed: object, text: str) -> None:
        if passed is not _PASSED:
            raise TypeError("a Checked text is made by a Gate")
        self._text = text

    @property
    def text(self) -> str:
        """The text."""
        return self._text

    def __str__(self) -> str:
        return self._text

    @shown
    def __repr__(self) -> str:
        return f"Checked({self._text!r})"


@final
class Gate:
    """What looks for known secrets in a text before it is written, however
    the text writes them: as it is, and as JSON, URLs, forms, XML, Base64,
    hexadecimal, quoted-printable and UTF-16 write one, broken over lines or
    not. It reads no other encoding, such as Base32. It shares no code with
    the redactor, so a fault in one is not hidden by the other. A blank
    secret is left out: it is in every text.

    :raises RuleError: of kind ``known`` where the secrets are too many, or
        too long, to be looked for at once.
    """

    __slots__ = ("_native",)

    _native: native.Gate

    def __init__(self, secrets: Iterable[Secret]) -> None:
        lent = Lent()
        for secret in secrets:
            lent.place(secret)
        try:
            self._native = native.Gate(lent.expose())
        except Failure as failure:
            raise _raised(failure) from None

    @classmethod
    def _of(cls, held: native.Gate) -> Gate:
        gate = cls.__new__(cls)
        gate._native = held
        return gate

    def finds(self, text: str | bytes) -> bool:
        """Whether ``text`` holds a secret, however it is written in it."""
        return self._native.finds(whole(text).encode() if isinstance(text, str) else text)

    def check(self, text: str) -> Checked:
        """``text``, where it holds no secret.

        :raises Leak: where it holds one.
        """
        try:
            return Checked(_PASSED, self._native.check(whole(text)))
        except Failure as failure:
            raise _raised(failure) from None

    def redacted(self, redactor: Redactor, text: str) -> Checked:
        """``text`` redacted by ``redactor``, where what is left holds no
        secret.

        :raises Leak: where it holds one all the same.
        """
        try:
            return Checked(_PASSED, self._native.redacted(redactor._native, whole(text)))
        except Failure as failure:
            raise _raised(failure) from None


@final
class Alike:
    """Which values are held to their shape alone, where a service makes them
    afresh on every run: a UUID where ``uuids``, a text of each number of
    hexadecimal digits in ``hex``, and an RFC 3339 moment where
    ``moments``. Every other value is held to itself."""

    __slots__ = ("_native",)

    _native: native.Alike

    def __init__(self, *, uuids: bool = True, hex: Iterable[int] = (32,), moments: bool = True) -> None:
        self._native = native.Alike(uuids, list(hex), moments)

    def difference(self, held: Any, taken: Any) -> list[str] | None:
        """The JSON Pointers of the first difference of ``taken`` from
        ``held``, or ``None`` where they are alike."""
        return self.difference_json(json.dumps(held), json.dumps(taken))

    def difference_json(self, held: str, taken: str) -> list[str] | None:
        """:meth:`difference` of two values written as JSON."""
        try:
            pointers: list[str] | None = json.loads(self._native.difference(whole(held), whole(taken)))
        except Failure as failure:
            raise _raised(failure) from None
        return pointers


def _millis(moment: datetime) -> float:
    """``moment`` as milliseconds since the Unix epoch, as the engine reads
    an instant. A moment without an offset from UTC is refused, as
    :func:`~lunarlight.secret.instant` refuses one: which instant it is
    cannot be told."""
    return instant(moment).timestamp() * 1000.0


def _system_millis() -> float:
    """The system's clock, as the engine reads an instant: what a
    :class:`Learned` lets values go by unless it is told otherwise."""
    return time.time() * 1000.0


def _expires(secret: Secret) -> float | None:
    """When ``secret`` expires, as the engine reads an instant, where it
    carries that."""
    expires = secret.expires
    return None if expires is None else _millis(expires)


@final
class Learned:
    """Values learned while the process runs, such as a token minted at run
    time, each held until it can no longer be valid and none let go before
    its time, however many there are; removed by the redactor and looked for
    by the gate it hands out. Each value shorter than ``shortest`` characters
    is left alone. The rules are the redactor's, as :class:`Redactor` takes
    them.

    The values are let go by the system's clock unless :meth:`timed` gives
    another, or :meth:`for_good` turns it off, as every language does.

    Every method that sets something answers with the same values, so calls
    chain. How the values are held is set before the first is learned, and is
    refused after that with a ``ValueError``.
    """

    __slots__ = ("_native",)

    _native: native.Learned

    MARGIN_SECONDS: Final = 10 * 60
    """How many seconds a value is held past its expiry, by default."""
    RETAINED_SECONDS: Final = 24 * 60 * 60
    """How many seconds a value that was only sent is held, by default."""
    MANY_VALUES: Final = 4096
    """How many values are many, by default."""

    def __init__(
        self,
        shortest: int,
        *,
        marker: str = MARKER,
        keys: Keys | None = None,
        shapes: Iterable[Shape] | None = None,
        known: Iterable[Secret] = (),
        named_known: bool = False,
        marker_key: Secret | None = None,
        replaced: Mapping[str, Iterable[Secret]] | None = None,
        shortest_known: int | None = None,
    ) -> None:
        try:
            rules, lent = _rules(
                marker,
                keys,
                shapes,
                known,
                named_known,
                marker_key=marker_key,
                replaced=replaced,
                shortest_known=shortest_known,
            )
            self._native = native.Learned(rules, shortest, lent.expose(), lent.names()).timed(_system_millis)
        except Failure as failure:
            raise _raised(failure) from None
        except OverflowError:
            raise ValueError("the shortest value is a count") from None

    def _with(self, held: native.Learned) -> Learned:
        learned = Learned.__new__(Learned)
        learned._native = held
        return learned

    def timed(self, clock: Callable[[], datetime]) -> Learned:
        """The same, letting go of a value by ``clock``, which is read before
        each call that may need the time, while nothing of the values is
        locked: a clock may call back into this ``Learned``. A clock that
        raises, or tells no instant, is not raised: it reads as the first
        instant there is, at which no value is let go."""
        return self._with(self._call(lambda: self._native.timed(lambda: _millis(clock()))))

    def for_good(self) -> Learned:
        """The same values, let go by no clock: each is held for as long as
        the process runs, whatever it carries."""
        return self._with(self._call(self._native.for_good))

    def margin(self, seconds: float) -> Learned:
        """The same, holding a value ``seconds`` past its expiry."""
        return self._with(self._call(lambda: self._native.margin(seconds)))

    def retained(self, seconds: float) -> Learned:
        """The same, holding a value that was only sent for ``seconds``."""
        return self._with(self._call(lambda: self._native.retained(seconds)))

    def crowded_past(self, many: int) -> Learned:
        """The same, taking ``many`` values for many."""
        return self._with(self._call(lambda: self._native.crowded_past(many)))

    def spelled(self) -> Learned:
        """The same, removing each value in every spelling as well."""
        return self._with(self._call(self._native.spelled))

    def keep(self, secret: Secret) -> None:
        """``secret``, held for as long as the process runs, or as
        :meth:`keep_until` holds it where it carries when it expires."""
        self._known(secret)
        expires = _expires(secret)
        self._call(lambda: self._native.keep(secret.expose_bytes(), secret.name, expires))

    def keep_until(self, secret: Secret, expires: datetime) -> None:
        """``secret``, which expires at ``expires``, held until it can no
        longer be valid."""
        self._known(secret)
        until = _millis(expires)
        self._call(lambda: self._native.keep_until(secret.expose_bytes(), secret.name, until))

    def sent(self, text: SecretText) -> None:
        """Every secret of ``text``, held until it can no longer be valid:
        one that carries when it expires as :meth:`keep_until` holds it,
        however often it is sent, and any other for the seconds retained
        after it was last sent."""
        lent = Lent()
        written = json.dumps(lent.pieces(text))
        expires = [_expires(secret) for secret in text.secrets()]
        self._call(lambda: self._native.sent(written, lent.expose(), lent.names(), expires))

    def many(self) -> int:
        """How many values are many: ``crowded_past``'s count, or 4096,
        for a caller to warn as it nears it, before ``crowded`` says it is
        past."""
        return self._native.many()

    def crowded(self) -> int | None:
        """How many values are held, where more are held than are many, told
        once each time it becomes so."""
        return self._native.crowded()

    def redactor(self) -> Redactor:
        """A redactor of the rules and of every value held now."""
        return Redactor._of(self._call(self._native.redactor))

    def gate(self) -> Gate:
        """A gate of every value held now."""
        return Gate._of(self._call(self._native.gate))

    @staticmethod
    def _known(secret: Secret) -> None:
        if not isinstance(secret, Secret):
            raise TypeError("a known value is a Secret")

    @staticmethod
    def _call(call: Callable[[], Any]) -> Any:
        """What ``call`` answers. It is handed no argument, as a secret's value
        among them would be a local of this frame."""
        try:
            return call()
        except Failure as failure:
            raise _raised(failure) from None
        except OverflowError:
            raise ValueError("a count is a whole number, not negative, and fits 32 bits") from None


def spelled(value: str, spelling: str) -> str:
    """``value`` in the spelling named ``spelling``: ``written``,
    ``base64`` and the other Base64 alphabets the engine knows.

    :raises ValueError: for a spelling there is not, naming the one it most
        likely meant.
    """
    try:
        return native.redact_spelled(spelling, whole(value))
    except Failure as failure:
        raise _raised(failure) from None


def spellings(secret: Secret) -> list[Secret]:
    """``secret`` in every spelling, each text once, each a secret made from
    it to hand a redactor: of the same name, bound to the same hosts and
    expiring when it does. A blank value has none, and one that is no text
    is refused with a ``ValueError``, as :meth:`Secret.expose` refuses it: a
    spelling is of a text."""
    return _spelled_from(secret, either_case=False)


def spellings_in_either_case(secret: Secret) -> list[Secret]:
    """:func:`spellings`, each also in lower case and in upper case."""
    return _spelled_from(secret, either_case=True)


def _spelled_from(secret: Secret, *, either_case: bool) -> list[Secret]:
    """Each spelling of ``secret`` the engine writes, which hands each back as
    a text of its own, made from ``secret`` so it goes where ``secret`` may,
    for as long as it may."""
    # Each text is made a secret as it is read, and is a local of no frame: a
    # spelling is the secret still, which a reporter's traceback would show.
    made = map(secret.derived, native.redact_spellings(secret.expose(), either_case, secret.name))
    expires = secret.expires
    return list(made) if expires is None else [spelling.with_expires(expires) for spelling in made]


def is_reference(name: str | bytes) -> bool:
    """Whether ``name`` is plainly the name of a secret and no secret, one a
    redactor leaves as a reference: words of capitals, each with digits after
    it or none, or of digits alone, joined by ``_``, beginning with a capital,
    such as ``SERVER_TOKEN``. A program that keeps secrets by name holds its
    names to this, so that none is a value a redactor would take. A text is
    read as its UTF-8."""
    return native.redact_is_reference(whole(name).encode() if isinstance(name, str) else name)
