//! What `_hidden.py` holds beside its table, the same whatever the types are:
//! a copy of a value with no secret in it, and a dict and a list that print
//! as one, for a client that hands its answers on.
//!
//! Both read the table when they are asked, so what is put in such a dict later
//! is hidden as what it was made with, and each dict and list in it hides its
//! own, for one that is read out of it. Nothing here calls itself, as a value
//! nests as deep as whoever sent it likes.
//!
//! A marked member is hidden by its name as well as at its place: a service
//! that is newer than the client sends it in an object no type here names, or
//! in another place, and what is hidden in vain is told more easily than what
//! was shown.

/// The lines of it.
pub(super) const HIDING: &str = r##"def _hiding(shape: str, value: object, marker: str = "[REDACTED]") -> _typing.Any:
    """`value`, of the type named `shape`, held so that no text of it says a secret.

    Each dict and list of it is a copy, a `_HiddenDict` or a `_HiddenList`. Either is
    read, compared, changed and written as JSON as the dict or the list it is, and
    prints as `_redacted` has it: by `repr`, `str`, an f-string, `%r`, a log's line,
    `pprint` and the variables of a traceback, and in what holds it, such as a list, a
    dataclass or an exception. So do its `items()` and `values()`, a copy of it, a
    pickled one too, and what is put in it later. Put the member that is the tag of a
    union in first: what is put in before it is hidden as any variant would.

    One made by its type alone, as `dataclasses.asdict` makes each, is not told what it
    holds: it hides each member any type of the package marks by name, and in a list
    each text, where any type marks the items of one. The values of a map that are
    secrets under any name are hidden by that of the map, and not in it alone. Its
    marker is `[REDACTED]`.

    What is read out of it is the value itself: a text or a number prints as it is,
    and so does what is made plain, by `dict(held)`, `{**held}`, `list(held)` or
    `json.dumps(held)`. A tuple is left as it is and prints whole by itself. A `shape`
    that `_HIDDEN` has no paths of is a `KeyError`: `shape in _HIDDEN` tells.
    """
    paths = _marked(shape)
    return _held(value, paths, marker) if isinstance(value, (dict, list)) else value


def _redacted(shape: str, value: object, marker: str = "[REDACTED]") -> _typing.Any:
    """A copy of `value`, of the type named `shape`, to print: each secret is `marker`.

    A member the type marks, or a type within it, is hidden by its name too, wherever it
    turns up: in an object no type names, in one that moved, and where the type has a
    member of that name that is none. Where a secret may be in a value and no path fits
    what the value is, all of it is `marker`, and so is each item of a tuple that holds
    one. What else no type names is copied as it is. A `shape` that `_HIDDEN` has no
    paths of is a `KeyError`.
    """
    return _shown(value, _marked(shape), marker)


class _HiddenDict(dict[str, _typing.Any]):
    """A dict that prints without the secrets `paths` lead to: see `_hiding`."""

    __slots__ = ("_marker", "_paths")

    def __init__(
        self,
        value: _typing.Any = (),
        paths: _abc.Iterable[str] | None = None,
        marker: str = "[REDACTED]",
    ) -> None:
        super().__init__(value)
        self._marker = marker
        self._paths = _named(frozenset(paths or ()))
        if paths is None:
            _feed(self, None, _anywhere(*_HIDDEN) | _paths_of(value))

    def __repr__(self) -> str:
        return _text(self)

    def __setitem__(self, key: str, value: _typing.Any) -> None:
        super().__setitem__(key, value)
        self._put([key])

    def setdefault(self, key: str, default: _typing.Any = None) -> _typing.Any:
        if key not in self:
            self[key] = default
        return self[key]

    def update(self, /, *held: _typing.Any, **named: _typing.Any) -> None:
        put = dict(*held, **named)
        super().update(put)
        self._put(put, *held)

    def _put(self, keys: _abc.Iterable[str], *held: object) -> None:
        """Hides what was put at `keys`, and where that was `held`, as it did."""
        paths = self._paths.union(*map(_paths_of, held))
        # What a tag says changes where the others hold a secret.
        told = any(path.startswith("/?") for path in paths)
        _feed(self, None if told or paths != self._paths else keys, paths)

    def __or__(self, other: _typing.Any) -> _typing.Any:
        if not isinstance(other, dict):
            return NotImplemented
        made = self.copy()
        made.update(other)
        return made

    def __ror__(self, other: _typing.Any) -> _typing.Any:
        if not isinstance(other, dict):
            return NotImplemented
        made = _held(other, self._paths, self._marker)
        made.update(self)
        return made

    def __ior__(self, other: _typing.Any) -> _typing.Any:
        self.update(other)
        return self

    def copy(self) -> _HiddenDict:
        return _HiddenDict(self, self._paths, self._marker)

    def __copy__(self) -> _HiddenDict:
        return self.copy()

    def __deepcopy__(self, memo: dict[int, _typing.Any]) -> _typing.Any:
        return _copied(self, memo)

    def __reduce_ex__(self, protocol: object) -> tuple[_typing.Any, ...]:
        return _held, (dict(self), self._paths, self._marker)

    def items(self) -> _typing.Any:
        return _HiddenItems(self)

    def values(self) -> _typing.Any:
        return _HiddenValues(self)


class _HiddenItems(_abc.ItemsView[str, _typing.Any]):
    """The items of a `_HiddenDict`, which print as it does."""

    _mapping: _HiddenDict

    def __iter__(self) -> _abc.Iterator[tuple[str, _typing.Any]]:
        return iter(dict.items(self._mapping))

    def __reversed__(self) -> _abc.Iterator[tuple[str, _typing.Any]]:
        return reversed(dict.items(self._mapping))


class _HiddenValues(_abc.ValuesView[_typing.Any]):
    """The values of a `_HiddenDict`, which print as it does."""

    _mapping: _HiddenDict

    def __iter__(self) -> _abc.Iterator[_typing.Any]:
        return iter(dict.values(self._mapping))

    def __reversed__(self) -> _abc.Iterator[_typing.Any]:
        return reversed(dict.values(self._mapping))


class _HiddenList(list[_typing.Any]):
    """A list that prints without the secrets `paths` lead to: see `_hiding`.

    An item may move, so a secret at one place of it is hidden at every place.
    """

    __slots__ = ("_marker", "_paths")

    def __init__(
        self,
        value: _abc.Iterable[_typing.Any] = (),
        paths: _abc.Iterable[str] | None = None,
        marker: str = "[REDACTED]",
    ) -> None:
        super().__init__(value)
        self._marker = marker
        self._paths = _named(frozenset(paths or ()))
        if paths is None:
            # A list has no names to tell its secrets by, and a text in it may be one.
            bare = ["/#/="] if any("/#" in end for end in _ends(*_HIDDEN)) else []
            _feed(self, None, _anywhere(*_HIDDEN).union(bare, _paths_of(value)))

    def __repr__(self) -> str:
        return _text(self)

    def __getitem__(self, at: _typing.Any) -> _typing.Any:
        found = super().__getitem__(at)
        return self._like(found) if isinstance(at, slice) else found

    def __setitem__(self, at: _typing.Any, value: _typing.Any) -> None:
        super().__setitem__(at, value)
        self._put(value if isinstance(at, slice) else ())

    def append(self, value: _typing.Any) -> None:
        super().append(value)
        _feed(self, [-1], self._paths)

    def insert(self, at: _typing.SupportsIndex, value: _typing.Any) -> None:
        super().insert(at, value)
        self._put()

    def extend(self, values: _abc.Iterable[_typing.Any]) -> None:
        super().extend(values)
        self._put(values)

    def _put(self, held: object = ()) -> None:
        """Hides what was put in it, and where that was `held`, as it did."""
        _feed(self, None, self._paths | _paths_of(held))

    def _like(self, value: _typing.Any) -> _HiddenList:
        """`value`, hidden as this is."""
        return _HiddenList(value, self._paths, self._marker)

    def __add__(self, other: _typing.Any) -> _typing.Any:
        if not isinstance(other, list):
            return NotImplemented
        made = self.copy()
        made.extend(other)
        return made

    def __radd__(self, other: _typing.Any) -> _typing.Any:
        if not isinstance(other, list):
            return NotImplemented
        made = self._like(other)
        made.extend(self)
        return made

    def __iadd__(self, other: _typing.Any) -> _typing.Any:
        self.extend(other)
        return self

    def __mul__(self, times: _typing.SupportsIndex) -> _typing.Any:
        return self._like(super().__mul__(times))

    def __rmul__(self, times: _typing.SupportsIndex) -> _typing.Any:
        return self * times

    def copy(self) -> _HiddenList:
        return self._like(self)

    def __copy__(self) -> _HiddenList:
        return self.copy()

    def __deepcopy__(self, memo: dict[int, _typing.Any]) -> _typing.Any:
        return _copied(self, memo)

    def __reduce_ex__(self, protocol: object) -> tuple[_typing.Any, ...]:
        return _held, (list(self), self._paths, self._marker)


# A value nests as deep as whoever sent it likes, so each function below that goes
# through one keeps what is left to do in a list, and calls itself for none of it.


def _held(value: _typing.Any, paths: _abc.Iterable[str], marker: str) -> _typing.Any:
    """`value`, a dict or a list, as one that hides what `paths` lead to."""
    kind = _HiddenDict if isinstance(value, dict) else _HiddenList
    made = kind(value, paths, marker)
    _feed(made, None, made._paths)
    return made


def _feed(
    top: _HiddenDict | _HiddenList,
    keys: _abc.Iterable[_typing.Any] | None,
    paths: frozenset[str],
) -> None:
    """Makes each dict and list `top` holds at `keys`, or anywhere, hide its own."""
    top._paths = _named(paths)
    # Each is made once, so that one held twice is, and one that holds itself ends.
    made: dict[tuple[int, frozenset[str]], tuple[_typing.Any, object]] = {}
    left: list[tuple[_typing.Any, _typing.Any]] = [(top, keys)]
    while left:
        into, keys = left.pop()
        found = _open(into, into._paths, early=True)
        for key in list(_keys(into) if keys is None else keys):
            held = into[key]
            if not isinstance(held, (dict, list)):
                continue
            beneath = _beneath(found, _step(into, key))
            if beneath <= _paths_of(held):
                continue
            once = (id(held), beneath)
            if once not in made:
                kind = _HiddenDict if isinstance(held, dict) else _HiddenList
                new = kind(held, beneath | _paths_of(held), into._marker)
                made[once] = (new, held)
                left.append((new, None))
            _set(into, key, made[once][0])


def _copied(
    top: _HiddenDict | _HiddenList, memo: dict[int, _typing.Any]
) -> _typing.Any:
    """A deep copy of `top`, which hides what it does."""
    copied = memo[id(top)] = top.copy()
    left: list[_typing.Any] = [copied]
    while left:
        into = left.pop()
        for key in list(_keys(into)):
            held = into[key]
            if id(held) not in memo and isinstance(held, (_HiddenDict, _HiddenList)):
                memo[id(held)] = held.copy()
                left.append(memo[id(held)])
            _set(into, key, _copy.deepcopy(held, memo))
    return copied


def _shown(value: object, paths: frozenset[str], marker: str) -> _typing.Any:
    """A plain copy of `value` with `marker` in place of what `paths` lead to."""
    top: list[_typing.Any] = [None]
    within: set[int] = set()
    left: list[tuple[_typing.Any, _typing.Any, _typing.Any, frozenset[str]]]
    left = [(top, 0, value, paths)]
    while left:
        into, at, held, paths = left.pop()
        if into is None:
            within.remove(at)
            continue
        found = _open(held, paths | _paths_of(held))
        # One that holds itself has no end.
        if found is None or id(held) in within:
            into[at] = marker
        elif isinstance(held, (dict, list, tuple)):
            into[at] = made = (
                dict.fromkeys(held) if isinstance(held, dict) else [None] * len(held)
            )
            within.add(id(held))
            left.append((None, id(held), None, paths))
            for key in _keys(held):
                left.append((made, key, held[key], _beneath(found, _step(held, key))))
        else:
            into[at] = held
    return top[0]


def _text(top: _HiddenDict | _HiddenList) -> str:
    """What `top` prints: what a dict or a list does, or its marker alone."""
    shown = _shown(top, top._paths, top._marker)
    if isinstance(shown, str):
        return shown
    said: list[str] = []
    left: list[tuple[_typing.Any, bool]] = [(shown, False)]
    while left:
        held, written = left.pop()
        if written:
            said.append(held)
        elif isinstance(held, (dict, list)):
            opens, closes = "{}" if isinstance(held, dict) else "[]"
            parts: list[tuple[_typing.Any, bool]] = [(opens, True)]
            for at, key in enumerate(_keys(held)):
                parts.append((", " if at else "", True))
                if isinstance(held, dict):
                    parts.append((f"{key!r}: ", True))
                parts.append((held[key], False))
            parts.append((closes, True))
            left += reversed(parts)
        else:
            said.append(repr(held))
    return "".join(said)


def _keys(held: _typing.Any) -> _abc.Iterable[_typing.Any]:
    return held if isinstance(held, dict) else range(len(held))


def _step(held: object, key: object) -> str:
    return _part(key) if isinstance(held, dict) else "#"


def _set(into: _typing.Any, key: _typing.Any, value: object) -> None:
    if isinstance(into, dict):
        dict.__setitem__(into, key, value)
    else:
        list.__setitem__(into, key, value)


def _paths_of(held: object) -> frozenset[str]:
    if isinstance(held, (_HiddenDict, _HiddenList)):
        return held._paths
    return frozenset()


def _marked(shape: str) -> frozenset[str]:
    """The paths of `shape`, and of each member marked in it, wherever that turns up."""
    return _HIDDEN[shape] | _anywhere(shape)


@_functools.cache
def _anywhere(*shapes: str) -> frozenset[str]:
    """`/**` before the last name of each path of `shapes`, and what follows that name."""
    return frozenset(f"/**{end}" for named, end in _ends(*shapes) if named)


@_functools.cache
def _ends(*shapes: str) -> frozenset[tuple[bool, str]]:
    """Each path of `shapes` and of the types within, from its last name on.

    One of no name is whole, and told by its first part. One that goes on with a type
    is left out where each secret of that has a name, whose own end is there.
    """
    found: set[tuple[bool, str]] = set()
    seen: set[str] = set()
    left = list(shapes)
    while left:
        shape = left.pop()
        if shape in seen:
            continue
        seen.add(shape)
        for path in _HIDDEN[shape]:
            named, end = _end(path)
            _, goes_on, within = path.partition("@")
            if goes_on:
                left.append(within)
            if not goes_on or _unnamed(within):
                found.add((named, end))
    return frozenset(found)


def _unnamed(shape: str) -> bool:
    """Whether a value of `shape` may hold a secret that no member's name leads to."""
    seen: set[str] = set()
    left = [shape]
    while left:
        shape = left.pop()
        if shape in seen:
            continue
        seen.add(shape)
        for path in _HIDDEN[shape]:
            if not _end(path)[0]:
                _, goes_on, within = path.partition("@")
                if not goes_on:
                    return True
                left.append(within)
    return False


def _end(path: str) -> tuple[bool, str]:
    """Whether `path` has a name in it, and `path` from the last one on."""
    parts = path.split("/")
    for at in range(len(parts) - 1, 0, -1):
        if not parts[at].startswith(("*", "#", "?", "@")):
            return True, "/" + "/".join(parts[at:])
    return False, path


@_functools.lru_cache(1024)
def _named(paths: frozenset[str]) -> frozenset[str]:
    """`paths` with those of a type in place of its name."""
    found: set[str] = set()
    named: set[str] = set()
    left = list(paths)
    while left:
        path = left.pop()
        if not path.startswith("/@"):
            found.add(path)
        elif path not in named:
            named.add(path)
            left += _HIDDEN[path[2:]]
    return frozenset(found)


def _open(
    value: object, paths: frozenset[str], early: bool = False
) -> frozenset[str] | None:
    """Those of `paths` that go on in `value`, or `None` where all of it is a secret.

    It is so too where it is not what they say it is, and where there is nothing in
    place of a list or a map of secrets. After `/**` a path goes on from any member of
    its name, at any depth, and `/=` is a value that holds no other. Where it is
    `early`, its tag may still be put in it, and until then it is taken for each of its
    variants.
    """
    holds = isinstance(value, (dict, list, tuple))
    left = [paths]
    found: set[str] = set()
    anywhere: set[str] = set()
    while left:
        parted = _parted(left.pop())
        if "" in parted.ends or ("=" in parted.ends and not holds):
            return None
        anywhere |= parted.anywhere
        found |= parted.found
        for asked, rest in parted.asked if value is not None else ():
            if _told(value, asked, early):
                left.append(frozenset([rest]))
    if not found or (value is None and all(_end(path)[0] for path in found)):
        return frozenset(anywhere)
    listed = isinstance(value, (list, tuple))
    fits = frozenset(path for path in found if path.startswith("/#") == listed)
    return fits | anywhere if fits and holds else None


class _Parted(_typing.NamedTuple):
    """Paths by what they ask of a value: see `_open`."""

    ends: frozenset[str]
    anywhere: frozenset[str]
    asked: frozenset[tuple[str, str]]
    found: frozenset[str]


@_functools.lru_cache(1024)
def _parted(paths: frozenset[str]) -> _Parted:
    """`paths` by the first part of each, with those of a type in place of its name."""
    ends: set[str] = set()
    anywhere: set[str] = set()
    asked: set[tuple[str, str]] = set()
    found: set[str] = set()
    for path in _named(paths):
        step, slash, rest = path[1:].partition("/")
        if path in ("", "/="):
            ends.add(path[1:])
        elif step == "**":
            anywhere.add(path)
        elif step.startswith("?"):
            asked.add((step[1:], slash + rest))
        else:
            found.add(path)
    return _Parted(
        frozenset(ends), frozenset(anywhere), frozenset(asked), frozenset(found)
    )


@_functools.lru_cache(1024)
def _beneath(paths: frozenset[str] | None, step: str) -> frozenset[str]:
    """What is left of `paths`, or of a secret's, past the `step` to what is held."""
    if paths is None:
        return frozenset([""])
    found: set[str] = set()
    for path in paths:
        if path.startswith("/**"):
            found.add(path)
            path = path[3:]
        name, slash, rest = path[1:].partition("/")
        if _names(name, step):
            found.add(slash + rest)
    return _named(frozenset(found))


def _names(part: str, step: str) -> bool:
    if part.startswith("*"):
        return step not in part.split("!")[1:]
    return part == step or (step == "#" and part.startswith("#"))


def _told(value: object, asked: str, early: bool) -> bool:
    tag, *others = asked.split("!")
    tag, *wanted = tag.split("=")
    held = value if isinstance(value, dict) else {}
    said = [_part(one) for name, one in held.items() if _part(name) == tag]
    if not said:
        return early == bool(wanted)
    return said == wanted if wanted else said[0] not in others


def _part(name: object) -> str:
    return str(name).translate(_ESCAPED)


_ESCAPED: _typing.Final = {ord(one): f"~{at}" for at, one in enumerate("~/*?!#=@")}"##;
