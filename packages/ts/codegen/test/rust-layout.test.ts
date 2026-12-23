import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { Schema } from '@nightworksio/lunarlight-schema';
import { expect, test } from 'vitest';

import { repository, tables } from '../../tools/files.ts';
import {
    type Attributed,
    derive,
    DERIVE,
    flat,
    generic,
    Layout,
    named,
    option,
    TUPLE,
    tuple,
    type Type,
    version,
    WIDTH,
} from '../src/generate/rust-layout.ts';
import { Generator } from '../src/index.ts';

/** A type as a case writes it. */
type Written = string | { generic: string; parts: Written[] } | { tuple: Written[] };

/** A case of the layout: what is laid out, and the lines rustfmt itself writes for it. */
interface Case {
    readonly case: string;
    readonly call: string;
    readonly levels: number;
    readonly lead: string;
    readonly name: string;
    readonly suffix: string;
    readonly said: string;
    readonly kind: Attributed;
    readonly traits: string[];
    readonly sorted: string[];
    readonly type: Written;
    readonly lines: string[];
}

/** The cases of `call`: a line at each side of every width rustfmt breaks one at. */
function cases(call: string): Case[] {
    const path = join(repository, 'crates/lunarlight-codegen/tests/fixtures/layout.json');
    const all = JSON.parse(readFileSync(path, 'utf8')) as { rust: Case[] };
    const found = all.rust.filter((one) => one.call === call);
    expect(found).not.toEqual([]);
    return found;
}

/** The type a case writes as `written`. */
function typed(written: Written): Type {
    if (typeof written === 'string') {
        return named(written);
    }
    return 'tuple' in written
        ? tuple(written.tuple.map(typed))
        : generic(written.generic, written.parts.map(typed));
}

/** Every case of `call` that `written` does not write as its lines, with what it writes. */
function wrong(call: string, written: (one: Case) => string[]): [string, string[]][] {
    return cases(call)
        .filter((one) => written(one).join('\n') !== one.lines.join('\n'))
        .map((one) => [one.case, written(one)]);
}

test("the widths are the crate's", () => {
    expect(tables('codegen')['LAYOUT']).toMatchObject({
        RUST_WIDTH: WIDTH,
        RUST_TUPLE: TUPLE,
        RUST_DERIVE: DERIVE,
    });
});

test('a field and an alias are laid out as rustfmt writes them', () => {
    expect(
        wrong('assigned', (one) =>
            new Layout(one.levels).assigned(one.lead, typed(one.type), one.suffix),
        ),
    ).toEqual([]);
});

test('a variant is laid out as rustfmt writes it', () => {
    expect(
        wrong('variant', (one) => new Layout(one.levels).variant(one.name, typed(one.type))),
    ).toEqual([]);
});

test('a struct of one field is laid out as rustfmt writes it', () => {
    expect(
        wrong('wrapped', (one) => new Layout(one.levels).wrapped(one.name, typed(one.type))),
    ).toEqual([]);
});

test('an attribute is laid out as rustfmt writes it', () => {
    expect(
        wrong('attribute', (one) => new Layout(one.levels).attribute(one.said, one.kind)),
    ).toEqual([]);
    const kinds = new Set(cases('attribute').map((one) => one.kind));
    expect([...kinds].sort()).toEqual(['field', 'item']);
});

test('a derive is laid out as rustfmt writes it', () => {
    expect(wrong('derive', (one) => derive(one.traits))).toEqual([]);
    const forms = new Set(cases('derive').map((one) => one.lines.length));
    expect([...forms].sort()).toEqual([1, 3, 4, 5]);
});

test('the modules of a use are in the order rustfmt puts them', () => {
    for (const { sorted } of cases('version')) {
        const shuffled = [...sorted].reverse();
        expect(shuffled.sort(version)).toEqual(sorted);
        for (const [at, one] of sorted.entries()) {
            for (const [against, other] of sorted.entries()) {
                expect([one, other, version(one, other)]).toEqual([
                    one,
                    other,
                    Math.sign(at - against),
                ]);
            }
        }
    }
});

test('the order of two modules is decided part by part', () => {
    const pairs: readonly (readonly [string, string, number])[] = [
        ['', '', 0],
        ['pet', 'pet', 0],
        ['', 'a', -1],
        ['a', 'ab', -1],
        ['a1', 'ab', -1],
        // A number is read as a number.
        ['a2', 'a10', -1],
        ['a9', 'a10', -1],
        ['a1', 'a10', -1],
        ['a0', 'a1', -1],
        // Of one number, more zeros are first, and the first run decides.
        ['a01', 'a1', -1],
        ['a001', 'a1', -1],
        ['a00', 'a0', -1],
        ['a01b1', 'a1b01', -1],
        // `_` is before a digit and a capital, which its character is after.
        ['a_', 'a1', -1],
        ['a_', 'aB', -1],
        ['a_', 'a_', 0],
    ];
    for (const [one, other, order] of pairs) {
        expect([one, other, version(one, other)]).toEqual([one, other, order]);
        expect([other, one, version(other, one)]).toEqual([other, one, order === 0 ? 0 : 1]);
    }
});

test('a type is written on one line with its brackets', () => {
    expect(flat(named('bool'))).toBe('bool');
    expect(flat(option(named('bool')))).toBe('::std::option::Option<bool>');
    expect(flat(generic('Map', [named('a'), named('b')]))).toBe('Map<a, b>');
    expect(flat(tuple([named('a')]))).toBe('(a,)');
    expect(flat(tuple([named('a'), named('b')]))).toBe('(a, b)');
});

test('a tuple is one line up to the width rustfmt gives one', () => {
    // The elements of the first are 60 columns wide, and those of the second 61: neither line is
    // near the width of a line.
    const pair = (last: number): Type => tuple([named('a'.repeat(57)), named('b'.repeat(last))]);
    expect(new Layout(0).assigned('pub type T =', pair(1), ';')).toHaveLength(1);
    expect(new Layout(0).assigned('pub type T =', pair(2), ';')).toHaveLength(4);
    // A tuple of one element is never too wide to be one.
    const one = tuple([named('a'.repeat(61))]);
    expect(new Layout(0).assigned('pub type T =', one, ';')).toHaveLength(1);
});

test('a sole tuple opens and closes with what holds it', () => {
    const wide = tuple([named('a'.repeat(40)), named('b'.repeat(40))]);
    const list = new Layout(0).assigned('pub type T =', generic('Vec', [wide]), ';');
    expect([list.at(0), list.at(-1)]).toEqual(['pub type T = Vec<(', ')>;']);
    const nested = new Layout(0).assigned('pub type T =', generic('Vec', [tuple([wide])]), ';');
    expect([nested.at(0), nested.at(-1)]).toEqual(['pub type T = Vec<((', '),)>;']);
    // A type of two is no sole tuple, though its first is one.
    const two = new Layout(0).assigned('pub type T =', generic('Map', [wide, wide]), ';');
    expect(two.at(0)).toBe('pub type T = Map<');
});

test('a width is counted in characters, and not in the units of a string', () => {
    // Each of these is two units of UTF-16 and one character.
    const said = `rename = "${'𝒜'.repeat(75)}"`;
    expect(new Layout(1).attribute(said, 'item')).toEqual([`#[serde(${said})]`]);
    expect(new Layout(1).attribute(`${said}1`, 'item')).toHaveLength(3);
});

/** Every file Rust writes for the schema `schema`, one after another. */
function written(schema: object): string {
    const model = Schema.read(JSON.stringify(schema)).model();
    const files = new Generator('rust', { numbered: true }).files(model);
    return files.map((file) => file.text).join('\n');
}

/** A schema of an object named `Holder` of the one property `name`, a string. */
function holder(name: string): object {
    return { $defs: { Holder: { type: 'object', properties: { [name]: { type: 'string' } } } } };
}

/** A schema of a union named `Shape`, told apart by `tag`, one of whose two is `value`. */
function shape(tag: string, value: string): object {
    const of = (one: string): object => ({
        type: 'object',
        properties: { [tag]: { const: one } },
        required: [tag],
    });
    return { $defs: { Shape: { oneOf: [of(value), of('square')] } } };
}

/** A schema of the set of words named `Mood`, of `word` and one other. */
function words(word: string): object {
    return { $defs: { Mood: { enum: [word, 'b'] } } };
}

/** The attribute that says `said`, on one line `indent` deep. */
function oneLine(indent: string, said: string): string {
    return `${indent}#[serde(${said})]\n`;
}

/** The attribute that says `said`, over lines `indent` deep. */
function overLines(indent: string, said: string): string {
    return `${indent}#[serde(\n${indent}    ${said}\n${indent})]\n`;
}

test("a field's name in the JSON is on one line up to a column short of the width", () => {
    // The attribute is 99 columns wide with its indentation, then 100.
    const at = `a-${'b'.repeat(72)}`;
    expect(written(holder(at))).toContain(oneLine('    ', `rename = "${at}"`));
    const over = `a-${'b'.repeat(73)}`;
    expect(written(holder(over))).toContain(overLines('    ', `rename = "${over}"`));
});

test("a word's and a variant's name in the JSON are on one line up to the width", () => {
    // Each attribute is 100 columns wide with its indentation, then 101.
    const at = 'w'.repeat(75);
    expect(written(words(at))).toContain(oneLine('    ', `rename = "${at}"`));
    expect(written(shape('kind', at))).toContain(oneLine('    ', `rename = "${at}"`));
    const over = 'w'.repeat(76);
    expect(written(words(over))).toContain(overLines('    ', `rename = "${over}"`));
    expect(written(shape('kind', over))).toContain(overLines('    ', `rename = "${over}"`));
});

test('a tag is on one line up to the width', () => {
    // The attribute is 100 columns wide, at no depth, then 101.
    const at = 'k'.repeat(82);
    expect(written(shape(at, 'circle'))).toContain(oneLine('', `tag = "${at}"`));
    const over = 'k'.repeat(83);
    expect(written(shape(over, 'circle'))).toContain(overLines('', `tag = "${over}"`));
});

test('a field is laid out a level deep and an alias at none', () => {
    const optional = '::std::option::Option<::std::string::String>';
    // The field is 100 columns wide with its indentation, then 101.
    const at = 's'.repeat(45);
    expect(written(holder(at))).toContain(`    pub ${at}: ${optional},\n`);
    const over = 's'.repeat(46);
    expect(written(holder(over))).toContain(`    pub ${over}:\n        ${optional},\n`);
    // The alias is 100 columns wide, then 101.
    const list = (name: string): object => ({
        $defs: { [name]: { type: 'array', items: { type: 'string' } } },
    });
    const strings = '::std::vec::Vec<::std::string::String>';
    const fits = `N${'a'.repeat(48)}`;
    expect(written(list(fits))).toContain(`pub type ${fits} = ${strings};\n`);
    const wide = `N${'a'.repeat(49)}`;
    expect(written(list(wide))).toContain(`pub type ${wide} =\n    ${strings};\n`);
});
