"""How a package lends secrets to an engine: beside the JSON of a request,
which names each by its place, and never written into it."""

from __future__ import annotations

from typing import Any, NoReturn, final

from lunarlight_native import Fault

from ._secret import Secret, SecretText, _Redacted


@final
class Lent(_Redacted):
    """The secrets one call hands an engine beside its JSON, which names each
    by its place: every package of the kit that hands one over does it with
    this, so that no secret is written into JSON. It shows how many it holds,
    and nothing of them."""

    __slots__ = ("_secrets",)

    _secrets: list[Secret]

    def __init__(self) -> None:
        self._secrets = []

    def __init_subclass__(cls, **kwargs: object) -> NoReturn:
        raise TypeError("a Lent is shown one way, which a subclass could change")

    def place(self, secret: Secret) -> int:
        """The place of ``secret``, which is added."""
        if not isinstance(secret, Secret):
            raise TypeError("what is lent to an engine is a Secret")
        self._secrets.append(secret)
        return len(self._secrets) - 1

    def pieces(self, text: SecretText) -> list[dict[str, Any]]:
        """``text`` as an engine reads one that may carry a secret: each plain
        piece as ``{"plain": …}``, and each secret, which is added, as
        ``{"secret": <its place>}``."""
        return [
            {"secret": self.place(segment)} if isinstance(segment, Secret) else {"plain": segment}
            for segment in text.segments
        ]

    def text(self, written: Any) -> SecretText:
        """The text an engine answers, as :meth:`pieces` writes one or plain,
        with each secret the one that was lent, its name, its hosts and its
        expiry with it.

        :raises Fault: where it names a secret that was not lent, which no
            engine does.
        """
        if isinstance(written, str):
            return SecretText.of(written)
        return SecretText(piece["plain"] if "plain" in piece else self._at(piece["secret"]) for piece in written)

    def _at(self, place: int) -> Secret:
        if not 0 <= place < len(self._secrets):
            raise Fault("the engine answered a secret it was not lent")
        return self._secrets[place]

    def names(self) -> list[str | None]:
        """The name of each, in the order of their places."""
        return [secret.name for secret in self._secrets]

    def bounds(self) -> list[tuple[list[str], bool] | None]:
        """The hosts each is bound to and whether it goes there over plain
        ``http`` too, or ``None`` where it is bound to none, in the order of
        their places: for an engine that says a host may connect, and refuses
        one that would take a secret elsewhere."""
        bounds = (secret.bound for secret in self._secrets)
        return [None if bound is None else (list(bound.hosts), bound.takes_plain) for bound in bounds]

    def expose(self) -> list[bytes]:
        """The value of each as bytes, in the order of their places, for the
        engine and nothing else: a key that is no text crosses as the bytes
        it is."""
        return [secret.expose_bytes() for secret in self._secrets]

    def redacted(self) -> str:
        """How many secrets it holds."""
        return f"Lent({len(self._secrets)})"
