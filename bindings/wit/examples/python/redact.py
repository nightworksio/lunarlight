"""The component called from Python: a text redacted, and a dial judged by a
policy that asks this host what a name stands for.

    python3 redact.py lunarlight_wit_component.wasm

It needs wasmtime's Python package (requirements.txt). A record of the world
is a `Record` with a field for each of its own, named as WIT names it, and a
resource is a handle, whose memory in the component is freed when it is
dropped.
"""

import sys
from typing import Any

from wasmtime import Engine, Store, WasiConfig
from wasmtime.component import Component, Func, Instance, Linker, Record, ResourceAny, Variant

PACKAGE = "nightworksio:lunarlight"
# The version of the world (wit/world.wit), which is not the engines' own.
WORLD = "0.1.0"
TOKEN = b"tok-4f9a-8c21"


def record(**fields: Any) -> Record:
    """A record, an underscore of a name here a hyphen of it in WIT."""
    made = Record()
    for name, value in fields.items():
        setattr(made, name.replace("_", "-"), value)
    return made


class Lunarlight:
    """An instance of the component. One thread uses it at a time."""

    def __init__(self, path: str) -> None:
        engine = Engine()
        self.store = Store(engine)
        # Nothing of this process is handed to the component: no file, no
        # variable and no network.
        self.store.set_wasi(WasiConfig())
        linker = Linker(engine)
        linker.add_wasip2()
        self.instance: Instance = linker.instantiate(self.store, Component.from_file(engine, path))

    def call(self, interface: str, name: str, *arguments: Any) -> Any:
        """What the function `name` of `interface` answers."""
        exported = self.instance.get_export_index(self.store, f"{PACKAGE}/{interface}@{WORLD}")
        index = self.instance.get_export_index(self.store, name, exported)
        if index is None:
            raise LookupError(f"{interface} has no {name}")
        function: Func | None = self.instance.get_func(self.store, index)
        if function is None:
            raise LookupError(f"{name} of {interface} is no function")
        answer = function(self.store, *arguments)
        function.post_return(self.store)
        return answer


def answered(result: Any) -> Any:
    """The value of a result, or its failure as this host's error. A result
    whose values are both records is tagged with which of the two it is, and
    any other is the value itself, where a failure is the one record of a kind
    and a message."""
    value: Any = result
    failed = isinstance(value, Record) and {"kind", "message"} <= set(vars(value))
    if isinstance(result, Variant):
        value, failed = result.payload, result.tag == "err"
    if failed:
        raise ValueError(value.message)
    return value


def redacted(lunarlight: Lunarlight, text: str) -> str:
    """`text` without the token, which the component is lent as a handle."""
    secret = lunarlight.call("secret", "[constructor]secret", TOKEN, "api")
    rules = record(
        marker=None,
        named_known=False,
        keys=None,
        shapes=None,
        known=[secret],
        replaced=[],
        shortest_known=None,
        references=None,
        handed=[],
        marker_key=None,
    )
    redactor = answered(lunarlight.call("redact", "[static]redactor.new", rules))
    # The redactor holds the secret itself, so the handle may go.
    secret.drop(lunarlight.store)
    answer = answered(lunarlight.call("redact", "[method]redactor.text", redactor, text))
    redactor.drop(lunarlight.store)
    return answer.text


def dialled(lunarlight: Lunarlight, host: str, names: dict[str, list[str]]) -> list[str]:
    """The addresses `host` may be dialled at, looked up in `names`."""
    rules = record(outward="only", hosts=None, special_use="refused", one_label=[], own=[])
    policy = answered(lunarlight.call("egress", "[static]policy.new", rules))
    dial = record(host=host, port=443, tls=True, cleartext=False, held=None)
    step = lunarlight.call("egress", "[method]policy.dialing", policy, dial, [])
    # A step that is a resource asks this host what a name stands for, and
    # one that is not is the result.
    while isinstance(step, ResourceAny):
        name = lunarlight.call("egress", "[method]dialing-lookup.host", step)
        step = lunarlight.call("egress", "[static]dialing-lookup.answer", step, names.get(name, "unresolved"))
    policy.drop(lunarlight.store)
    return answered(step).addresses


def main() -> None:
    lunarlight = Lunarlight(sys.argv[1])
    text = redacted(lunarlight, f"sent {TOKEN.decode()} on")
    assert TOKEN.decode() not in text, "the token is in the text"
    print(text)
    try:
        dialled(lunarlight, "inside.example.com", {"inside.example.com": ["127.0.0.1"]})
    except ValueError as refused:
        print(refused)
    else:
        raise AssertionError("an address of this machine was dialled")


if __name__ == "__main__":
    main()
