"""What every package's tests share: the vectors read as every
implementation reads them, every case answered before the run fails, and a
zone that names no offset, which every package refuses a moment in.

It reads ``vectors/<component>/`` and a crate's ``tables.json`` from the
repository the packages sit in, when the test runs, as the Rust runners
read them: a case is a file's path under the component's directory,
without ``.json``, with ``/`` between its parts, and a file or directory
whose name starts with a dot is passed over. It is test code, and ships in
no package.
"""

from __future__ import annotations

import base64
import binascii
import faulthandler
import inspect
import json
import sys
import traceback
from collections.abc import Callable, Iterable
from concurrent.futures import ThreadPoolExecutor
from dataclasses import FrozenInstanceError, fields
from datetime import datetime, timedelta, tzinfo
from enum import Enum
from pathlib import Path
from types import FrameType, ModuleType, TracebackType
from typing import Any

ROOT = Path(__file__).resolve().parents[3]
"""The repository's root: this file is ``packages/python/testing/``'s."""

SEAM = "<>"
"""What a vector holds where a secret scanner would otherwise read an
invented credential as a real one, in the components whose README says so."""

CRATE_ONLY = "CRATE-ONLY.md"
"""The file that marks a directory of vectors the crate alone answers."""

PASSED_OVER = "PASSED-OVER-BY-BRIDGE.md"
"""The file that marks a directory of vectors the bridge carries no form of,
which every package here is a layer over."""

DEEPEST = 16
"""How deep the directories of one component's vectors go at the most."""

MOST_FILES = 4096
"""How many files one component's vectors hold at the most."""


def files(component: str) -> list[tuple[str, bytes]]:
    """Every file under ``vectors/<component>/``, each as its path under it
    and its bytes, in the order of their paths."""
    directory = ROOT / "vectors" / component
    found: dict[str, Path] = {}

    def walk(at: Path, prefix: str, depth: int) -> None:
        if depth > DEEPEST:
            raise AssertionError(f"{directory}: the directories are more than {DEEPEST} deep")
        for entry in sorted(at.iterdir()):
            if entry.name.startswith("."):
                continue
            name = f"{prefix}{entry.name}"
            if entry.is_dir():
                walk(entry, f"{name}/", depth + 1)
            else:
                found[name] = entry
                if len(found) > MOST_FILES:
                    raise AssertionError(f"{directory}: more than {MOST_FILES} files")

    walk(directory, "", 0)
    return [(name, found[name].read_bytes()) for name in sorted(found)]


def read(component: str) -> list[tuple[str, str]]:
    """Every vector of ``component``, each as its case and its text."""
    return [
        (name.removesuffix(".json"), raw.decode("utf-8")) for name, raw in files(component) if name.endswith(".json")
    ]


def shared(component: str) -> list[tuple[str, str]]:
    """The vectors of ``component`` a package here answers: those :func:`read`
    reads, but for each below a directory that holds a ``CRATE-ONLY.md`` or
    a ``PASSED-OVER-BY-BRIDGE.md``. What it passes over is marked where the
    vectors are, so no runner keeps a list of its own."""
    below = [
        name.removesuffix(marker)
        for name, _ in files(component)
        for marker in (CRATE_ONLY, PASSED_OVER)
        if name == marker or name.endswith(f"/{marker}")
    ]
    return [(case, text) for case, text in read(component) if not any(case.startswith(one) for one in below)]


def without_seams(text: str) -> str:
    """``text`` without its seams, as every implementation reads a vector of
    a component that has them."""
    return text.replace(SEAM, "")


def tables(crate: str) -> dict[str, Any]:
    """The constants of ``lunarlight-<crate>``, as its ``tables.json`` writes
    them."""
    held: dict[str, Any] = json.loads((ROOT / "crates" / f"lunarlight-{crate}" / "tables.json").read_text("utf-8"))
    return held


def body(given: dict[str, Any], key: str) -> bytes | None:
    """The bytes of ``given`` under ``key``: its text, or where it is left
    out, the base64 under ``<key>_base64``."""
    text = given.get(key)
    if isinstance(text, str):
        return text.encode()
    written = given.get(f"{key}_base64")
    if not isinstance(written, str):
        return None
    try:
        return base64.b64decode(written, validate=True)
    except binascii.Error:
        return None


def texts(value: Any) -> list[str] | None:
    """The texts of the JSON list ``value``: none where it is left out, and
    nothing where it is neither a list of texts nor left out."""
    if value is None:
        return []
    if isinstance(value, list) and all(isinstance(item, str) for item in value):
        return list(value)
    return None


def repeated(answer: Any) -> Any:
    """``answer``, a list of equal items, described as ``{times, value}``,
    or nothing where it is no list, is empty, or its items differ."""
    if not isinstance(answer, list) or not answer or any(item != answer[0] for item in answer):
        return None
    return {"times": len(answer), "value": answer[0]}


def described(given: dict[str, Any], answer: Any) -> Any:
    """``answer``, described as ``given`` was: ``levels`` counts the lists or
    objects of one item that hold one another after the object of
    ``under``, and ``value`` is what the innermost holds."""
    within = given.get("within")
    if within not in ("list", "object"):
        return None
    lists = within == "list"
    value = answer
    under = given.get("under")
    if isinstance(under, str):
        if not isinstance(answer, dict) or len(answer) != 1 or under not in answer:
            return None
        value = answer[under]
    levels = 0
    while True:
        if lists and isinstance(value, list) and len(value) == 1:
            value = value[0]
        elif not lists and isinstance(value, dict) and len(value) == 1 and "a" in value:
            value = value["a"]
        else:
            break
        levels += 1
    return {**given, "levels": levels, "value": value}


def answer_every(cases: Iterable[tuple[str, Any]], answer: Callable[[Any], tuple[Any, Any]]) -> int:
    """Answers every one of ``cases``, each a name and what ``answer`` is
    handed, which gives what the vector expects and what was answered. A case
    that raises is answered otherwise, and the others still run; the run
    fails once, listing every case answered otherwise, or where there was no
    case, which a directory that was moved would give."""
    answered = 0
    wrong: list[str] = []
    for name, case in cases:
        answered += 1
        try:
            expected, given = answer(case)
        except Exception:  # noqa: BLE001 - a case that raises is reported with the others
            wrong.append(f"{name}\n  raised:\n{traceback.format_exc()}")
            continue
        if expected != given:
            wrong.append(
                f"{name}\n<<< expected\n{json.dumps(expected, indent=2, ensure_ascii=False)}\n>>>\n"
                f"<<< answered\n{json.dumps(given, indent=2, ensure_ascii=False)}\n>>>"
            )
    if answered == 0:
        raise AssertionError("no case was read")
    if wrong:
        raise AssertionError(f"{len(wrong)} of {answered} cases answered otherwise:\n\n" + "\n\n".join(wrong))
    return answered


def vector(text: str, component: str, case: str) -> tuple[Any, Any]:
    """The input and the expectation of one vector's ``text``, held to say it
    is the ``component`` and ``case`` it is filed as."""
    held = json.loads(text)
    if held.get("component") != component or held.get("case") != case:
        raise AssertionError(f"{case}: filed as {component}/{case}, says {held.get('component')}/{held.get('case')}")
    return held["input"], held["expect"]


def at_once(calls: Iterable[Callable[[], object]], seconds: float = 60) -> None:
    """Makes ``calls`` on threads, all at once, and raises what the first of
    them that failed raised. Calls that wait for one another for ever may do
    so with the interpreter in hand, where no test's deadline is read, so the
    run is ended with every thread's traceback where they are not done within
    ``seconds``."""
    wanted = list(calls)
    faulthandler.dump_traceback_later(seconds, exit=True)
    try:
        # A thread is free for another call only once its own is done, so
        # with one for each no call waits to be begun.
        with ThreadPoolExecutor(max_workers=len(wanted)) as pool:
            made = [pool.submit(call) for call in wanted]
    finally:
        faulthandler.cancel_dump_traceback_later()
    for one in made:
        one.result()


class _Raised:
    """Holds the error its block raises, whichever it is, in place of letting
    it out. What asks the run itself to end, such as an interrupt, goes on."""

    error: Exception | None = None

    def __enter__(self) -> _Raised:
        return self

    def __exit__(
        self, kind: type[BaseException] | None, error: BaseException | None, trace: TracebackType | None
    ) -> bool:
        if not isinstance(error, Exception):
            return False
        self.error = error
        return True


def raising(call: Callable[[], object]) -> str:
    """The traceback of what ``call`` raises, with the locals of every frame
    it went through but this one, as an error reporter shows one: what a test
    holds to show no secret."""
    with _Raised() as raised:
        call()
    error = raised.error
    if error is None:
        raise AssertionError("nothing was raised")
    # This frame holds the error itself, which is no part of the call.
    called = error.__traceback__.tb_next if error.__traceback__ is not None else None
    shown = traceback.TracebackException(type(error), error, called, capture_locals=True)
    return "".join(shown.format())


_MAKERS = frozenset(
    {
        "lunarlight_native.whole",
        "lunarlight.secret._secret._held",
        "lunarlight.secret._secret._held.<locals>.<lambda>",
        "lunarlight.secret._secret.Secret.__init__",
        "lunarlight.secret._secret.Secret.of",
        "lunarlight.secret._secret.Secret.named",
        "lunarlight.secret._secret.Secret.derived",
        "lunarlight.secret._secret.SecretText.derived",
        "lunarlight.trace._export._secret",
        "lunarlight.problem.__create_fn__.<locals>.__init__",
    }
)
"""Where a secret is made of plain text and handed out as it: none of them
fails on a value that a secret has held. So is a problem, by the ``__init__``
its dataclass is given, which sets each text and does nothing else."""


def held_in_frames(call: Callable[[], object], value: str, makers: frozenset[str] = _MAKERS) -> set[str]:
    """Each local of a frame of the packages that showed ``value`` at some
    line of ``call``, but for the frames ``makers`` names. An error can be
    raised at any line, by the engine, by a clock or by a full memory, and a
    reporter shows the locals of each frame it went through."""
    found: set[str] = set()

    def watch(frame: FrameType, event: str, argument: object) -> Any:
        made = f"{frame.f_globals.get('__name__', '')}.{frame.f_code.co_qualname}"
        if not made.startswith(("lunarlight.", "lunarlight_native.")):
            return None
        for name, held in frame.f_locals.copy().items():
            if name == "self" and frame.f_code.co_filename == "<string>":
                # What a dataclass's own `__init__` has made so far: it sets the
                # fields alone and refuses nothing, so no reporter asks it.
                continue
            # Each is asked, in the frames of a maker too: a `repr` that raises
            # there would take the place of the error a reporter is showing.
            if value in repr(held) and made not in makers:
                found.add(f"{made}: {name}")
        return watch

    before = sys.gettrace()
    sys.settrace(watch)
    try:
        call()
    finally:
        sys.settrace(before)
    return found


def _shows_itself(made: type) -> bool:
    """Whether ``made`` writes a ``repr`` of its own: not one a dataclass or a
    named tuple is given, nor an enum's, whose members are whole."""
    if "__repr__" not in vars(made) or issubclass(made, tuple | Enum):
        return False
    written: Any = inspect.unwrap(vars(made)["__repr__"])
    # What a dataclass is given is compiled from a text, of no file.
    return bool(written.__code__.co_filename != "<string>")


def unmade(package: ModuleType) -> dict[str, str]:
    """What each class of ``package`` that shows itself shows before it is
    made, by its name: what a reporter asks where a constructor refused."""
    public = [(name, getattr(package, name)) for name in package.__all__]
    return {name: repr(one.__new__(one)) for name, one in public if inspect.isclass(one) and _shows_itself(one)}


def unchanging(held: Any) -> bool:
    """Whether ``held``, a dataclass, is a value: no field of it is given
    another, and it holds no dictionary of names beside them."""
    for one in fields(held):
        try:
            setattr(held, one.name, getattr(held, one.name))
        except FrozenInstanceError:
            continue
        return False
    return not hasattr(held, "__dict__")


def by_name(call: Callable[..., object]) -> set[str]:
    """What ``call`` takes by its name alone, never by its place."""
    given = inspect.signature(call).parameters
    return {name for name, one in given.items() if one.kind is inspect.Parameter.KEYWORD_ONLY}


class Offsetless(tzinfo):
    """A zone that names no offset from UTC, which leaves a moment in it as
    naive as no zone does: every package refuses one as no instant."""

    def utcoffset(self, dt: datetime | None) -> timedelta | None:
        return None

    def dst(self, dt: datetime | None) -> timedelta | None:
        return None

    def tzname(self, dt: datetime | None) -> str | None:
        return None
