// What a generated type prints of a secret it holds, asked of the types themselves: each of the
// vector `generate/<language>/secret` and `secret-open` is made with one and printed in every way its
// language has, nested ones too. Rust's are asked in the crate's `tests/secret.rs`.

import { spawnSync } from 'node:child_process';
import { inspect } from 'node:util';

import { Limits, Schema } from '@nightworksio/lunarlight-schema';
import ts from 'typescript';
import { expect, test } from 'vitest';

import { type File, Generator, LANGUAGES, Shown } from '../src/index.ts';
import { namesItself } from '../src/generate/plan.ts';
import { given } from '../src/generate/preset.ts';
import { answer } from './answer.ts';
import { cases } from './cases.ts';

/** The files the vector `name` answers. */
function filesOf(name: string): File[] {
    const [vector] = cases().filter(({ path }) => path.endsWith(`generate/${name}.json`));
    return (answer(vector?.input ?? {}) as { files: File[] }).files;
}

/** What `command` prints of `script`, handed `files` as JSON. */
function printed(command: string, args: readonly string[], files: readonly File[]): string {
    const input = JSON.stringify(files.map(({ path, text }) => ({ path, text })));
    const run = spawnSync(command, args, { input, encoding: 'utf8' });
    expect(run.stderr).toBe('');
    expect(run.status).toBe(0);
    return run.stdout;
}

/** The value each secret below holds, and the one each value that is none does. */
const HIDDEN = 'hunter2';
const SEEN = 'seen';

/** Python's package of the files, made in memory, and then `use` of it as `g`. */
function python(files: readonly File[], use: string): string {
    const load = `
import json, sys, types, typing
files = {file["path"]: file["text"] for file in json.loads(sys.stdin.read())}
g = types.ModuleType("g")
g.__path__ = []
sys.modules["g"] = g
first = [path for path in files if path == "_unset.py"]
last = ["__init__.py"]
for path in first + [path for path in files if path not in first + last] + last:
    name = "g" if path == "__init__.py" else "g." + path[:-3]
    module = g if name == "g" else types.ModuleType(name)
    module.__package__ = "g"
    sys.modules[name] = module
    exec(compile(files[path], path, "exec"), module.__dict__)
x = "${HIDDEN}"
`;
    return printed('python3', ['-I', '-c', load + use], files);
}

/** The fields of the vector `secret-depths`, each of which holds a secret at a depth of its own. */
const DEPTHS = [
    'bare',
    'nullable',
    'list',
    'map',
    'tuple',
    'deep',
    'object',
    'union',
    'option',
    'named',
];

/** PHP's classes of the files, an interface before what implements it, and then `use` of them. */
function php(files: readonly File[], use: string): string {
    const ordered = [...files].sort(
        (one, other) =>
            Number(other.text.includes('\ninterface')) - Number(one.text.includes('\ninterface')),
    );
    const load = `
foreach (json_decode(stream_get_contents(STDIN), true) as $file) {
    eval(substr($file['text'], 5));
}
$x = '${HIDDEN}';
`;
    return printed('php', ['-d', 'zend.exception_ignore_args=0', '-r', load + use], ordered);
}

test('python prints no secret of a type, whatever holds it', () => {
    const said = python(
        filesOf('python/secret'),
        `
basic = g.AuthBasic(pass_=x, note="${SEEN}")
nested = g.AccountNested(a=g.AccountNestedA(b=x))
account = g.Account(name="${SEEN}", api_key=x, all=x, named=x, list_=[x], login=g.LoginValue(user=x, pass_=x),
    level=x, auth=basic, mixed=x, either=x, null=x, pair=("a", x), map={"a": [x]}, nested=nested,
    rest=g.AccountRest(x="${SEEN}", rest={"a": x}))
key = g.AuthKey(id=x, of=account, rest={"a": x})
every = [account, key, g.Account(name="a", api_key=x, auth=key), account.login, basic, account.rest, nested, nested.a]
print(repr(every), str(every), f"{every}", "%s" % every)
`,
    );
    expect(said).not.toContain(HIDDEN);
    // What is no secret is printed.
    expect(said).toContain(`name='${SEEN}'`);
    expect(said).toContain(`note='${SEEN}'`);
    expect(said).toContain(`x='${SEEN}'`);
    const open = python(
        filesOf('python/secret-open'),
        `
auth, key = g.AuthUnrecognised(value={"kind": "new", "p": x}), g.AccountKeyUnrecognised(value=x)
print(repr([auth, key, g.Account(auth=auth, key=key)]))
`,
    );
    expect(open).toContain('AuthUnrecognised()');
    expect(open).not.toContain(HIDDEN);
});

test('no refusal of php says what it was handed for a field that holds a secret, at any depth', () => {
    const files = filesOf('php/secret-depths');
    const each = DEPTHS.map(
        (field) => `
foreach ([$x, 1.5, [$x], [[$x]], (object) ['a' => $x]] as $wrong) {
    try {
        new Types\\Depths(...['name' => 'a', '${field}' => $wrong]);
        echo "${field} taken\\n";
    } catch (TypeError $error) {
        echo "${field} refused\\n", $error, print_r($error->getTrace(), true);
    }
}
`,
    );
    const said = php(files, each.join(''));
    expect(said).not.toContain(HIDDEN);
    for (const field of DEPTHS) {
        expect(said).toContain(`${field} refused`);
    }
});

test('no refusal of python says what it was handed for a field that holds a secret', () => {
    const fields = JSON.stringify([...DEPTHS, 'no_field']);
    const said = python(
        filesOf('python/secret-depths'),
        `
import traceback
for field in ${fields}:
    for wrong in [x, [x], {"a": x}]:
        try:
            print(repr(g.Depths(name="a", **{field: wrong})))
            g.Depths(**{field: wrong})
        except TypeError as error:
            print("refused", error, "".join(traceback.format_exception(error)))
`,
    );
    expect(said).not.toContain(HIDDEN);
    expect(said).toContain('refused');
    expect(said).toContain("Depths(name='a')");
});

test('python makes a class by the defaults of its schema', () => {
    const said = python(
        filesOf('python/defaults'),
        `
one, other = g.Settings(must="a"), g.Settings(must="a")
one.list_.append(1)
print(one, other.list_)
`,
    );
    expect(said).toBe(
        "Settings(on=True, off=False, count=-3, small=255, ratio=1, part=0.5, text='a \"b\" $c \\'d\\'', " +
            "a_word='High one', inline='x', names=[], list_=[1], map={}, nothing=None, something='s', maybe=4, " +
            "class_='k', must='a', without=<_Unset.UNSET: 1>) []\n",
    );
});

test('php prints no secret of a type, whatever holds it', () => {
    const said = php(
        filesOf('php/secret'),
        `
use Types\\{Account, AccountNested, AccountNestedA, AccountRest, AuthBasic, AuthKey, LevelValue, LoginValue};
$nested = new AccountNested(new AccountNestedA($x));
$account = new Account(name: '${SEEN}', apiKey: $x, all: $x, named: $x, list: [$x], login: new LoginValue($x, $x),
    level: LevelValue::Low, auth: new AuthBasic(pass: $x, note: '${SEEN}'), mixed: $x, either: $x, null: $x,
    pair: ['a', $x], map: ['a' => [$x]], nested: $nested, rest: new AccountRest('${SEEN}', ['a' => $x]));
$every = [$account, new AuthKey(id: $x, of: $account, rest: ['a' => $x]), $account->login, $nested, $nested->a];
var_dump($every);
print_r($every);
try {
    new AuthBasic($x, []);
} catch (TypeError $error) {
    echo $error;
    print_r($error->getTrace());
}
`,
    );
    expect(said).not.toContain(HIDDEN);
    expect(said).toContain(`[name] => ${SEEN}`);
    expect(said).toContain(`[note] => ${SEEN}`);
    expect(said).toContain(`[x] => ${SEEN}`);
    expect(said).toContain('[apiKey] => [REDACTED]');
    expect(said).toContain('SensitiveParameterValue');
    const open = php(
        filesOf('php/secret-open'),
        "print_r(new Types\\AuthUnrecognised(['kind' => 'new', 'p' => $x]));",
    );
    expect(open).toContain('[value] => [REDACTED]');
    expect(open).not.toContain(HIDDEN);
});

test('php makes a class by the defaults of its schema', () => {
    const said = php(
        filesOf('php/defaults'),
        "echo json_encode(array_diff_key((array) new Types\\Settings(must: 'a'), ['without' => 1]));",
    );
    expect(JSON.parse(said)).toEqual({
        must: 'a',
        on: true,
        off: false,
        count: -3,
        small: 255,
        ratio: 1,
        part: 0.5,
        text: 'a "b" $c \'d\'',
        aWord: 'High one',
        inline: 'x',
        names: [],
        list: [],
        map: [],
        nothing: null,
        something: 's',
        maybe: 4,
        class: 'k',
    });
});

test('typescript prints no secret of a type, and hands it over where it is asked for', async () => {
    const files = filesOf('typescript/secret');
    const own = files.find(({ path }) => path === '_secret.ts')?.text ?? '';
    const { outputText } = ts.transpileModule(own, {
        compilerOptions: { target: ts.ScriptTarget.ES2022, module: ts.ModuleKind.ESNext },
    });
    const url = `data:text/javascript,${encodeURIComponent(outputText)}`;
    const { _Secret, _exposed } = (await import(/* @vite-ignore */ url)) as {
        _Secret: new (value: unknown) => { expose(): unknown; toString(): string };
        _exposed: (value: unknown) => unknown;
    };
    const held = new _Secret({ user: HIDDEN, of: [new _Secret(HIDDEN)] });
    const every = { name: SEEN, login: held, map: { a: [new _Secret(HIDDEN)] } };
    const said = [
        JSON.stringify(every),
        inspect(every, { depth: null, showHidden: true }),
        String(held),
    ].join('\n');
    expect(said).not.toContain(HIDDEN);
    expect(said).toContain(SEEN);
    expect(said).toContain('[REDACTED]');
    expect(new _Secret(HIDDEN).expose()).toBe(HIDDEN);
    expect(_exposed(every)).toEqual({
        name: SEEN,
        login: { user: HIDDEN, of: [HIDDEN] },
        map: { a: [HIDDEN] },
    });
    expect([_exposed(null), _exposed(1), _exposed([null])]).toEqual([null, 1, [null]]);
});

test('a schema that holds a secret has no shapes, and the types that would print one are named', () => {
    const schema = {
        $defs: {
            A: { type: 'string', secret: true },
            B: {
                properties: {
                    a: { $ref: '#/$defs/A' },
                    c: { properties: { d: {} }, secret: true },
                },
            },
        },
    };
    const marked = Schema.readAll(
        '',
        [['', JSON.stringify(schema)]],
        new Limits(),
        'secret',
    ).model();
    const named = { php: ['A', 'B', 'BC'], python: ['A', 'B', 'BC'] };
    for (const language of ['php', 'python'] as const) {
        const shapes = new Generator(language, { shapes: true });
        expect(() => shapes.files(marked)).toThrow(new Shown(named[language]));
        expect(() => shapes.kept(marked, () => undefined)).toThrow(Shown);
    }
    // Asked for by name, python writes them, and php refuses them all the same.
    const told = { shapesWithSecrets: true };
    expect(() => new Generator('php', told).files(marked)).toThrow(new Shown(named.php));
    const files = new Generator('python', told).files(marked);
    expect(new Generator('python', { ...told, shapes: false }).files(marked)).toEqual(files);
    for (const language of ['rust', 'typescript'] as const) {
        const plain = new Generator(language).files(marked);
        expect(new Generator(language, told).files(marked)).toEqual(plain);
    }
    const shown = new Shown(['A', 'B']);
    expect(shown).toMatchObject({ name: 'Shown', kind: 'shown', types: ['A', 'B'] });
    expect(shown.message).toBe('`A`, `B` would print a secret as a shape');
    for (const language of LANGUAGES) {
        expect(new Generator(language).files(marked).length).toBeGreaterThan(2);
    }
});

test('a copy of a shape to print holds no secret, at any depth, and all that is none', () => {
    const said = python(
        filesOf('python/secret-shapes-told'),
        `
r = "[REDACTED]"
value = {"name": "${SEEN}", "bare": x, "nullable": x, "list": [x, x], "map": {"a": x}, "tuple": ["${SEEN}", x],
    "deep": {"a": [[x], []]}, "object": {"a": x, "b": "${SEEN}"}, "union": {"kind": "a", "key": x},
    "option": {"key": x}, "named": [x]}
before = json.dumps(value)
copy = g._redacted("Depths", value)
print(copy)
assert json.dumps(value) == before
assert copy == {"name": "${SEEN}", "bare": r, "nullable": r, "list": [r, r], "map": {"a": r}, "tuple": ["${SEEN}", r],
    "deep": {"a": [[r], []]}, "object": {"a": r, "b": "${SEEN}"}, "union": {"kind": "a", "key": r},
    "option": {"key": r}, "named": [r]}, copy
assert g._redacted("Depths", {"name": "a", "list": (x,), "union": {"kind": "b"}}) == {
    "name": "a", "list": [r], "union": {"kind": "b"}}
# What is no value of a field's type is in its place, and nothing of it is printed.
for field in ${JSON.stringify(DEPTHS)}:
    for wrong in [x, [x], [[x, x]], (x,), {x}, x.encode(), {"key": x}, {"key": [x]}]:
        # A member that no type names is copied as it is, and so is the item of a tuple that is none.
        if (field, type(wrong)) in [("tuple", list), ("tuple", tuple), ("object", dict)]:
            continue
        print(field, g._redacted("Depths", {field: wrong}))
# Each shape says what not to print, one that holds no secret nothing.
assert 'print \`_redacted("Held", value)\` of it, or leave out \`a\`.' in g.Held.__doc__, g.Held.__doc__
assert "secret" not in (g.DepthsUnionB.__doc__ or "")
print("done")
`,
    );
    expect(said).toContain('done');
    expect(said).not.toContain(HIDDEN);
});

test('the paths of a secret are followed through names, unions and types that hold themselves', () => {
    const said = python(
        filesOf('python/secret-paths'),
        `
r, odd = "[REDACTED]", "api/key*~?!#=@"
login = {"user": x, "pass": x}
node = {"name": "a", "key": x, "next": {"key": x, "all": [{"name": "b", "key": x}]}}
account = {"name": "a", odd: x, "tokens": [x], "pair": ["a", x], "auth": {"kind": "basic", "pass": x, "note": "n"},
    "key": {"one": x}, "either": x, "map": {"a": [x]}, "login": login, "node": node, "tree": [[{"leaf": x}], []],
    "plain": {"kind": "x", "a": "a"}, "rest": {"x": "a", "y": x}}
hidden = {"name": "a", odd: r, "tokens": [r], "pair": ["a", r], "auth": {"kind": "basic", "pass": r, "note": "n"},
    "key": {"one": r}, "either": r, "map": {"a": [r]}, "login": r,
    "node": {"name": "a", "key": r, "next": {"key": r, "all": [{"name": "b", "key": r}]}},
    "tree": [[{"leaf": r}], []], "plain": {"kind": "x", "a": "a"}, "rest": {"x": "a", "y": r}}
copy = g._redacted("Account", account)
print(copy)
assert copy == hidden, copy
for shape, value, wanted in [
    ("Auth", {"kind": "key", "id": x, "of": account}, {"kind": "key", "id": r, "of": hidden}),
    ("AuthKey", {"kind": "key", "id": x, "of": account}, {"kind": "key", "id": r, "of": hidden}),
    ("Auth", {"kind": "a!b", "any": x}, {"kind": "a!b", "any": r}),
    ("Auth", {"kind": "none"}, {"kind": "none"}),
    # A tag the union does not have, one that is no string, and none at all.
    ("Auth", {"kind": "new", "any": x}, r),
    ("Auth", {"kind": [x]}, r),
    ("Auth", {"pass": x}, r),
    ("Auth", x, r),
    ("Auth", None, None),
    ("Token", x, r),
    ("Plain", {"kind": "x", "a": "a"}, {"kind": "x", "a": "a"}),
    ("Node", {"next": None}, {"next": None}),
]:
    copy = g._redacted(shape, value)
    print(shape, copy)
    assert copy == wanted, (shape, copy)
deep = {"key": x}
for _ in range(100):
    deep = {"key": x, "next": deep, "all": [deep]} if _ < 5 else {"key": x, "next": deep}
print(g._redacted("Node", deep))
# The table has every type, and none writes in it.
assert {name for name in vars(g) if name[0].isupper()} == set(g._HIDDEN)
assert "/auth/@Auth" in g._HIDDEN["Account"] and g._HIDDEN["Plain"] == frozenset()
for refused, attempt in [
    (TypeError, lambda: g._HIDDEN.__setitem__("Plain", frozenset())),
    (KeyError, lambda: g._redacted("plain", x)),
]:
    try:
        attempt()
    except (refused, AttributeError) as error:
        print(error)
    else:
        raise AssertionError(refused)
print("done")
`,
    );
    expect(said).toContain('done');
    expect(said).not.toContain(HIDDEN);
    const open = python(
        filesOf('python/secret-paths-open'),
        `
r = "[REDACTED]"
for shape, value, wanted in [
    ("Key", {"one": x}, {"one": r}),
    ("Key", {"new": x}, {"new": r}),
    ("KeyUnrecognised", {"new": x}, r),
    ("Plain", {"kind": "x", "a": "a"}, {"kind": "x", "a": "a"}),
    ("Plain", {"kind": "new", "a": x}, r),
]:
    copy = g._redacted(shape, value)
    print(copy)
    assert copy == wanted, (shape, copy)
print("done")
`,
    );
    expect(open).toContain('done');
    expect(open).not.toContain(HIDDEN);
    const many = python(
        filesOf('python/secret-paths-many'),
        `
print(g._redacted("All", {"few": {"f63": x}, "many": {"f64": x}, "short": {"a" * 255: x}, "long": {"a" * 256: x}}))
`,
    );
    expect(many.match(/\[REDACTED\]/gu)).toHaveLength(4);
    expect(many).not.toContain(HIDDEN);
});

test('a default is none of a type that names itself, or of a set of another word', () => {
    const own = {
        name: 'A',
        stem: 'a',
        doc: undefined,
        body: { kind: 'alias' as const, type: { kind: 'any' as const } } as Parameters<
            typeof namesItself
        >[0]['body'],
    };
    own.body = { kind: 'alias', type: { kind: 'list', item: { kind: 'item', item: own } } };
    const field = {
        json: 'a',
        name: 'a',
        type: { kind: 'item' as const, item: own },
        required: false,
        doc: undefined,
        preset: { kind: 'empty_list' as const },
    };
    expect(given(field)).toBeUndefined();
    expect(given({ ...field, type: { kind: 'list', item: { kind: 'any' } } })).toEqual({
        kind: 'list',
    });
    // One that must be there is never what its default says.
    expect(given({ ...field, required: true, type: { kind: 'list', item: { kind: 'any' } } })).toBe(
        undefined,
    );
});
