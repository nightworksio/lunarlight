"""A secret's value and a text that holds secrets, each shown as its
redaction wherever Python would show a value."""

from __future__ import annotations

import hmac
from collections.abc import Callable, Iterable, Sequence
from typing import Any, Final, NoReturn, final

REDACTED: Final = "[REDACTED]"
"""What is shown in place of a secret's value, in every language."""

NAMED: Final = "[REDACTED:"
"""What a named secret is shown opening with, before its name and a ``]``: a
search for ``[REDACTED`` finds both."""


def redaction(name: str | None) -> str:
    """How a secret named ``name`` is shown: ``[REDACTED:NAME]``, or
    ``[REDACTED]`` where it has no name."""
    return REDACTED if name is None else f"{NAMED}{name}]"


def _held(value: str) -> Callable[[], str]:
    """``value`` held in a function's closure rather than in an attribute,
    so nothing that walks an object's attributes, ``vars``, ``dir`` or
    ``inspect.getmembers``, shows it."""
    return lambda: value


def _refused(kind: str) -> NoReturn:
    raise TypeError(f"a {kind} is not pickled: pickle what its expose() answers, where it must be")


class _Redacted:
    """What every type that holds a secret shares: it is shown as its
    redaction, and it is neither pickled nor copied into another object."""

    __slots__ = ()

    def redacted(self) -> str:
        """How it is shown: every subclass says."""
        raise NotImplementedError

    def __repr__(self) -> str:
        return self.redacted()

    def __str__(self) -> str:
        return self.redacted()

    def __format__(self, spec: str) -> str:
        return format(self.redacted(), spec)

    def __reduce_ex__(self, protocol: object) -> NoReturn:
        _refused(type(self).__name__)

    def __reduce__(self) -> NoReturn:
        _refused(type(self).__name__)

    def __getstate__(self) -> NoReturn:
        _refused(type(self).__name__)

    def __copy__(self) -> Any:
        return self

    def __deepcopy__(self, memo: object) -> Any:
        return self


@final
class Secret(_Redacted):
    """A secret's value, with the name its configuration gives it where it
    has one.

    The value leaves through :meth:`expose` and nothing else.
    """

    __slots__ = ("_name", "_value")

    _name: str | None
    _value: Callable[[], str]

    def __init__(self, value: str, name: str | None = None) -> None:
        if not isinstance(value, str):
            raise TypeError("a secret's value is a str")
        if name is not None and not isinstance(name, str):
            raise TypeError("a secret's name is a str")
        object.__setattr__(self, "_value", _held(value))
        object.__setattr__(self, "_name", name)

    def __init_subclass__(cls, **kwargs: object) -> NoReturn:
        raise TypeError("a Secret is shown one way, which a subclass could change")

    def __setattr__(self, name: str, value: object) -> NoReturn:
        raise AttributeError("a Secret is not changed")

    def __delattr__(self, name: str) -> NoReturn:
        raise AttributeError("a Secret is not changed")

    @classmethod
    def of(cls, value: str) -> Secret:
        """A secret with no name."""
        return cls(value)

    @classmethod
    def named(cls, name: str, value: str) -> Secret:
        """The secret ``name``, whose value is ``value``."""
        return cls(value, name)

    @property
    def name(self) -> str | None:
        """What the configuration calls it, or ``None``. It is shown wherever
        the value would be, so it is never a part of the secret itself."""
        return self._name

    def expose(self) -> str:
        """The value, for the code that sends it and nothing else."""
        return self._value()

    def redacted(self) -> str:
        """``[REDACTED:NAME]``, or ``[REDACTED]`` where it has no name."""
        return redaction(self._name)

    def same_as(self, other: Secret) -> bool:
        """Whether ``other`` has the same name and the same value. Every byte
        is compared whatever the first difference, so the time taken says
        nothing of where they differ."""
        return self._name == other._name and hmac.compare_digest(
            self._value().encode(), other._value().encode()
        )


Segment = str | Secret
"""One piece of a :class:`SecretText`: plain text, or a secret."""


@final
class SecretText(_Redacted):
    """A text that may carry secrets, such as a URL or a header value, kept
    as its pieces: it is shown as the plain pieces with each secret's
    redaction between them, and the text with its values leaves only
    through :meth:`expose`."""

    __slots__ = ("_segments",)

    _segments: tuple[Segment, ...]

    def __init__(self, segments: Iterable[Segment] = ()) -> None:
        held = tuple(segments)
        for segment in held:
            if not isinstance(segment, str | Secret):
                raise TypeError("a piece of a SecretText is a str or a Secret")
        object.__setattr__(self, "_segments", held)

    def __init_subclass__(cls, **kwargs: object) -> NoReturn:
        raise TypeError("a SecretText is shown one way, which a subclass could change")

    def __setattr__(self, name: str, value: object) -> NoReturn:
        raise AttributeError("a SecretText is not changed")

    def __delattr__(self, name: str) -> NoReturn:
        raise AttributeError("a SecretText is not changed")

    @classmethod
    def empty(cls) -> SecretText:
        """The text with nothing in it, to be added to."""
        return cls()

    @classmethod
    def of(cls, value: str | Secret | SecretText) -> SecretText:
        """The text ``value`` is: plain where it is a text, a secret where it
        is a secret."""
        return value if isinstance(value, SecretText) else cls((value,))

    @property
    def segments(self) -> Sequence[Segment]:
        """Its pieces, in their order."""
        return self._segments

    def and_(self, text: str) -> SecretText:
        """The text followed by the plain ``text``."""
        return SecretText((*self._segments, text))

    def and_secret(self, secret: Secret) -> SecretText:
        """The text followed by ``secret``."""
        return SecretText((*self._segments, secret))

    def expose(self) -> str:
        """The text with every secret's value, for the code that sends it and
        nothing else."""
        return "".join(
            segment.expose() if isinstance(segment, Secret) else segment
            for segment in self._segments
        )

    def redacted(self) -> str:
        """The text with every secret redacted."""
        return self.redacted_with(Secret.redacted)

    def redacted_with(self, stand_in: Callable[[Secret], str]) -> str:
        """The text with what ``stand_in`` answers for each secret written in
        its place, and every plain piece as it is."""
        return "".join(
            stand_in(segment) if isinstance(segment, Secret) else segment
            for segment in self._segments
        )

    def secrets(self) -> list[Secret]:
        """The secrets of the text, in their order."""
        return [segment for segment in self._segments if isinstance(segment, Secret)]

    def holds_secret(self) -> bool:
        """Whether any piece of the text is a secret, whatever its value."""
        return any(isinstance(segment, Secret) for segment in self._segments)


class HoldsSecret(_Redacted):
    """What a class is made from a secret extends, such as a key read from
    one, to be shown only as that secret: its ``repr``, ``str`` and format
    are the secret's redaction, it is not pickled, and the secret leaves
    only through a method of the class's own whose name starts with
    ``expose``, which reads it with :meth:`_expose_secret`.

    A subclass keeps what it holds in ``__slots__`` of its own, and holds
    nothing else that shows the secret.
    """

    __slots__ = ("_HoldsSecret__secret",)

    # The slot is the mangled name, and a type checker reads the name as
    # the class body writes it.
    __secret: Secret

    def __init__(self, secret: Secret) -> None:
        if not isinstance(secret, Secret):
            raise TypeError("what holds a secret is made from a Secret")
        object.__setattr__(self, "_HoldsSecret__secret", secret)

    def __setattr__(self, name: str, value: object) -> NoReturn:
        raise AttributeError(f"a {type(self).__name__} is not changed")

    def __delattr__(self, name: str) -> NoReturn:
        raise AttributeError(f"a {type(self).__name__} is not changed")

    def name(self) -> str | None:
        """The name of the secret it was read from, where it has one."""
        return self.__secret.name

    def redacted(self) -> str:
        """How it is shown wherever its secret would be: the redaction of the
        secret it was read from."""
        return self.__secret.redacted()

    def _expose_secret(self) -> Secret:
        """The secret it holds, for the class that extends it, and nothing
        else."""
        return self.__secret


def without_secrets(text: str, secrets: Iterable[Secret], stand_in: Callable[[Secret], str]) -> str:
    """``text`` with the value of each of ``secrets`` replaced by what
    ``stand_in`` answers for it, wherever it stands.

    The longest is taken out first, counted in bytes of UTF-8, so a secret
    that holds another is taken out whole; of two as long, the one handed
    over first. A secret whose value is empty is passed over.
    """
    held = [secret for secret in secrets if secret.expose() != ""]
    held.sort(key=lambda secret: len(secret.expose().encode()), reverse=True)
    for secret in held:
        text = stand_in(secret).join(text.split(secret.expose()))
    return text
