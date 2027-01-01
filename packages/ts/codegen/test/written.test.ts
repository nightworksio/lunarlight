// What each language writes of each kind of type, line for line, as the Rust crate writes it.

import { type Constant, Schema } from '@nightworksio/lunarlight-schema';
import { expect, test } from 'vitest';

import { given } from '../src/generate/preset.ts';
import { keys } from '../src/generate/open.ts';
import type { Item, Planned } from '../src/generate/plan.ts';
import { Generator, inert, type Language } from '../src/index.ts';
import { described, documented, HOSTILE, INFOS } from './hostile.ts';

/**
 * The texts `language` writes of `schema`, each by its path, without the header of each. A name taken
 * twice is numbered.
 */
function written(language: Language, schema: object): Record<string, string> {
    const generator = new Generator(language, { numbered: true });
    const files = generator.files(Schema.read(JSON.stringify(schema)).model());
    return Object.fromEntries(
        files.map((file) => [file.path, file.text.slice(file.text.indexOf('\n\n') + 2)]),
    );
}

/** An object of `properties`, and `more` beside them. */
function object(properties: object, more: object = {}): object {
    return { type: 'object', properties, ...more };
}

/** A union tagged by `tag`, of a variant for each of `values` that holds the tag alone. */
function tagged(tag: string, ...values: string[]): object {
    return {
        oneOf: values.map((value) => object({ [tag]: { const: value } }, { required: [tag] })),
    };
}

/** The `#[derive(…)]` Rust writes above every struct and enum that is not of words. */
const DERIVE = `#[derive(
    ::std::fmt::Debug,
    ::std::clone::Clone,
    ::std::cmp::PartialEq,
    ::serde::Serialize,
    ::serde::Deserialize,
)]
`;

/** The attribute Rust writes above a field that may be left out. */
const OPTIONAL = '#[serde(default, skip_serializing_if = "::std::option::Option::is_none")]';

/** Types that name each other in a typed rest, an option, an alias, a map and a tuple. */
const NAMING = {
    $defs: {
        A: { type: 'string' },
        B: { type: 'integer' },
        C: object({ x: { type: 'string' } }),
        Z: object(
            { b: { $ref: '#/$defs/B' }, a: { $ref: '#/$defs/A' } },
            { additionalProperties: { $ref: '#/$defs/C' } },
        ),
        U: {
            oneOf: [
                { $ref: '#/$defs/C' },
                object({ y: { type: 'integer' } }),
                {},
                { enum: [1, true] },
            ],
        },
        L: { $ref: '#/$defs/C' },
        M: { type: 'object', additionalProperties: { $ref: '#/$defs/C' } },
        T: { prefixItems: [{ $ref: '#/$defs/C' }, object({ z: {} })] },
    },
};

test('TypeScript imports each type a type names, once and in the order of their files', () => {
    const files = written('typescript', NAMING);
    const c = 'import type { C } from "./c.js";\n';
    expect(files['z.ts']).toBe(
        'import type { A } from "./a.js";\nimport type { B } from "./b.js";\n' +
            c +
            '\nexport interface Z {\n  b?: B;\n  a?: A;\n  [key: string]: C | B | undefined | A;\n}\n',
    );
    expect(files['l.ts']).toBe(`${c}\nexport type L = C;\n`);
    expect(files['m.ts']).toBe(`${c}\nexport type M = { [key: string]: C };\n`);
    expect(files['t.ts']).toBe(
        `${c}import type { TItem2 } from "./t-item2.js";\n\nexport type T = [C, TItem2];\n`,
    );
    expect(files['u.ts']).toBe(
        `${c}import type { UOption2 } from "./u-option2.js";\n\n` +
            'export type U = C | UOption2 | unknown | 1 | true;\n',
    );
    expect(files['index.ts']).toBe(
        [
            ['A', 'a'],
            ['B', 'b'],
            ['C', 'c'],
            ['L', 'l'],
            ['M', 'm'],
            ['T', 't'],
            ['TItem2', 't-item2'],
            ['U', 'u'],
            ['UOption2', 'u-option2'],
            ['Z', 'z'],
        ]
            .map(([name, stem]) => `export type { ${name} } from "./${stem}.js";\n`)
            .join(''),
    );
});

test('Python imports each type a type names, once and in the order of their modules', () => {
    const files = written('python', NAMING);
    expect(files['z.py']).toBe(
        'from __future__ import annotations\n\n' +
            'import dataclasses as _dataclasses\nimport typing as _typing\n\n' +
            'from ._unset import _UNSET, _Unset\n\n' +
            'if _typing.TYPE_CHECKING:\n' +
            '    from .a import A\n    from .b import B\n    from .c import C\n\n\n' +
            '@_dataclasses.dataclass(kw_only=True)\nclass Z:\n' +
            '    b: B | _Unset = _UNSET\n    a: A | _Unset = _UNSET\n' +
            '    rest: dict[str, C] = _dataclasses.field(default_factory=dict, metadata={"rest": True})\n',
    );
    expect(files['u.py']).toBe(
        'from __future__ import annotations\n\nimport typing as _typing\n\n' +
            'if _typing.TYPE_CHECKING:\n    from .c import C\n    from .u_option2 import UOption2\n\n\n' +
            'type U = C | UOption2 | _typing.Any | _typing.Literal[1, True]\n',
    );
    expect(files['__init__.py']).toBe(
        'from ._unset import _UNSET as _UNSET\nfrom ._unset import _Unset as _Unset\n' +
            ['a', 'b', 'c', 'l', 'm', 't', 't_item2', 'u', 'u_option2', 'z']
                .map((stem) => {
                    const name = stem
                        .split('_')
                        .map((word) => word.charAt(0).toUpperCase() + word.slice(1))
                        .join('');
                    return `from .${stem} import ${name} as ${name}\n`;
                })
                .join(''),
    );
});

test('Rust declares each module in the order of their files, and names each option it holds', () => {
    const files = written('rust', NAMING);
    const stems = ['a', 'b', 'c', 'l', 'm', 't', 't_item2', 'u', 'u_option2', 'z'];
    expect(files['mod.rs']).toBe(
        stems.map((stem) => `mod ${stem};\n`).join('') +
            '\n' +
            stems
                .map((stem) => {
                    const name = stem
                        .split('_')
                        .map((word) => word.charAt(0).toUpperCase() + word.slice(1))
                        .join('');
                    return `pub use self::${stem}::${name};\n`;
                })
                .join(''),
    );
    expect(files['u.rs']).toBe(
        `${DERIVE}#[serde(untagged)]\npub enum U {\n    C(super::C),\n    UOption2(super::UOption2),\n` +
            '    Value(::serde_json::Value),\n    Value2(::serde_json::Value),\n}\n',
    );
    expect(files['t.rs']).toBe('pub type T = (super::C, super::TItem2);\n');
    expect(files['z.rs']).toContain(
        '    #[serde(flatten)]\n    pub rest: ::std::collections::BTreeMap<::std::string::String, super::C>,\n}\n',
    );
});

test('PHP says for phpstan what a map of a typed rest holds', () => {
    expect(written('php', NAMING)['Z.php']).toContain(
        '    /** @param array<string, C> $rest */\n    public function __construct(\n',
    );
});

/** A struct of a field of each kind of type, and fields whose names clash in some language. */
const FIELDS = {
    $defs: {
        A: { type: 'string' },
        N: object(
            {
                n: { type: ['integer', 'null'] },
                v: { enum: [10, 'x'] },
                m: { type: 'object', additionalProperties: { type: 'string' } },
                p: { prefixItems: [{ $ref: '#/$defs/A' }, { $ref: '#/$defs/A' }] },
                mood: { enum: ['calm', null] },
                a: {},
                A: {},
                'a!': {},
                type: {},
                'x-y': {},
            },
            { required: ['n'] },
        ),
    },
};

test('a field is written with its type and its JSON name, in each language', () => {
    expect(written('typescript', FIELDS)['n.ts']).toBe(
        'import type { A } from "./a.js";\nimport type { NMood } from "./n-mood.js";\n\n' +
            'export interface N {\n  n: number | null;\n  v?: 10 | "x";\n' +
            '  m?: { [key: string]: string };\n  p?: [A, A];\n  mood?: NMood | null;\n' +
            '  a?: unknown;\n  A?: unknown;\n  "a!"?: unknown;\n  type?: unknown;\n  "x-y"?: unknown;\n}\n',
    );
    const any = '_typing.Any | _Unset';
    expect(written('python', FIELDS)['n.py']).toContain(
        'class N:\n    n: int | None\n    v: _typing.Literal[10, "x"] | _Unset = _UNSET\n' +
            '    m: dict[str, str] | _Unset = _UNSET\n    p: tuple[A, A] | _Unset = _UNSET\n' +
            '    mood: NMood | None | _Unset = _UNSET\n' +
            `    a: ${any} = _UNSET\n` +
            `    a_2: ${any} = _dataclasses.field(default=_UNSET, metadata={"json": "A"})\n` +
            `    a_3: ${any} = _dataclasses.field(default=_UNSET, metadata={"json": "a!"})\n` +
            `    type: ${any} = _UNSET\n` +
            `    x_y: ${any} = _dataclasses.field(default=_UNSET, metadata={"json": "x-y"})\n`,
    );
    const value = `${OPTIONAL}\n    pub`;
    const json = '::std::option::Option<::serde_json::Value>,\n';
    expect(written('rust', FIELDS)['n.rs']).toContain(
        `    ${value} a: ${json}` +
            `    #[serde(rename = "A")]\n    ${value} a_2: ${json}` +
            `    #[serde(rename = "a!")]\n    ${value} a_3: ${json}` +
            `    ${value} r#type: ${json}` +
            `    #[serde(rename = "x-y")]\n    ${value} x_y: ${json}}\n`,
    );
    expect(written('php', FIELDS)['N.php']).toContain(
        "    /**\n     * @param 10|'x'|_Unset $v\n     * @param array<string, string>|_Unset $m\n" +
            '     * @param array{string, string}|_Unset $p\n     */\n' +
            '    public function __construct(\n        public ?int $n,\n' +
            '        public int|string|_Unset $v = _Unset::Unset,\n' +
            '        public array|_Unset $m = _Unset::Unset,\n' +
            '        public array|_Unset $p = _Unset::Unset,\n' +
            '        public NMood|_Unset|null $mood = _Unset::Unset,\n' +
            "        public mixed $a = _Unset::Unset,\n        #[_Json('A')]\n" +
            "        public mixed $a2 = _Unset::Unset,\n        #[_Json('a!')]\n" +
            '        public mixed $a3 = _Unset::Unset,\n        public mixed $type = _Unset::Unset,\n',
    );
});

test('Python keeps a field clear of each built-in type it writes, and the others do not', () => {
    const builtIns = ['bool', 'dict', 'float', 'int', 'list', 'str', 'tuple'];
    const schema = object(Object.fromEntries(builtIns.map((name) => [name, {}])));
    const any = '_typing.Any | _Unset';
    const python = Object.values(written('python', schema)).join('');
    for (const name of builtIns) {
        expect(python).toContain(
            `    ${name}_: ${any} = _dataclasses.field(default=_UNSET, metadata={"json": "${name}"})\n`,
        );
    }
    const rust = Object.values(written('rust', schema)).join('');
    expect(rust).toContain(`    pub list: ::std::option::Option<::serde_json::Value>,\n`);
});

/** Unions tagged and untagged, words, and documents of each. */
const UNIONS = {
    $defs: {
        G: { description: 'G.', ...tagged('kind', 'a', 'b') },
        H: tagged('!', '?', '#'),
        W: { description: 'W.', enum: ['list', 'x'] },
        V: { description: 'V.', oneOf: [{ type: 'string' }, { type: 'integer' }] },
    },
};

test('a union and its words are documented, and a tag of no word named all the same', () => {
    const python = written('python', UNIONS);
    expect(python['g.py']).toContain('\n\ntype G = GA | GB\n"""G."""\n');
    expect(python['v.py']).toBe(
        'from __future__ import annotations\n\n\ntype V = str | int\n"""V."""\n',
    );
    expect(python['w.py']).toContain('\n\ntype W = _typing.Literal["list", "x"]\n"""W."""\n');
    expect(python['ga.py']).toContain(
        '@_dataclasses.dataclass(kw_only=True)\nclass GA:\n    kind: _typing.Literal["a"] = "a"\n',
    );
    expect(python['h2.py']).toContain(
        '    tag: _typing.Literal["?"] = _dataclasses.field(default="?", metadata={"json": "!"})\n',
    );
    expect(written('rust', UNIONS)['h.rs']).toBe(
        `${DERIVE}#[serde(tag = "!")]\npub enum H {\n` +
            '    #[serde(rename = "?")]\n    Variant(super::H2),\n' +
            '    #[serde(rename = "#")]\n    Variant2(super::H3),\n}\n',
    );
    expect(written('typescript', UNIONS)['ga.ts']).toBe('export interface GA {\n  kind: "a";\n}\n');
    expect(written('php', UNIONS)['W.php']).toContain(
        "enum W: string\n{\n    case List = 'list';\n    case X = 'x';\n}\n",
    );
});

test('a struct of no field is written as one, and no more is written for it', () => {
    const schema = { $defs: { E: { type: 'object', additionalProperties: false } } };
    expect(written('typescript', schema)['e.ts']).toBe('export interface E {}\n');
    const rust = written('rust', schema);
    expect(rust['e.rs']).toBe(`${DERIVE}#[serde(deny_unknown_fields)]\npub struct E {}\n`);
    expect(rust['mod.rs']).toBe('mod e;\n\npub use self::e::E;\n');
    expect(written('php', schema)['E.php']).toMatch(
        /\nnamespace Types;\n\nfinal readonly class E\n\{\n\}\n$/u,
    );
    expect(written('python', schema)['e.py']).toContain('class E:\n    pass\n');
});

test('a variant of its tag and a typed rest alone is a struct of the rest in Rust', () => {
    const toy = {
        oneOf: [
            object({ kind: { const: 'ball' } }, { required: ['kind'] }),
            object(
                { kind: { const: 'stick' } },
                { required: ['kind'], additionalProperties: { type: 'integer' } },
            ),
        ],
    };
    expect(written('rust', { $defs: { Toy: toy } })['toy_stick.rs']).toBe(
        `${DERIVE}pub struct ToyStick {\n    #[serde(flatten)]\n` +
            '    pub rest: ::std::collections::BTreeMap<::std::string::String, i64>,\n}\n',
    );
});

test('names that differ only in case are named apart', () => {
    const schema = { $defs: { PetOwner: { type: 'string' }, Petowner: { type: 'string' } } };
    expect(written('typescript', schema)['index.ts']).toBe(
        'export type { PetOwner } from "./pet-owner.js";\n' +
            'export type { Petowner2 } from "./petowner2.js";\n',
    );
});

test('Rust boxes what holds itself through an option, an alias, a null and a tuple', () => {
    const files = written('rust', {
        $defs: {
            S1: object({ next: { oneOf: [{ $ref: '#/$defs/S1' }, { type: 'string' }] } }),
            S2: object({ a: { $ref: '#/$defs/A2' } }),
            A2: { $ref: '#/$defs/S2' },
            S4: object({ x: { $ref: '#/$defs/A4' } }),
            A4: { oneOf: [{ $ref: '#/$defs/S4' }, { type: 'null' }] },
            S5: object({ t: { $ref: '#/$defs/T5' } }),
            T5: { prefixItems: [{ $ref: '#/$defs/S5' }] },
        },
    });
    const boxed = (name: string): string =>
        `::std::option::Option<::std::boxed::Box<super::${name}>>,\n}\n`;
    expect(files['s1.rs']).toContain(`pub next: ${boxed('S1Next')}`);
    expect(files['s1_next.rs']).toContain('    S1(::std::boxed::Box<super::S1>),\n');
    expect(files['s2.rs']).toContain(`pub a: ${boxed('A2')}`);
    expect(files['s4.rs']).toContain(`pub x: ${boxed('A4')}`);
    expect(files['s5.rs']).toContain(`pub t: ${boxed('T5')}`);
    expect(files['t5.rs']).toBe('pub type T5 = (::std::boxed::Box<super::S5>,);\n');
});

/**
 * `description` as a generator asked for nothing writes it in Rust, which is the text `inert` makes
 * of it. No line of it opens a block of code in Markdown: none is indented, none holds the marks
 * of a fence, and none starts the quote or the item of a list that either could stand in.
 */
function plain(description: string): string[] {
    const generator = new Generator('rust');
    const lines = documented(generator.files(Schema.read(described(description)).model()));
    expect(lines.join('\n'), description).toBe(inert(description));
    for (const line of lines) {
        expect(line).not.toMatch(/^[ \t`~>+*-]/u);
        expect(line).not.toMatch(/```|~~~/u);
        expect(line).not.toMatch(/^\d+[.)]/u);
    }
    return lines;
}

test('no block of code of a description is one as plain text', () => {
    for (const description of HOSTILE) {
        expect(plain(description), description).not.toEqual([]);
    }
});

test('a fence of a description is no block of code as plain text', () => {
    for (const info of INFOS) {
        const description =
            `A pet.\n\n\`\`\`${info}\nx\n\`\`\`\n\n   \`\`\`${info}\ny\n   \`\`\`\n\n` +
            `~~~${info}\nz\n~~~`;
        const label = info.replaceAll('_', String.raw`\_`);
        const ticks = String.raw`\`\`\`` + label;
        const tildes = String.raw`\~\~\~` + label;
        expect(plain(description), info).toEqual([
            'A pet.',
            '',
            ticks,
            'x',
            '\\`\\`\\`',
            '',
            ticks,
            'y',
            '\\`\\`\\`',
            '',
            tildes,
            'z',
            '\\~\\~\\~',
        ]);
    }
});

test('an indented block of a description is no block of code as plain text', () => {
    expect(plain('A pet.\n\n    exit(1);\n\n\texit(2);\n\n        exit(3);\n \t exit(4);')).toEqual(
        ['A pet.', '', 'exit(1);', '', 'exit(2);', '', 'exit(3);', 'exit(4);'],
    );
    // A fence that is indented as a block of code is neither.
    expect(plain('a\n\n    ```\n    x\n    ```')).toEqual(['a', '', '\\`\\`\\`', 'x', '\\`\\`\\`']);
    // What starts a quote or an item of a list, which a block could stand in, starts neither.
    expect(plain('> ```\n- ```\n+ ```\n* ```\n1. ```\n2) ```')).toEqual([
        '&gt; \\`\\`\\`',
        '\\- \\`\\`\\`',
        '\\+ \\`\\`\\`',
        '\\* \\`\\`\\`',
        '1\\. \\`\\`\\`',
        '2\\) \\`\\`\\`',
    ]);
});

test('each end of a line of a description ends a line of plain text', () => {
    expect(plain('a\r\n```\rx\r\n```\r\n\r\n    y\r\tz')).toEqual([
        'a',
        '\\`\\`\\`',
        'x',
        '\\`\\`\\`',
        '',
        'y',
        'z',
    ]);
    expect(plain('a\r\nb\rc')).toEqual(['a', 'b', 'c']);
});

test('a type in place in a typed rest or a map is named by its value', () => {
    const schema = {
        $defs: {
            R: object({ a: {} }, { additionalProperties: object({ b: {} }) }),
            M: { type: 'object', additionalProperties: object({ c: {} }) },
        },
    };
    expect(Object.keys(written('typescript', schema))).toEqual([
        'index.ts',
        'm-value.ts',
        'm.ts',
        'r-value.ts',
        'r.ts',
    ]);
});

test('an option is known by its keys through a secret, and a word by no default that is none', () => {
    const word = { value: 'on', name: 'On' } as unknown as Extract<
        Item['body'],
        { kind: 'words' }
    >['words'][number];
    const words: Item = {
        name: 'Power',
        stem: 'power',
        doc: undefined,
        body: { kind: 'words', words: [word] },
    };
    const item: Planned = { kind: 'item', item: words };
    expect(keys([{ kind: 'secret', inner: item }])).toEqual([['on']]);
    const field = { json: 'a', name: 'a', type: item, required: false, doc: undefined };
    const constant = (value: Constant) => given({ ...field, preset: { kind: 'constant', value } });
    expect(constant({ kind: 'string', text: 'on' })).toEqual({ kind: 'word', set: 'Power', word });
    expect(constant({ kind: 'bool', value: true })).toBeUndefined();
});
