"""A call over much that the host handed lets every other thread go on while
it is read, and one over little is done before another thread is let in."""

from __future__ import annotations

import sys
from threading import Event, Thread
from typing import TYPE_CHECKING

import pytest

from lunarlight_native import _native

if TYPE_CHECKING:
    from collections.abc import Callable

LINE = "GET /notes 200 in 3 ms, for a client that gives no name\n"
LONG = LINE * 20_000
EVENT = b'{"specversion":"1.0","id":"1","source":"/s","type":"t","data":"%s"}' % (b"a" * 900)
BATCH = b"[" + b",".join([EVENT] * 900) + b"]"


def order(call: Callable[[], object]) -> list[str]:
    """What is done first: ``call``, on a thread of its own, or what this
    thread goes on with once the call is begun. A thread holds the interpreter
    for a minute here unless it lets go of it, so this one goes on before the
    call is done only where the call itself lets it."""
    done: list[str] = []
    begun = Event()

    def work() -> None:
        begun.set()
        call()
        done.append("the call")

    interval = sys.getswitchinterval()
    sys.setswitchinterval(60)
    try:
        worker = Thread(target=work)
        worker.start()
        begun.wait()
        done.append("another thread")
        worker.join()
    finally:
        sys.setswitchinterval(interval)
    return done


@pytest.mark.parametrize(
    "call",
    [
        lambda: _native.Redactor("{}").text(LONG),
        lambda: _native.Gate([b"hunter2-made-for-this-test"]).finds(LONG.encode()),
        lambda: _native.cloudevents_each(BATCH, "{}"),
    ],
)
def test_a_call_over_much_lets_another_thread_go_on(call: Callable[[], object]) -> None:
    assert order(call) == ["another thread", "the call"]


def test_a_call_over_little_is_done_first() -> None:
    assert order(lambda: _native.Redactor("{}").text(LINE)) == ["the call", "another thread"]
