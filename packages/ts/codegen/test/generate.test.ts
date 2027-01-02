import { spawnSync } from 'node:child_process';

import {
    Limits as SchemaLimits,
    type Model,
    Schema,
    type Type,
} from '@nightworksio/lunarlight-schema';
import ts from 'typescript';
import { describe, expect, test } from 'vitest';

import { quick } from '../../tools/quick.ts';
import type { Fields } from '../../tools/vectors.ts';
import { kinds } from '../src/generate/open.ts';
import {
    type Body,
    type Fields as Struct,
    type Item,
    keyed,
    Members,
    Plan,
    type Planned,
} from '../src/generate/plan.ts';
import { warned } from '../src/generate/rust.ts';
import { typescriptFiles } from '../src/generate/typescript.ts';
import {
    Collided,
    type File,
    GENERATED,
    Generator,
    type Language,
    LANGUAGES,
    names,
    type Options,
    type Shown,
    Unread,
    Unwritten,
} from '../src/index.ts';
import { answer } from './answer.ts';
import { cases } from './cases.ts';

/** A schema that holds every shape and type a model has, and names that clash with kept ones. */
const EVERY = JSON.stringify({
    $defs: {
        Pet: {
            description: 'A pet.\nIt says */ and """ and ?>.',
            type: 'object',
            properties: {
                name: { type: 'string', description: 'What it is called.' },
                tag: { type: ['string', 'null'] },
                age: { type: 'integer' },
                nickname: { type: ['string', 'null'] },
                kind: { enum: ['cat', 'dog', 'big cat'] },
                mood: { enum: ['calm', null] },
                score: { enum: [1, 2.5, 'x', true, null] },
                type: { type: 'string' },
                int: { type: 'integer' },
                'x-y': { type: 'boolean' },
                owner: {
                    type: 'object',
                    properties: { id: { type: 'string' } },
                    required: ['id'],
                    additionalProperties: false,
                },
                toys: { type: 'array', items: { $ref: '#/$defs/Toy' } },
                labels: { type: 'object', additionalProperties: { type: 'string' } },
                place: { type: 'array', prefixItems: [{ type: 'number' }, { type: 'number' }] },
                friend: { $ref: '#/$defs/Pet' },
                anything: {},
            },
            required: ['name', 'tag', 'kind'],
            additionalProperties: false,
        },
        Toy: {
            oneOf: [
                {
                    type: 'object',
                    properties: { kind: { const: 'ball' }, size: { type: 'number' } },
                    required: ['kind'],
                },
                {
                    type: 'object',
                    description: 'A stick.',
                    properties: { kind: { const: 'stick' } },
                    required: ['kind'],
                    additionalProperties: { type: 'integer' },
                },
            ],
        },
        Id: { oneOf: [{ type: 'string' }, { type: 'integer' }, { $ref: '#/$defs/Pet' }] },
        Tree: { type: 'array', items: { $ref: '#/$defs/Tree' } },
        Mod: { type: 'object', properties: {}, additionalProperties: false },
        Index: { type: 'string' },
        List: { type: 'object', properties: { unset: { type: 'integer' } } },
        Unset: { type: 'integer' },
    },
    type: 'object',
    properties: { pets: { type: 'array', items: { $ref: '#/$defs/Pet' } } },
});

/** What a process said, or `undefined` where it read `text` and exited with nothing to say. */
function refusal(command: string, args: readonly string[], text: string): string | undefined {
    const run = spawnSync(command, args, { input: text, encoding: 'utf8' });
    if (run.error !== undefined) {
        throw run.error;
    }
    return run.status === 0 ? undefined : `${run.stdout}${run.stderr}`;
}

/**
 * The own grammar of each language types are written in, as its compiler or interpreter reads a file.
 * Rust's is syn's, in the crate's tests, which read the same vectors.
 */
const GRAMMARS: Readonly<
    Record<Exclude<(typeof GENERATED)[number], 'rust'>, (file: File) => string | undefined>
> = {
    typescript: (file) => {
        const { diagnostics = [] } = ts.transpileModule(file.text, {
            fileName: file.path,
            reportDiagnostics: true,
            compilerOptions: { target: ts.ScriptTarget.ESNext, module: ts.ModuleKind.ESNext },
        });
        const said = diagnostics.map((one) =>
            ts.flattenDiagnosticMessageText(one.messageText, '\n'),
        );
        return said.length === 0 ? undefined : said.join('\n');
    },
    php: (file) => refusal('php', ['-l'], file.text),
    python: (file) =>
        refusal('python3', ['-I', '-c', 'import ast, sys; ast.parse(sys.stdin.read())'], file.text),
};

function model(text: string): Model {
    return Schema.read(text).model();
}

function files(language: Language, text: string, options: Options = {}): File[] {
    return new Generator(language, { numbered: true, ...options }).files(model(text));
}

function find(all: readonly File[], path: string): string {
    const file = all.find((one) => one.path === path);
    if (file === undefined) {
        throw new Error(`no file ${path} among ${all.map((one) => one.path).join(', ')}`);
    }
    return file.text;
}

/** The files a vector's `input` answers, and none where it is refused. */
function written(input: Fields): File[] {
    try {
        return (answer({ ...input, collisions: false }) as { files: File[] }).files;
    } catch (error) {
        expect((error as Collided | Shown).kind).toMatch(/^(?:collided|shown)$/u);
        return [];
    }
}

/** What TypeScript says of a program of `texts`, by their names, read under its strictest rules. */
function diagnosed(texts: Readonly<Record<string, string>>): string[] {
    const options: ts.CompilerOptions = {
        strict: true,
        exactOptionalPropertyTypes: true,
        erasableSyntaxOnly: true,
        isolatedModules: true,
        noEmit: true,
        target: ts.ScriptTarget.ES2022,
        module: ts.ModuleKind.NodeNext,
    };
    const host = ts.createCompilerHost(options);
    const held = new Map(Object.entries(texts).map(([name, text]) => [`/types/${name}`, text]));
    const own = {
        // The compiler looks in no directory it is not told of.
        directoryExists: () => true,
        fileExists: (name: string) => held.has(name) || host.fileExists(name),
        readFile: (name: string) => held.get(name) ?? host.readFile(name),
        getSourceFile: (name: string, version: ts.ScriptTarget) => {
            const text = held.get(name);
            return text === undefined
                ? host.getSourceFile(name, version)
                : ts.createSourceFile(name, text, version);
        },
    };
    const program = ts.createProgram([...held.keys()], options, { ...host, ...own });
    return ts
        .getPreEmitDiagnostics(program)
        .map(({ messageText }) => ts.flattenDiagnosticMessageText(messageText, ' '));
}

test('a comparison narrows an open type to what it names, or to what it does not', () => {
    const [vector] = cases().filter(({ path }) => path.endsWith('generate/typescript/open.json'));
    const types = written(vector?.input ?? {}).map(({ path, text }) => [path, text] as const);
    const use = `
import type { Colour, Reach, Shape, ShapeCircle, ShapeGroup, _Unrecognised } from './index.js';
type Same<A, B> =
    (<T>() => T extends A ? 1 : 2) extends <T>() => T extends B ? 1 : 2 ? true : false;
const is = <T extends true>(): T | undefined => undefined;
export function shape(one: Shape): string {
    if (one.kind === 'circle') {
        is<Same<typeof one, ShapeCircle>>();
        return String(one.radius);
    }
    if (one.kind === 'group') {
        is<Same<typeof one, ShapeGroup>>();
        return 'group';
    }
    const kind: _Unrecognised = one.kind;
    return kind + String(one['side']);
}
export function colour(one: Colour): string {
    if (one === 'red' || one === 'green') {
        is<Same<typeof one, 'red' | 'green'>>();
        return one;
    }
    const other: _Unrecognised = one;
    return other;
}
export function reach(one: Reach): boolean {
    return typeof one === 'string' && one === 'all';
}
// @ts-expect-error a string the set does not name is not written by mistake
export const written: Colour = 'blue';
// @ts-expect-error nor compared with
export const compared = (one: Colour): boolean => one === 'blue';
`;
    expect(types.length).toBeGreaterThan(10);
    expect(diagnosed({ ...Object.fromEntries(types), 'use.ts': use })).toEqual([]);
});

test.each(['secret', 'secret-open', 'secret-tag', 'defaults'])('the compiler takes %s', (name) => {
    const [vector] = cases().filter(({ path }) =>
        path.endsWith(`generate/typescript/${name}.json`),
    );
    const types = written(vector?.input ?? {}).map(({ path, text }) => [path, text] as const);
    const use =
        name === 'secret'
            ? `
import { _Secret, type Account } from './index.js';
export const account: Account = { name: 'a', 'api-key': new _Secret('b'), list: [new _Secret('c')] };
export const said: string = account['api-key'].expose();
// @ts-expect-error a secret is no string until it is asked for
export const plain: string = account['api-key'];
`
            : 'export {};';
    expect(types.length).toBeGreaterThan(1);
    expect(diagnosed({ ...Object.fromEntries(types), 'use.ts': use })).toEqual([]);
});

test.each(['rust', 'typescript'] as const)('%s has no shapes of its own', (language) => {
    // A name phpstan keeps for itself is kept clear of it only in a shape.
    const kept = JSON.stringify({ $defs: { Number: { type: 'string' } } });
    for (const schema of [EVERY, kept]) {
        const plain = new Generator(language, { numbered: true }).files(model(schema));
        const shapes = new Generator(language, { numbered: true, shapes: true });
        expect(shapes.files(model(schema))).toEqual(plain);
    }
});

describe.each(['typescript', 'php', 'python'] as const)('every file %s writes', (language) => {
    test('is read back by its grammar', () => {
        const kept = new Generator(language, { namespace: 'acme\\pet store', numbered: true }).kept(
            model(EVERY),
            GRAMMARS[language],
        );
        expect(kept.length).toBeGreaterThan(5);
    });

    test('of each vector is read back by its grammar', () => {
        const generated = cases().filter(
            (vector) =>
                vector.input['kind'] === 'generate' && vector.input['language'] === language,
        );
        expect(generated.length).toBeGreaterThanOrEqual(3);
        for (const vector of generated) {
            for (const file of written(vector.input)) {
                expect(GRAMMARS[language](file), `${vector.path}: ${file.path}`).toBeUndefined();
            }
        }
    });
});

test.each(GENERATED)('the files %s writes are in the order of their paths', (language) => {
    const paths = files(language, EVERY).map((file) => file.path);
    expect(paths).toEqual([...paths].sort((one, other) => (one < other ? -1 : 1)));
});

test('a language no types are written in is refused, whatever the schema holds', () => {
    const alike = '{"$defs": {"a-b": {}, "a_b": {}}}';
    const unwritten = LANGUAGES.filter((one) => !(GENERATED as readonly Language[]).includes(one));
    expect(unwritten).toEqual(['go', 'java', 'swift']);
    for (const language of unwritten) {
        const generator = new Generator(language);
        expect(() => generator.files(model(alike))).toThrow(new Unwritten(language));
        expect(() => generator.kept(model(alike), () => undefined)).toThrow(Unwritten);
        const refused = new Unwritten(language);
        expect(refused).toMatchObject({ name: 'Unwritten', kind: 'unwritten', language });
        expect(refused.message).toBe(`no types are written in ${language}`);
    }
});

test('a type and a field have a name in every language', () => {
    const named = model(
        '{"$defs": {"pet owner": {"type": "object"}, "string": {"type": "object"}}}',
    );
    const cased: Readonly<Record<string, readonly string[]>> = {
        go: ['String', 'UserId', 'UserId2'],
        java: ['String', 'userId', 'userId2'],
        swift: ['String', 'userId', 'userId2'],
        php: ['String_', 'userId', 'userId2'],
        python: ['String', 'user_id', 'user_id_2'],
    };
    for (const language of ['go', 'java', 'swift', 'php', 'python'] as const) {
        const fields = Members.fields(language);
        expect([...names(named, language).values()][1], language).toBe(cased[language]?.[0]);
        expect([fields.take('user-id').name, fields.take('user id').name], language).toEqual(
            cased[language]?.slice(1),
        );
    }
});

test('a type has a file in every language, named as its files are', () => {
    const named = model('{"$defs": {"pet owner": {"type": "object"}}}');
    const stem = (language: Language) => Plan.of(named, language, undefined).items[0]?.stem;
    expect(Object.fromEntries(LANGUAGES.map((language) => [language, stem(language)]))).toEqual({
        rust: 'pet_owner',
        typescript: 'pet-owner',
        python: 'pet_owner',
        go: 'pet_owner',
        php: 'PetOwner',
        java: 'PetOwner',
        swift: 'PetOwner',
    });
});

test('two names written alike are refused, each two with the type they are in', () => {
    const schema = `{"$defs": {
        "A": {"type": "object", "properties": {"b-c": {}, "b_c": {}}}, "Mod": {}, "a": {}
    }}`;
    expect(() => new Generator('rust').files(model(schema))).toThrow(
        new Collided([
            { name: 'Mod', within: undefined, first: undefined, second: 'Mod' },
            { name: 'A', within: undefined, first: 'A', second: 'a' },
            { name: 'b_c', within: 'A', first: 'b-c', second: 'b_c' },
        ]),
    );
    const collided = new Collided([
        { name: 'Mod', within: undefined, first: undefined, second: 'Mod' },
        { name: 'A', within: undefined, first: 'A', second: 'a' },
        { name: 'b_c', within: 'A', first: 'b-c', second: 'b_c' },
    ]);
    expect(collided).toMatchObject({ name: 'Collided', kind: 'collided' });
    expect(collided.message).toBe(
        '`Mod`, which names `Mod`, is written to a file the generator keeps; `A` names both `A` and `a`; ' +
            'in `A`, `b_c` names both `b-c` and `b_c`',
    );
    expect(() => new Generator('php', { numbered: false }).kept(model(schema), () => 'no')).toThrow(
        Collided,
    );
});

test('a file its grammar does not read is never kept', () => {
    const generator = new Generator('python', { numbered: true });
    const refused = (() => {
        try {
            generator.kept(model(EVERY), (file) => (file.path === 'pet.py' ? 'no' : undefined));
        } catch (error) {
            return error;
        }
        return undefined;
    })();
    expect(refused).toBeInstanceOf(Unread);
    expect(refused).toMatchObject({ name: 'Unread', path: 'pet.py', reason: 'no' });
    expect(String(refused)).toContain('pet.py is not read back: no');
});

test('a name the generator keeps for a file is never a type’s', () => {
    const rust = files('rust', EVERY);
    expect(find(rust, 'mod.rs')).toContain('mod mod2;\n');
    expect(find(rust, 'mod2.rs')).toContain('pub struct Mod2 {}');
    const typescript = files('typescript', EVERY);
    expect(find(typescript, 'index2.ts')).toContain('export type Index2 = string;');
    expect(find(typescript, 'index.ts')).toContain('export type { Index2 } from "./index2.js";');
});

test('a type named as a reserved word is kept clear of it', () => {
    const php = files('php', EVERY);
    expect(find(php, 'List_.php')).toContain('final readonly class List_\n');
    expect(find(php, 'List_.php')).toContain('        public int|_Unset $unset = _Unset::Unset,\n');
    expect(php.map((file) => file.path)).not.toContain('Unset_.php');
});

test('each kind of JSON value a type may be is a bit of its own, and null is none', () => {
    const each: [Planned, number][] = [
        [{ kind: 'null' }, 0],
        [{ kind: 'boolean' }, 1],
        [{ kind: 'number' }, 2],
        [{ kind: 'string' }, 4],
        [{ kind: 'list', item: { kind: 'any' } }, 8],
        [{ kind: 'map', value: { kind: 'any' } }, 16],
        [{ kind: 'any' }, 31],
    ];
    for (const [planned, bits] of each) {
        expect(kinds(planned), planned.kind).toBe(bits);
    }
});

test('only options in place that are each an object of one member are known by it', () => {
    const object = (fields: [string, boolean][], rest: 'closed' | 'open' | 'typed'): Type => ({
        kind: 'inline',
        shape: {
            kind: 'struct',
            fields: fields.map(([name, required]) => ({
                name,
                type: { kind: 'string', format: undefined },
                required,
                doc: undefined,
            })),
            rest: rest === 'typed' ? { kind: 'typed', type: { kind: 'any' } } : { kind: rest },
        },
    });
    const named: Type = { kind: 'named', name: 'Note' };
    const one = object([['a', true]], 'closed');
    const other = object([['b', true]], 'open');
    expect(keyed([named, one, other])).toEqual([undefined, 'a', 'b']);
    // Each but the last is refused for itself, so none has a member named as the one beside it.
    const refused: Type[] = [
        object([['c', false]], 'closed'),
        object(
            [
                ['c', true],
                ['d', true],
            ],
            'closed',
        ),
        object([['c', true]], 'typed'),
        { kind: 'inline', shape: { kind: 'alias', type: { kind: 'any' } } },
        { kind: 'nullable', inner: other },
        one,
    ];
    for (const option of refused) {
        expect(keyed([one, option])).toBeUndefined();
    }
    // A type that may be null beside one written in place is no option of its own written in place.
    expect(keyed([{ kind: 'nullable', inner: named }, other])).toEqual([undefined, 'b']);
});

test('Rust warns of a name with a `_` between two other characters', () => {
    const each: [string, boolean][] = [
        ['PanelArray_of_Downloader', true],
        ['A__B', true],
        ['Pet', false],
        ['Self_', false],
        ['_Unset', false],
        ['__A__', false],
    ];
    for (const [name, warns] of each) {
        expect(warned(name), name).toBe(warns);
    }
});

test('a type written in place is named by where it is', () => {
    const rust = files('rust', EVERY);
    expect(find(rust, 'pet_owner.rs')).toContain('pub struct PetOwner {');
    expect(find(rust, 'pet_kind.rs')).toContain('pub enum PetKind {');
    expect(find(rust, 'toy_ball.rs')).toContain('pub struct ToyBall {');
    expect(find(rust, 'root.rs')).toContain('pub struct Root {');
    expect(find(files('rust', EVERY, { root: 'pet list' }), 'pet_list.rs')).toContain(
        'pub struct PetList {',
    );
});

test('rust tells a field left out from one that is null, and boxes what holds itself', () => {
    const rust = files('rust', EVERY);
    const pet = find(rust, 'pet.rs');
    expect(pet).toContain(
        '    #[serde(deserialize_with = "::serde::Deserialize::deserialize")]\n' +
            '    pub tag: ::std::option::Option<::std::string::String>,\n',
    );
    expect(pet).toContain(
        '    #[serde(deserialize_with = "super::_some")]\n    pub nickname: ' +
            '::std::option::Option<::std::option::Option<::std::string::String>>,\n',
    );
    expect(pet).toContain('    pub r#type: ::std::option::Option<::std::string::String>,\n');
    expect(pet).toContain('pub friend: ::std::option::Option<::std::boxed::Box<super::Pet>>,');
    expect(find(rust, 'tree.rs')).toContain(
        '#[serde(transparent)]\npub struct Tree(pub ::std::vec::Vec<super::Tree>);',
    );
    expect(find(rust, 'id.rs')).toContain(
        '    String(::std::string::String),\n    Integer(i64),\n    Pet(super::Pet),\n',
    );
    expect(find(rust, 'toy.rs')).toContain('    /// A stick.\n    #[serde(rename = "stick")]\n');
    expect(find(rust, 'mod.rs')).toContain("fn _some<'de, D, T>");
});

test('typescript writes what is left out and what is null', () => {
    const typescript = files('typescript', EVERY);
    const pet = find(typescript, 'pet.ts');
    expect(pet).toContain('  nickname?: string | null;\n');
    expect(pet).toContain('  "x-y"?: boolean;\n');
    expect(pet).toContain('  score?: 1 | 2.5 | "x" | true | null;\n');
    expect(pet).toContain('  labels?: { [key: string]: string };\n');
    expect(pet).not.toContain('import type { Pet }');
    expect(pet).toContain('It says \\*\\/ and """ and ?&gt;.');
    expect(find(typescript, 'toy-stick.ts')).toContain('  [key: string]: number | "stick";\n');
});

test('python keeps its names clear of the generator’s and its built-ins', () => {
    const python = files('python', EVERY);
    const pet = find(python, 'pet.py');
    expect(pet).toContain(
        '    int_: int | _Unset = _dataclasses.field(default=_UNSET, metadata={"json": "int"})\n',
    );
    expect(pet).toContain(
        '    score: _typing.Literal[1, "x", True] | float | None | _Unset = _UNSET\n',
    );
    expect(find(python, 'tree.py')).toContain('type Tree = list[Tree]\n');
});

test('php writes what its own types cannot say for phpstan', () => {
    const php = files('php', EVERY);
    const pet = find(php, 'Pet.php');
    expect(pet).toContain('        public string|_Unset|null $nickname = _Unset::Unset,\n');
    expect(pet).toContain('     * @param list<Toy>|_Unset $toys\n');
    expect(pet).toContain("     * @param 1|float|'x'|true|_Unset|null $score\n");
    expect(pet).toContain('        public mixed $anything = _Unset::Unset,\n');
    expect(find(php, 'ToyStick.php')).toContain('     * @param array<string, int> $rest\n');
    const paths = php.map((file) => file.path);
    expect(paths).not.toContain('Id.php');
    expect(paths).not.toContain('Tree.php');
});

test('a document of definitions alone is its named types', () => {
    const rust = files('rust', JSON.stringify({ $defs: { Note: { type: 'string' } } }));
    expect(rust.map((file) => file.path)).toEqual(['mod.rs', 'note.rs']);
    expect(find(files('rust', '{}'), 'root.rs')).toContain('pub type Root = ::serde_json::Value;');
});

test('a namespace of no words is the default', () => {
    const closed = { type: 'object', properties: {}, additionalProperties: false };
    const php = files('php', JSON.stringify(closed), { namespace: '\\-\\' });
    expect(find(php, 'Root.php')).toContain('namespace Types;\n');
});

test('rust re-exports each type through its own module', () => {
    expect(find(files('rust', EVERY), 'mod.rs')).toContain('pub use self::index::Index;\n');
    const serde = files('rust', JSON.stringify({ $defs: { Serde: { type: 'string' } } }));
    expect(find(serde, 'mod.rs')).toContain('mod serde;\n\npub use self::serde::Serde;\n');
});

test('a type named from a digit is named as a type', () => {
    const schema = JSON.stringify({ $defs: { '2fa': { type: 'string' } } });
    const rust = files('rust', schema);
    expect(rust.map((file) => file.path)).toEqual(['mod.rs', 'type2fa.rs']);
    expect(find(rust, 'mod.rs')).toContain('pub use self::type2fa::Type2fa;\n');
    expect(find(files('python', schema), 'type2fa.py')).toContain('type Type2fa = str\n');
});

test('a description is plain text in every language', () => {
    const schema = JSON.stringify({
        $defs: {
            Pet: {
                type: 'object',
                required: ['name'],
                description: 'A pet.\n\n```\nexit(1);\n```\n\n    exit(2);\n@var int\n>>> exit(3)',
                properties: {
                    name: { type: 'string', description: 'See [`exit`] & <b>{@link a}</b>' },
                },
            },
        },
    });
    const field = 'See \\[\\`exit\\`\\] &amp; &lt;b&gt;{\\@link a}&lt;/b&gt;';
    const rust = find(files('rust', schema), 'pet.rs');
    expect(rust).toContain(
        '/// A pet.\n///\n/// \\`\\`\\`\n/// exit(1);\n/// \\`\\`\\`\n///\n/// exit(2);\n' +
            '/// \\@var int\n/// &gt;&gt;&gt; exit(3)\n',
    );
    expect(rust).toContain(`    /// ${field}\n`);
    const typescript = find(files('typescript', schema), 'pet.ts');
    expect(typescript).toContain(' * \\@var int\n * &gt;&gt;&gt; exit(3)\n */\n');
    expect(typescript).toContain(`  /** ${field} */\n`);
    const php = find(files('php', schema), 'Pet.php');
    expect(php).toContain(' * \\@var int\n * &gt;&gt;&gt; exit(3)\n */\n');
    const python = find(files('python', schema), 'pet.py');
    expect(python).toContain('    \\\\@var int\n    &gt;&gt;&gt; exit(3)\n');
    expect(python).toContain(`    """${field.replaceAll('\\', '\\\\')}"""\n`);
});

test('typescript writes an alias that names itself bare as unknown', () => {
    // A schema refuses an alias that names itself bare as a cycle before it is a model, so the
    // plan TypeScript would be handed is built here.
    const item = (name: string): { name: string; stem: string; doc: undefined; body: Body } => ({
        name,
        stem: name.toLowerCase(),
        doc: undefined,
        body: { kind: 'alias', type: { kind: 'any' } },
    });
    const named = (one: Item): Planned => ({ kind: 'item', item: one });
    const [a, b, c, d] = [item('A'), item('B'), item('C'), item('D')];
    a.body = { kind: 'alias', type: { kind: 'nullable', inner: named(a) } };
    b.body = { kind: 'untagged', options: [named(c), { kind: 'string' }] };
    c.body = { kind: 'untagged', options: [named(b), { kind: 'integer', width: 'i64' }] };
    // An alias of a type that names itself, which reaches no further than that type.
    d.body = { kind: 'alias', type: named(b) };
    const typescript = typescriptFiles(new Plan([a, b, c, d]));
    expect(find(typescript, 'd.ts').endsWith('export type D = B;\n')).toBe(true);
    expect(find(typescript, 'a.ts').endsWith('export type A = unknown;\n')).toBe(true);
    expect(find(typescript, 'b.ts').endsWith('export type B = unknown;\n')).toBe(true);
    expect(find(typescript, 'b.ts')).not.toContain('import');
    const tree = files(
        'typescript',
        JSON.stringify({ $defs: { Tree: { type: 'array', items: { $ref: '#/$defs/Tree' } } } }),
    );
    expect(find(tree, 'tree.ts').endsWith('export type Tree = Tree[];\n')).toBe(true);
});

test('typescript writes a struct of no field as its index, or as nothing', () => {
    // A schema's object of a typed rest alone is a map before it is a model, so the plan is built
    // here.
    const struct = (name: string, rest: Struct['rest']): Item => ({
        name,
        stem: name.toLowerCase(),
        doc: undefined,
        body: { kind: 'struct', fields: { fields: [], rest } },
    });
    const typescript = typescriptFiles(
        new Plan([
            struct('Bag', { kind: 'typed', name: 'rest', type: { kind: 'string' } }),
            struct('Closed', { kind: 'closed' }),
            struct('Open', { kind: 'open' }),
        ]),
    );
    expect(find(typescript, 'bag.ts')).toContain(
        'export interface Bag {\n  [key: string]: string;\n}\n',
    );
    expect(find(typescript, 'closed.ts')).toContain('export interface Closed {}\n');
    expect(find(typescript, 'open.ts')).toContain('export interface Open {}\n');
});

test('null, a false constant, a word written twice and a list of a union are written in each language', () => {
    const rare = JSON.stringify({
        $defs: {
            Nothing: { type: 'null' },
            No: { const: false },
            Twice: { enum: ['a', 'a', 'b'] },
            Mixed: { type: 'array', items: { type: ['string', 'integer'] } },
            Holder: {
                type: 'object',
                properties: { n: { type: 'null' }, w: { enum: ['x', 'y'] }, any: {} },
                required: ['n'],
            },
        },
    });
    const typescript = files('typescript', rare);
    expect(find(typescript, 'nothing.ts')).toContain('export type Nothing = null;\n');
    expect(find(typescript, 'no.ts')).toContain('export type No = false;\n');
    expect(find(typescript, 'twice.ts')).toContain('export type Twice = "a" | "b";\n');
    expect(find(typescript, 'mixed-item.ts')).toContain(
        'export type MixedItem = string | number;\n',
    );
    expect(find(typescript, 'holder.ts')).toContain(
        '  n: null;\n  w?: HolderW;\n  any?: unknown;\n',
    );
    const php = files('php', rare);
    expect(find(php, 'Twice.php')).toContain("    case A = 'a';\n    case B = 'b';\n}\n");
    expect(find(php, 'Holder.php')).toContain('        public null $n,\n');
    const python = files('python', rare);
    expect(find(python, 'nothing.py')).toContain('type Nothing = None\n');
    expect(find(python, 'no.py')).toContain('type No = _typing.Literal[False]\n');
    expect(find(python, 'holder.py')).toContain('    n: None\n');
    const rust = files('rust', rare);
    expect(find(rust, 'nothing.rs')).toContain('pub type Nothing = ();\n');
    expect(find(rust, 'holder.rs')).toContain('    pub n: (),\n');
});

test('php keeps a field’s JSON name where it is named apart', () => {
    const php = files('php', EVERY);
    expect(find(php, 'Pet.php')).toContain(
        "        #[_Json('x-y')]\n        public bool|_Unset $xY = _Unset::Unset,\n",
    );
    expect(find(php, 'Pet.php')).not.toContain("#[_Json('type')]");
    expect(find(php, '_Json.php')).toContain(
        '#[\\Attribute(\\Attribute::TARGET_PARAMETER | \\Attribute::TARGET_PROPERTY)]\n' +
            'final readonly class _Json\n{\n    public function __construct(\n' +
            '        public string $name,\n    ) {\n    }\n}\n',
    );
    const plain = files('php', JSON.stringify({ type: 'object', properties: { name: {} } }));
    expect(plain.map((file) => file.path)).not.toContain('_Json.php');
});

test('rust names a variant of an untagged union by what it holds', () => {
    const union = {
        oneOf: [{}, { enum: [1, 2] }, { type: ['boolean', 'null'] }, { allOf: [{ type: 'null' }] }],
    };
    expect(find(files('rust', JSON.stringify(union)), 'root.rs')).toContain(
        'pub enum Root {\n    Value(::serde_json::Value),\n    Value2(::serde_json::Value),\n' +
            '    Boolean(::std::option::Option<bool>),\n    Null,\n}\n',
    );
});

test('an alias is told from one that names itself, however many ways reach a type', () => {
    const lists = {
        $defs: {
            A: { $ref: '#/$defs/B' },
            B: { type: 'array', items: { $ref: '#/$defs/C' } },
            C: { type: 'array', items: { $ref: '#/$defs/B' } },
        },
    };
    const rust = files('rust', JSON.stringify(lists));
    expect(find(rust, 'a.rs')).toContain('\npub type A = super::B;\n');
    expect(find(rust, 'b.rs')).toContain(
        '#[serde(transparent)]\npub struct B(pub ::std::vec::Vec<super::C>);\n',
    );
    const pair = {
        $defs: {
            A: { prefixItems: [{ $ref: '#/$defs/B' }, { $ref: '#/$defs/C' }] },
            B: { $ref: '#/$defs/D' },
            C: { $ref: '#/$defs/D' },
            D: { type: 'string' },
        },
    };
    expect(find(files('rust', JSON.stringify(pair)), 'a.rs')).toContain(
        '\npub type A = (super::B, super::C);\n',
    );
    const unions = {
        $defs: {
            A: { oneOf: [{ $ref: '#/$defs/B' }, { $ref: '#/$defs/C' }] },
            B: { oneOf: [{ $ref: '#/$defs/D' }, { type: 'string' }] },
            C: { oneOf: [{ $ref: '#/$defs/D' }, { type: 'integer' }] },
            D: { type: 'boolean' },
        },
    };
    expect(find(files('typescript', JSON.stringify(unions)), 'a.ts')).toContain(
        '\nexport type A = B | C;\n',
    );
});

test('rust boxes a union that holds by value what holds it', () => {
    const tree = {
        $defs: {
            Node: {
                type: 'object',
                properties: { shape: { $ref: '#/$defs/Shape' } },
                required: ['shape'],
            },
            Shape: {
                oneOf: [
                    { type: 'object', properties: { kind: { const: 'leaf' } }, required: ['kind'] },
                    {
                        type: 'object',
                        properties: { kind: { const: 'branch' }, node: { $ref: '#/$defs/Node' } },
                        required: ['kind', 'node'],
                    },
                ],
            },
        },
    };
    expect(find(files('rust', JSON.stringify(tree)), 'node.rs')).toContain(
        '    pub shape: ::std::boxed::Box<super::Shape>,\n',
    );
});

test('a list of what may be null, and members beside fields of any value, are written whole', () => {
    const schema = JSON.stringify({
        type: 'object',
        properties: { tags: { type: 'array', items: { type: ['string', 'null'] } }, a: {} },
        required: ['tags'],
        additionalProperties: { type: 'string' },
    });
    expect(find(files('rust', schema), 'root.rs')).toContain(
        '    pub tags: ::std::vec::Vec<::std::option::Option<::std::string::String>>,\n',
    );
    expect(find(files('typescript', schema), 'root.ts')).toContain(
        '  tags: (string | null)[];\n  a?: unknown;\n  [key: string]: unknown;\n',
    );
});

test('a tag named apart from its field, a doc with no members and a set of no literal', () => {
    const schema = JSON.stringify({
        $defs: {
            Id: { type: 'string', description: 'An id.' },
            Empty: {
                type: 'object',
                description: 'Nothing.',
                properties: {},
                additionalProperties: false,
            },
            Shape: {
                oneOf: [
                    {
                        type: 'object',
                        properties: {
                            Kind: { const: 'a' },
                            size: { enum: [1.5, null] },
                            flag: { enum: [false, 'x'] },
                        },
                        required: ['Kind'],
                    },
                    { type: 'object', properties: { Kind: { const: 'b' } }, required: ['Kind'] },
                ],
            },
        },
    });
    const python = files('python', schema);
    expect(find(python, 'id.py')).toContain('\ntype Id = str\n"""An id."""\n');
    expect(find(python, 'empty.py').endsWith('class Empty:\n    """Nothing."""\n')).toBe(true);
    expect(find(python, 'shape_a.py')).toContain(
        '    kind: _typing.Literal["a"] = _dataclasses.field(default="a", metadata={"json": "Kind"})\n' +
            '    size: float | None | _Unset = _UNSET\n',
    );
    const php = find(files('php', schema), 'ShapeA.php');
    expect(php).toContain("     * @param false|'x'|_Unset $flag\n");
    expect(php).toContain("        #[_Json('Kind')]\n        public string $kind = 'a',\n");
});

test('a name taken twice over takes the next number, and a text of no word its fallback', () => {
    const roots = JSON.stringify({
        $defs: { Root: { type: 'string' }, Root2: { type: 'string' } },
        type: 'string',
    });
    expect(files('rust', roots).map((file) => file.path)).toEqual([
        'mod.rs',
        'root.rs',
        'root2.rs',
        'root3.rs',
    ]);
    const words = JSON.stringify({
        type: 'object',
        properties: { '-': { type: 'string' }, w: { enum: ['', '+'] } },
    });
    const rust = files('rust', words);
    expect(find(rust, 'root.rs')).toContain('    #[serde(rename = "-")]\n');
    expect(find(rust, 'root.rs')).toContain('    pub field: ::std::option::Option<');
    expect(find(rust, 'root_w.rs')).toContain(
        '    #[serde(rename = "")]\n    Value,\n    #[serde(rename = "+")]\n    Value2,\n',
    );
});

test('names that differ in case alone are two names where the language reads two', () => {
    const cased = JSON.stringify({
        $defs: {
            Owner: {
                type: 'object',
                properties: { userId: { type: 'string' }, userid: { type: 'string' } },
            },
            Mode: { enum: ['userId', 'userid'] },
        },
    });
    // A variant of Rust and a variable or a case of PHP are read by every byte: neither is
    // numbered, and nothing collided where none may be.
    expect(find(files('rust', cased), 'mode.rs')).toContain(
        '    #[serde(rename = "userId")]\n    UserId,\n    #[serde(rename = "userid")]\n    Userid,\n}\n',
    );
    const php = files('php', cased);
    expect(find(php, 'Owner.php')).toContain(
        '        public string|_Unset $userId = _Unset::Unset,\n' +
            '        public string|_Unset $userid = _Unset::Unset,\n',
    );
    expect(find(php, 'Mode.php')).toContain(
        "    case UserId = 'userId';\n    case Userid = 'userid';\n",
    );
    for (const language of GENERATED) {
        expect(() => new Generator(language).files(model(cased)), language).not.toThrow();
    }
});

test('names that differ in case alone are one name of a type in PHP', () => {
    const types = new Members('php', 'type');
    expect(types.takeCased('userId', 'pascal')).toEqual({ name: 'UserId', wanted: undefined });
    expect(types.takeCased('userid', 'pascal')).toEqual({
        name: 'Userid2',
        wanted: ['Userid', 'userId'],
    });
    const exact = new Members('rust', 'type');
    expect(exact.takeCased('userId', 'pascal').name).toBe('UserId');
    expect(exact.takeCased('userid', 'pascal')).toEqual({ name: 'Userid', wanted: undefined });
    const cases = new Members('php', 'member');
    expect(cases.takeCased('userId', 'pascal').name).toBe('UserId');
    expect(cases.takeCased('userid', 'pascal')).toEqual({ name: 'Userid', wanted: undefined });
});

test('a set of null alone is written as its value', () => {
    const schema = JSON.stringify({ const: null });
    expect(find(files('rust', schema), 'root.rs')).toContain(
        'pub type Root = ::serde_json::Value;\n',
    );
    expect(find(files('typescript', schema), 'root.ts')).toContain('export type Root = null;\n');
    expect(find(files('python', schema), 'root.py')).toContain('\ntype Root = None\n');
});

test('a field of PHP is named as the parameter that is promoted to it', () => {
    // `$this` is no parameter, and `$class` is one, though no constant of a class may be named
    // `class`.
    const schema = JSON.stringify({
        type: 'object',
        required: ['this', 'class'],
        properties: { this: { type: 'string' }, class: { type: 'string' } },
    });
    const root = find(files('php', schema), 'Root.php');
    expect(root).toContain('public string $this_,');
    expect(root).toContain('public string $class,');
});

test('a name of millions of characters is read without running out of stack', () => {
    const name = '\u4e00'.repeat(quick(5_000_000, 100_000));
    const text = JSON.stringify({ $defs: { [`${name}a`]: {} } });
    const limits = new SchemaLimits().bytes(100_000_000);
    const read = Schema.readAll('', [['', text]], limits).model();
    expect([...names(read, 'php').values()]).toEqual(['A']);
});
