// What Python's shapes are held in, asked of the dict itself: that each way to print it, and what is
// read out of it, says no secret, and that it is in all else the dict it is.

import { expect, test } from 'vitest';

import { HIDDEN, filesOf, python } from './printed.ts';

/** An account of the vector `secret-paths`, held, and each way there is to print a value. */
const HELD = `
import copy, dataclasses, io, logging, pickle, pprint, reprlib, traceback
r = "[REDACTED]"
node = {"name": "a", "key": x, "next": {"key": x, "all": [{"name": "b", "key": x}]}}
account = {"name": "a", "tokens": [x], "pair": ["a", x], "auth": {"kind": "basic", "pass": x, "note": "n"},
    "key": {"one": x}, "either": x, "map": {"a": [x]}, "login": {"user": x, "pass": x}, "node": node,
    "tree": [[{"leaf": x}], []], "plain": {"kind": "x", "a": "a"}, "rest": {"x": "a", "y": x}, "more": {"z": 1}}
plain = copy.deepcopy(account)
held = g._hiding("Account", account)

def ways(value):
    log = io.StringIO()
    logger = logging.Logger("a")
    logger.addHandler(logging.StreamHandler(log))
    logger.warning("%s", value)
    logger.warning("%r", value)
    logger.warning(value)
    holder = dataclasses.make_dataclass("Holder", ["value"])(value)
    error = ValueError(value)
    error.add_note(f"of {value}")
    try:
        raise LookupError
    except LookupError as failed:
        shown = "".join(traceback.TracebackException.from_exception(failed, capture_locals=True).format())
    assert "value = " in shown
    return [repr(value), str(value), f"{value}", f"{value!r}", f"{value!s}", "{}".format(value), "{!r}".format(value), shown, "%s" % (value,), "%r" % (value,),
        pprint.pformat(value), pprint.pformat(value, width=1), pprint.pformat([value], width=1), reprlib.repr(value), repr([value]), repr({"a": value}),
        repr(holder), str(error), repr(error), "".join(traceback.format_exception(error)), log.getvalue()]

def hides(value):
    for said in ways(value):
        assert x not in said, said
        assert r in said or "..." in said, said
    return True
`;

/** What `use` prints of the account, which asks it with `assert`. */
function asked(use: string): void {
    const said = python(filesOf('python/secret-paths'), `${HELD}${use}\nprint("done")\n`);
    expect(said).toBe('done\n');
    expect(said).not.toContain(HIDDEN);
}

test('a dict that hides prints as the copy to print does, in every way there is', () => {
    asked(`
assert hides(held)
assert str(held) == str(g._redacted("Account", account)), held
# One that is a secret whole prints as its marker.
assert str(g._hiding("Login", {"user": x})) == str(g._hiding("Auth", {"kind": "new", "a": x})) == r
assert x in str(account) and account == plain
`);
});

test('what is read out of a dict that hides is the value, and a dict or a list of it hides too', () => {
    asked(`
assert held == plain and plain == held and held["login"]["pass"] == held.get("either") == x
assert [kind for kind in held if held[kind] != plain[kind]] == []
for one in (held["tokens"], held["pair"], held["auth"], held["key"], held["map"], held["map"]["a"], held["login"],
        held["node"], held["node"]["next"], held["node"]["next"]["all"], held["node"]["next"]["all"][0],
        held["tree"], held["tree"][0], held["tree"][0][0], held["rest"]):
    assert hides(one)
# What holds no secret prints as it is.
assert str(held["plain"]) == str(account["plain"]) and str(held["more"]) == "{'z': 1}"
assert g._hiding("Token", x) is x and g._hiding("Node", None) is None
for views, own in ((held.items(), plain.items()), (held.values(), plain.values())):
    assert hides(views)
    assert list(views) == list(own) and list(reversed(views)) == list(reversed(own)) and len(views) == len(own)
assert ("either", x) in held.items() and x in held.values()
assert held["auth"].items() == plain["auth"].items()
`);
});

test('a dict that hides is written as JSON whole, and is plain where it is made so', () => {
    asked(`
for how in ({}, {"indent": 2}, {"sort_keys": True}, {"indent": 1, "sort_keys": True}):
    assert json.dumps(held, **how) == json.dumps(plain, **how)
for made in (dict(held), {**held}):
    assert type(made) is dict and made == plain and x in str(made)
assert type(list(held["tokens"])) is list
`);
});

test('a copy of a dict that hides is one, a pickled one too', () => {
    asked(`
copies = [copy.copy(held), held.copy(), copy.deepcopy(held)]
for protocol in range(pickle.HIGHEST_PROTOCOL + 1):
    for dumps in (pickle.dumps, pickle._dumps):
        copies.append(pickle.loads(dumps(held, protocol)))
for made in copies:
    assert type(made) is type(held) and made == plain
    assert hides(made) and hides(made["node"]["next"]) and hides(made["tokens"])
    made["either"] = [x]
    assert hides(made) and held["either"] == x
assert copy.copy(held)["node"] is held["node"]
apart = copy.deepcopy(held)
apart["node"]["next"]["key"] = "other"
assert held == plain and apart != plain
tokens = held["tokens"]
for made in (copy.copy(tokens), copy.deepcopy(tokens), pickle.loads(pickle.dumps(tokens))):
    assert type(made) is type(tokens) and made == [x] and hides(made)
`);
});

test('what is put in a dict that hides later is hidden too', () => {
    asked(`
node = g._hiding("Node", {})
node["key"] = x
node["next"] = {"key": x, "next": {"key": x}}
node.setdefault("next", {})["next"]["all"] = [{"key": x}]
node.setdefault("all", []).append({"key": x})
every = node["all"]
every.insert(0, {"key": x})
every.extend(iter([{"key": x}]))
every += [{"key": x}]
every[0] = {"key": x}
every[1:2] = [{"key": x}, {"key": x}]
assert node["all"] is every and len(every) == 5
for one in (node, node["next"], node["next"]["next"], node["next"]["next"]["all"][0], every, *every):
    assert hides(one)
login = {"user": x}
held.update({"login": login}, either=x)
held.update([("tokens", [x, x])])
assert hides(held) and hides(held["login"]) and hides(held["tokens"]) and type(login) is dict
held["more"] = {"z": 2, "deep": []}
assert "'more': {'z': 2, 'deep': []}" in str(held)
held["more"]["deep"].append({"login": x})
assert hides(held) and hides(held["more"]["deep"][0])
# One that hides what it was made with does so wherever it is put, and in a copy of that.
held["other"] = g._hiding("KeyOne", {"one": x})
for made in (held, copy.deepcopy(held), pickle.loads(pickle.dumps(held))):
    assert hides(made) and hides(made["other"])
held["more"] = [g._hiding("KeyOne", {"one": x})]
assert hides(held)
`);
});

test('a union is hidden by what its tag says, and as any of its variants until it says', () => {
    asked(`
auth = g._hiding("Auth", {"kind": "key", "id": x})
auth["of"] = {"name": "seen", "either": x}
assert hides(auth) and hides(auth["of"]) and "seen" in str(auth["of"]) and "seen" in str(auth)
auth = g._hiding("Auth", {})
assert str(auth) == r
auth["of"] = {"name": "a", "either": x}
assert str(auth) == r and hides(auth["of"])
auth["kind"] = "key"
auth["id"] = x
assert hides(auth) and hides(auth["of"]) and str(auth).startswith("{'of': ")
auth = g._hiding("Auth", {"kind": "none", "more": {"a": "seen"}})
assert "seen" in str(auth)
auth["kind"] = "a!b"
assert hides(auth) and hides(auth["more"])
assert hides(g._hiding("Auth", {"kind": "new", "more": {"a": x}})["more"])
`);
});

test('a member that is marked is hidden by its name, wherever a value holds it', () => {
    asked(`
moved = {"new": {"login": x, "name": "seen", "deep": [[{"pass": x, "tokens": [x], "id": None}]]},
    "tokens": {"a": x}, "node": {"login": [x]}, "plain": {"kind": "x", "a": "b", "either": {"a": x}},
    "map": [[x]], "auth": {"kind": "none", "leaf": x}, "more": ({"one": x},)}
held = g._hiding("Account", moved)
wanted = {"new": {"login": r, "name": "seen", "deep": [[{"pass": r, "tokens": [r], "id": r}]]},
    "tokens": r, "node": {"login": r}, "plain": {"kind": "x", "a": "b", "either": r},
    "map": r, "auth": {"kind": "none", "leaf": r}, "more": [{"one": r}]}
assert g._redacted("Account", moved) == wanted
assert str(held) == str(wanted) and hides(held)
for one in (held["new"], held["new"]["deep"], held["new"]["deep"][0][0], held["node"], held["tokens"], held["map"]):
    assert hides(one)
# A name is hidden in a member the type has for something else, and one only another type marks is not.
assert g._redacted("Account", {"name": "a", "key": "b"}) == {"name": "a", "key": r}
assert str(g._hiding("Node", {"new": {"login": "seen", "key": x}})) == str({"new": {"login": "seen", "key": r}})
# A member that only leads to one is not, where nothing in it could be a secret of no name.
assert g._redacted("Account", {"new": {"next": "seen", "auth": "${HIDDEN}"}}) == {"new": {"next": "seen", "auth": r}}
# Nothing in place of a secret, or of a list or a map of them, is hidden, and nothing elsewhere is not.
nothing = {"login": None, "tokens": None, "map": {"a": None}, "pair": None, "node": None, "name": None}
wanted = {"login": r, "tokens": r, "map": {"a": r}, "pair": r, "node": None, "name": None}
assert g._redacted("Account", nothing) == wanted and str(g._hiding("Account", nothing)) == str(wanted)
# The table says which types there are.
assert "Account" in g._HIDDEN and "Plain" in g._HIDDEN and "account" not in g._HIDDEN
`);
});

test('a dict and a list made anew by their own types hide what any type marks', () => {
    asked(`
Holder = dataclasses.make_dataclass("Holder", ["value"])
held["new"] = [{"login": x, "names": [{"a": "seen"}]}]
for value in (held, held["new"], held["tokens"], held["node"], held["node"]["next"]["all"]):
    for made in (dataclasses.asdict(Holder(value))["value"], dataclasses.astuple(Holder([value]))[0][0],
            dataclasses.replace(Holder(None), value=value).value):
        assert type(made) is type(value) and made == value and hides(made)
    assert hides(dataclasses.asdict(Holder({"a": [value]})))
again = dataclasses.asdict(Holder(held))["value"]
assert "seen" in str(again) and hides(again["node"]["next"]) and hides(again["new"][0])
again["more"] = {"pass": x}
assert hides(again) and hides(again["more"])
built = type(held)([("login", x), ("leaf", x), ("name", "a"), ("more", {"id": x})])
assert str(built) == str({"login": r, "leaf": r, "name": "a", "more": {"id": r}}) and hides(built["more"])
assert str(type(held)()) == "{}" and str(type(held["tokens"])()) == "[]"
# A list has no name to go by: a text in it may be a secret, and a dict in it tells by its own names.
assert str(type(held["tokens"])(iter([x, None, {"name": "a", "one": x}, [x]]))) == str([r, r, {"name": "a", "one": r}, [x]])
assert hides(type(held)(g._hiding("AccountRest", {"x": "a", "y": x})))
assert hides(type(held["tokens"])(held["pair"]))
`);
    const said = python(
        filesOf('python/secret-paths-many'),
        `
made = g._hiding("All", {"names": ["seen"], "many": {"f64": x}})
made = type(made)((name, type(made["names"])(held) if name == "names" else held) for name, held in made.items())
print(made)
`,
    );
    expect(said).toBe("{'names': ['seen'], 'many': {'f64': '[REDACTED]'}}\n");
});

test('two dicts of which one hides are joined into one that does, and so are two lists', () => {
    asked(`
one = g._hiding("KeyOne", {"one": x})
for made, wanted in (
    (held | {"name": "b"}, plain | {"name": "b"}),
    ({"name": "b", "z": 1} | held, {"name": "b", "z": 1} | plain),
    (held | one, plain | {"one": x}),
    (one | held, {"one": x} | plain),
    ({"z": {"a": 1}} | one, {"z": {"a": 1}, "one": x}),
):
    assert made == wanted and list(made) == list(wanted) and hides(made)
assert held == plain
held |= one
assert hides(held) and held["one"] == x
held |= [("either", [x])]
assert hides(held) and type(held) is type(one)
tokens = held["tokens"]
for made, wanted in (
    (tokens + [x], [x, x]), (["a"] + tokens, ["a", x]), (tokens * 2, [x, x]), (2 * tokens, [x, x]),
    (tokens[:], [x]), (tokens + tokens[:0], [x]),
):
    assert made == wanted and type(made) is type(tokens) and hides(made)
assert tokens == [x] and hides(g._hiding("Tree", [])[:] + tokens)
for wrong in (lambda: held | 1, lambda: 1 | held, lambda: tokens + 1, lambda: (1,) + tokens):
    try:
        wrong()
    except TypeError as error:
        assert x not in str(error)
    else:
        raise AssertionError(wrong)
`);
});

test('what is shown in place of a secret is the caller to choose, in all that comes of a dict', () => {
    asked(`
own = g._hiding("Account", account, "(hidden)")
for made in (own, own["login"], own["tokens"], own["tokens"][:], copy.deepcopy(own), own | {}, {} | own,
        pickle.loads(pickle.dumps(own)), pickle.loads(pickle.dumps(own))["node"]):
    assert "(hidden)" in str(made) and r not in str(made) and x not in str(made)
own["node"]["next"]["next"] = {"key": x}
assert str(own["node"]["next"]["next"]) == "{'key': '(hidden)'}"
assert g._redacted("KeyOne", {"one": x}, marker="-") == {"one": "-"}
`);
});

test('a dict that hides is made, copied and printed however deep it is, and where it holds itself', () => {
    asked(`
deep = {"key": x}
for _ in range(20_000):
    deep = {"key": x, "next": deep}
made = g._hiding("Node", deep)
said = str(made)
assert said.count(r) == 20_001 and x not in said
apart = copy.deepcopy(made)
apart["next"]["key"] = "other"
assert made["next"]["key"] == x and type(apart["next"]["next"]) is type(made)
g._redacted("Node", deep)
lists = {"key": x, "name": "a"}
for _ in range(20_000):
    lists = [lists]
under = g._hiding("Node", {"new": lists})["new"]
assert hides(under)
while isinstance(under, list):
    under = under[0]
assert str(under) == str({"key": r, "name": "a"})
round = {"key": x}
round["next"] = round
made = g._hiding("Node", round)
assert hides(made) and hides(made["next"])
made["next"] = made
assert hides(made) and hides(copy.deepcopy(made)) and g._redacted("Node", round) == {"key": r, "next": r}
twice = {"key": x}
made = g._hiding("Node", {"all": [twice, twice]})
assert made["all"][0] is made["all"][1]
`);
});

test('the table is asked of the shape that is named, and a tuple is left as it is', () => {
    const said = python(
        filesOf('python/secret-shapes-told'),
        `
made = g._hiding("Depths", {"list": (x,), "tuple": ["a", x]})
assert str(made) == str({"list": ["[REDACTED]"], "tuple": ["[REDACTED]", "[REDACTED]"]}), made
assert made["list"] == (x,)
for value in (1, {}):
    try:
        g._hiding("nope", value)
    except KeyError as error:
        print(error)
`,
    );
    expect(said).toBe("'nope'\n'nope'\n");
});
