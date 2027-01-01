// What is found in a tag written in ways no player agrees on: a name that is none, a value nothing
// closes, a definition that is none.
import { inspect } from 'node:util';

import { expect, test } from 'vitest';

import { Limits, Options, readEvery } from '../src/index.ts';

const found = (text: string): string[] =>
    readEvery(text).addresses.map(({ reference }) => reference);

test('only a tag that defines variables defines one', () => {
    for (const [tag, address] of [
        ['#EXT-X-DEFINE', 'b.ts'],
        ['#EXT-X-OTHER', '{$a}.ts'],
        ['#EXT-X-DEFINED', '{$a}.ts'],
    ] as const) {
        expect(found(`${tag}:NAME="a",VALUE="b"\n{$a}.ts`), tag).toEqual([address]);
        expect(found(`${tag}:NAME=a,VALUE=b\n{$a}.ts`), tag).toEqual([address]);
    }
});

test('a value with no quotes is read on for an address where nobody asks for its name', () => {
    expect(found('#EXT-X-OTHER:NAME=a URI=b.key')).toEqual(['b.key']);
    expect(found('#EXT-X-DEFINE:OTHER=a URI=b.key')).toEqual(['b.key']);
    // To the one that defines variables its name runs to the comma.
    expect(found('#EXT-X-DEFINE:NAME=a URI=b.key')).toEqual([]);
});

test('the value of a tag starts past its colon, or past blanks where it has none', () => {
    for (const tag of ['#EXT-X-PREFETCH:k.ts', '#EXT-X-PREFETCH k.ts', '#EXT-X-PREFETCH : k.ts']) {
        expect(found(tag), tag).toEqual(['k.ts']);
    }
    expect(found('#EXT-X-PREFETCH:  \n#EXT-X-PREFETCH')).toEqual([]);
});

test('a quote after no name opens nothing', () => {
    expect(found('#EXT-X-A:="x,URI=b.key"')).toEqual(['b.key"']);
});

test('a value that ends in an equals sign is closed by the quote a comma or a blank follows', () => {
    for (const rest of [',B="c"', ' B="c"', '']) {
        expect(found(`#EXT-X-A:URI="a="${rest}`), rest).toEqual(['a=']);
    }
    // The quote after it opens the value of another.
    expect(found('#EXT-X-A:URI="a,NAME="b"')).toEqual(['a']);
    expect(found('#EXT-X-A:URI=""B="c"')).toEqual([]);
});

test('the lines are counted to the last that is there', () => {
    const kind = (text: string, lines: number): unknown => {
        try {
            readEvery(text, new Options({ limits: new Limits().lines(lines) }));
            return undefined;
        } catch (error) {
            return (error as { kind?: unknown }).kind;
        }
    };
    expect([kind('a.ts\n', 1), kind('a.ts\n', 0)]).toEqual([undefined, 'too_many_lines']);
    expect([kind('', 1), kind('', 0)]).toEqual([undefined, 'too_many_lines']);
});

test('what was found prints by its name and how many there are', () => {
    expect(inspect(readEvery('a.ts'))).toBe('Every { addresses: 1 }');
});
