import { inspect } from 'node:util';

import { utf8 } from '@nightworksio/lunarlight-shared';
import { expect, test } from 'vitest';

import { JsonError, Limits, itemised, parse } from '../src/index.ts';

/** The kind and the place `text` is refused with. */
function refused(text: string | Uint8Array): unknown {
    try {
        itemised(typeof text === 'string' ? utf8(text) : text, new Limits(), ['list']);
        return undefined;
    } catch (error) {
        const { kind, at } = error as JsonError;
        return [kind, at];
    }
}

test('a text that is no JSON around its items is refused where it is wrong', () => {
    for (const [text, expected] of [
        ['', ['end', 0]],
        ['{', ['end', 1]],
        ['{"list":[{}]', ['end', 12]],
        ['{"list":[{"a":1}}', ['end', 17]],
        ['{"list":[{"a":"b]}', ['end', 18]],
        ['{"list":[{}],"list":[]}', ['repeated', 13]],
        ['{"list":[{"a":1},]}', ['unexpected', 17]],
        ['{"list":[{}]}{"list":[]}', ['trailing', 13]],
        ['{"list":[{"a":1}] "b":1}', ['unexpected', 18]],
        ['{"list":[{}],"a":"\\', ['end', 19]],
        // Placed in the text it was handed, whatever stands after the place.
        ['{"a" 1,"list":[{"b":2}]}', ['unexpected', 5]],
    ] as const) {
        expect(refused(text), text).toEqual(expected);
    }
    const split = Uint8Array.from([...utf8('{"list":[{}],"'), 0xff, ...utf8('":1}')]);
    expect(refused(split)).toEqual(['unexpected', 14]);
});

test('a limit that is passed is named', () => {
    const text = utf8('{"list":[{}]}');
    const read = (limits: Limits): unknown => itemised(text, limits, ['list']).items().length;
    expect(read(new Limits(13, 3))).toBe(1);
    expect(() => read(new Limits(12, 3))).toThrow(/12/);
    expect(() => read(new Limits(13, 2))).toThrow(/2/);
});

test('an item nested far past the stack costs no other', () => {
    const deep = '['.repeat(200_000) + ']'.repeat(200_000);
    const read = itemised(utf8(`[{"a":${deep}},{"b":1},0]`));
    const held = read.outer().root().children;
    expect(held).toHaveLength(3);
    const [first, second, third] = held.map((item) => read.item(item));
    expect(() => first?.read()).toThrow(JsonError);
    expect(second?.bytes()).toEqual(utf8('{"b":1}'));
    expect(second?.read().root().children).toHaveLength(1);
    expect(second?.mostDepth()).toBe(127);
    expect(third).toBeUndefined();
});

test('a value that stands for no item is none', () => {
    const read = itemised(utf8('[{}]'));
    for (const text of ['{"a":0}', '[]', '["0"]', '[7]']) {
        expect(read.item(parse(text).root()), text).toBeUndefined();
    }
});

test('the depth of an item in no depth at all is none', () => {
    const read = itemised(utf8('7'), new Limits(10, 0), ['a', 'b']);
    expect(read.items()).toEqual([]);
    expect(itemised(utf8('[{}]'), new Limits(10, 2)).items()[0]?.mostDepth()).toBe(1);
});

test('nothing it holds is shown', () => {
    const read = itemised(utf8('[{"a":"hush"}]'));
    expect(inspect(read)).toBe('Itemised { items: 1 }');
    expect(JSON.stringify(read)).toBe('{"items":1}');
    expect(JSON.stringify(read.items())).toBe('[{"bytes":12}]');
    expect(inspect(read.items()[0])).toBe('Item { bytes: 12 }');
});
