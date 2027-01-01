import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { Schema } from '@nightworksio/lunarlight-schema';
import { expect, test } from 'vitest';

import { repository, tables } from '../../tools/files.ts';
import {
    atom,
    either,
    flat,
    IGNORE,
    ignored,
    number,
    type Stated,
    statement,
    type Type,
    union,
    WIDTH,
} from '../src/generate/typescript-layout.ts';
import { Generator } from '../src/index.ts';

/** A type as a case writes it. */
type Written =
    string | { union: Written[] } | { tuple: Written[] } | { map: Written } | { list: Written };

/** A case of the layout: what is laid out, and the lines Prettier itself writes for it. */
interface Case {
    readonly case: string;
    readonly call: string;
    readonly levels: number;
    readonly lead: string;
    readonly held: string;
    readonly stated: Stated;
    readonly type: Written;
    readonly lines: string[];
}

/** The cases of `call`: a line at each side of every width Prettier breaks one at. */
function cases(call: string): Case[] {
    const path = join(repository, 'crates/lunarlight-codegen/tests/fixtures/layout.json');
    const all = JSON.parse(readFileSync(path, 'utf8')) as { typescript: Case[] };
    const found = all.typescript.filter((one) => one.call === call);
    expect(found).not.toEqual([]);
    return found;
}

/** The type a case writes as `written`. */
function typed(written: Written): Type {
    if (typeof written === 'string') {
        return atom(written);
    }
    if ('union' in written) {
        return { kind: 'union', members: written.union.map(typed) };
    }
    if ('tuple' in written) {
        return { kind: 'tuple', elements: written.tuple.map(typed) };
    }
    return 'map' in written
        ? { kind: 'map', value: typed(written.map) }
        : { kind: 'list', item: typed(written.list) };
}

/** Every case of `call` that `written` does not write as its lines, with what it writes. */
function wrong(call: string, written: (one: Case) => string[]): [string, string[]][] {
    return cases(call)
        .filter((one) => written(one).join('\n') !== one.lines.join('\n'))
        .map((one) => [one.case, written(one)]);
}

test("the width and the comment are the crate's", () => {
    expect(tables('codegen')['LAYOUT']).toMatchObject({ TYPESCRIPT_WIDTH: WIDTH });
    expect(IGNORE).toBe('// prettier-ignore');
});

test('an alias and a member are laid out as Prettier writes them', () => {
    expect(
        wrong('statement', (one) => statement(one.lead, typed(one.type), one.levels, one.stated)),
    ).toEqual([]);
});

test.each(['alias', 'member', 'index', 'computed'])(
    'a line of %s has a case that is left to Prettier and one that is not',
    (stated) => {
        const of = cases('statement').filter((one) => one.stated === stated);
        const left = of.filter((one) => one.lines[0] === IGNORE).length;
        expect(left).toBeGreaterThan(0);
        expect(left).toBeLessThan(of.length);
    },
);

test('a union of what no line is held for is left to Prettier', () => {
    const lead = 'export type Name =';
    const text = atom('string');
    const list = (item: Type): Type => ({ kind: 'list', item });
    const name = (columns: number): Type => atom('N'.repeat(columns));
    const deep = list(list(text));
    // Each is too wide for the line of `lead` and fits the line below it, so the member nested
    // deeper is all that leaves it to Prettier.
    const left: readonly Type[] = [
        union([deep, name(56)]),
        union([{ kind: 'map', value: deep }, name(36)]),
        union([{ kind: 'tuple', elements: [text, deep] }, name(46)]),
        // An array of a union is broken where each member is written whole.
        list(union([name(56), list(text)])),
    ];
    for (const type of left) {
        const whole = flat(type);
        expect(whole.length).toBeGreaterThan(61);
        expect(whole.length).toBeLessThan(78);
        expect(statement(lead, type, 0, 'alias')).toEqual([IGNORE, `${lead} ${whole};`]);
    }
    // An object and `null` are kept together where no other type is with them.
    const three = union([{ kind: 'map', value: text }, atom('null'), name(34)]);
    expect(statement(lead, three, 0, 'alias')).toEqual([lead, `  ${flat(three)};`]);
});

test('a secret of what is written whole goes below its alias, and any other is left to Prettier', () => {
    const lead = 'export type Name =';
    const secret = (inner: Type): Type => ({ kind: 'secret', head: 'Secret', inner });
    const held = secret(atom('N'.repeat(70)));
    expect(statement(lead, held, 0, 'alias')).toEqual([lead, `  ${flat(held)};`]);
    const list = secret({ kind: 'list', item: atom('N'.repeat(68)) });
    expect(statement(lead, list, 0, 'alias')).toEqual([IGNORE, `${lead} ${flat(list)};`]);
});

test('a tuple is broken an element to a line where Prettier breaks within none', () => {
    const lead = 'export type Name =';
    const wide = 'N'.repeat(90);
    const [name, other, nothing, text] = [atom(wide), atom('Other'), atom('null'), atom('string')];
    const of = (members: Type[]): Type => ({
        kind: 'tuple',
        elements: [{ kind: 'union', members }, text, name],
    });
    // A type written whole and `null` are kept on a line, however wide.
    expect(statement(lead, of([name, nothing]), 0, 'alias')).toEqual([
        'export type Name = [',
        `  ${wide} | null,`,
        '  string,',
        `  ${wide},`,
        '];',
    ]);
    // Any other union is one Prettier breaks within, by rules this does not hold: two types, two
    // types and `null`, an array or `null`, and no type at all.
    const broken: Type[][] = [
        [nothing, nothing],
        [name, other],
        [name, other, nothing],
        [{ kind: 'list', item: name }, nothing],
    ];
    for (const members of broken) {
        const tuple = of(members);
        expect(statement(lead, tuple, 0, 'alias')).toEqual([IGNORE, `${lead} ${flat(tuple)};`]);
    }
});

test('a union that fits a line is laid out as Prettier writes it', () => {
    expect(wrong('either', (one) => either(one.lead, one.held))).toEqual([]);
});

test('a number is written as Prettier writes one', () => {
    const numbers: readonly (readonly [string, string])[] = [
        ['0', '0'],
        ['5', '5'],
        ['-5', '-5'],
        ['100', '100'],
        // The zeros after a fraction go, but the one a fraction of nothing keeps.
        ['2.50', '2.5'],
        ['-1.50', '-1.5'],
        ['10.010', '10.01'],
        ['1.0', '1.0'],
        ['1.00', '1.0'],
        ['-0.0', '-0.0'],
        // An exponent is in lower case, with no `+` and no zeros before it.
        ['1E10', '1e10'],
        ['1e+10', '1e10'],
        ['1e05', '1e5'],
        ['1e-05', '1e-5'],
        ['1.5E-007', '1.5e-7'],
        ['12.3400e+03', '12.34e3'],
        ['1.0e5', '1.0e5'],
        ['120e1', '120e1'],
        ['1e100', '1e100'],
        // An exponent of nothing is not written.
        ['1e0', '1'],
        ['1e-0', '1'],
        ['1E+00', '1'],
        ['3.5e00', '3.5'],
        ['1.20e0', '1.2'],
    ];
    for (const [written, said] of numbers) {
        expect([written, number(written)]).toEqual([written, said]);
    }
});

test('a number constant is one Prettier leaves', () => {
    const numbers = '[2.50, 1E10, -1.50, 1.0, 1e-05, 3e00, "x"]';
    const schema = `{"$defs": {"Holder": {"type": "object", "required": ["size"],
        "properties": {"size": {"enum": ${numbers}}}}}}`;
    expect(written(schema)).toContain('  size: 2.5 | 1e10 | -1.5 | 1.0 | 1e-5 | 3 | "x";\n');
});

test('a type is written on one line', () => {
    expect(flat(atom('string'))).toBe('string');
    expect(flat({ kind: 'union', members: [atom('a'), atom('b')] })).toBe('a | b');
    expect(flat({ kind: 'map', value: atom('a') })).toBe('{ [key: string]: a }');
    expect(flat({ kind: 'list', item: atom('a') })).toBe('a[]');
    expect(flat({ kind: 'tuple', elements: [atom('a'), atom('b')] })).toBe('[a, b]');
    expect(flat({ kind: 'tuple', elements: [atom('a')] })).toBe('[a]');
});

test('an array brackets a union and nothing else', () => {
    const both = union([atom('a'), atom('b')]);
    expect(flat({ kind: 'list', item: both })).toBe('(a | b)[]');
    // Prettier takes the brackets off each of these, a `|` in it or not.
    expect(flat({ kind: 'list', item: { kind: 'map', value: both } })).toBe(
        '{ [key: string]: a | b }[]',
    );
    expect(flat({ kind: 'list', item: atom('"a | b"') })).toBe('"a | b"[]');
    expect(flat({ kind: 'list', item: { kind: 'tuple', elements: [both] } })).toBe('[a | b][]');
});

test('a union of unions is one union, and a union of one is that one', () => {
    const inner = union([atom('a'), atom('b')]);
    expect(union([inner, atom('null')])).toEqual({
        kind: 'union',
        members: [atom('a'), atom('b'), atom('null')],
    });
    expect(union([atom('a')])).toEqual(atom('a'));
    expect(union([inner])).toEqual({ kind: 'union', members: [atom('a'), atom('b')] });
    expect(union([])).toEqual({ kind: 'union', members: [] });
});

test('a width is counted in characters, and a line left to Prettier says so', () => {
    // Each of these is two units of UTF-16 and one character.
    const wide = atom('𝒜'.repeat(60));
    expect(statement('export type Name =', wide, 0, 'alias')).toHaveLength(1);
    expect(statement('export type Name =', atom('𝒜'.repeat(61)), 0, 'alias')).toHaveLength(2);
    expect(ignored('a;')).toEqual(['// prettier-ignore', 'a;']);
});

/** The text of `holder.ts` among the files TypeScript writes for the schema `text`. */
function written(text: string): string {
    const files = new Generator('typescript', { numbered: true }).files(Schema.read(text).model());
    return files.find((file) => file.path === 'holder.ts')?.text ?? 'no holder.ts';
}

/** A schema of an object named `Holder` of the one property `name`, of `schema`. */
function holder(name: string, schema: object, others: object = {}): string {
    return JSON.stringify({
        $defs: { ...others, Holder: { type: 'object', properties: { [name]: schema } } },
    });
}

/**
 * A schema of arrays of arrays of a string or null, which Prettier lays out by a rule the layout
 * does not hold.
 */
const DEEP = { type: 'array', items: { type: 'array', items: { type: ['string', 'null'] } } };

test('a name beyond ASCII is one Prettier is told to leave', () => {
    expect(written(holder('é', { type: 'string' }))).toContain(
        '{\n  // prettier-ignore\n  "é"?: string;\n}',
    );
    // A name of ASCII is one Prettier leaves as it is written.
    expect(written(holder('e-f', { type: 'string' }))).toContain('{\n  "e-f"?: string;\n}');
});

test('a line Prettier is told to leave is told so once', () => {
    const beyond = 'é'.repeat(70);
    expect(written(holder(beyond, DEEP))).toContain(
        `{\n  // prettier-ignore\n  "${beyond}"?: (string | null)[][];\n}`,
    );
    const plain = 'a'.repeat(70);
    expect(written(holder(plain, DEEP))).toContain(
        `{\n  // prettier-ignore\n  ${plain}?: (string | null)[][];\n}`,
    );
});

test('a name in brackets too wide for a line is left to Prettier', () => {
    const long = 'ReadingOfTheGaugeAtTheWeirOnTheRiverBelowTheMillAndAboveTheFord';
    const named = (name: string): string =>
        written(holder(name, { $ref: `#/$defs/${long}` }, { [long]: { type: 'string' } }));
    expect(named('prototype')).toContain(`{\n  // prettier-ignore\n  ["prototype"]?: ${long};\n}`);
    // A name written bare stays on its line, which Prettier leaves there.
    expect(named('a_plain_name_of_a_member')).toContain(
        `{\n  a_plain_name_of_a_member?: ${long};\n}`,
    );
});
