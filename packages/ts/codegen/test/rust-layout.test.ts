import { readFileSync } from 'node:fs';
import { join } from 'node:path';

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
