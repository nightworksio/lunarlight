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
        _Secret: new (value: unknown) => { expose(): unknown };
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
    const shown = new Shown(['A', 'B']);
    expect(shown).toMatchObject({ name: 'Shown', kind: 'shown', types: ['A', 'B'] });
    expect(shown.message).toBe('`A`, `B` would print a secret as a shape');
    for (const language of LANGUAGES) {
        expect(new Generator(language).files(marked).length).toBeGreaterThan(2);
    }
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
