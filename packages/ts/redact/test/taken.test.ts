import { lossy } from '@nightworksio/lunarlight-shared';
import { expect, test } from 'vitest';

import { Redactor, shapes } from '../src/index.ts';
import { listed } from '../src/keys.ts';
import { Rules } from '../src/rules.ts';
import { Spared } from '../src/spared.ts';
import { Compiled } from '../src/shape.ts';
import { type Mark, Places, longest, shownWith } from '../src/taken.ts';
import { parts } from './rust.ts';
import { joined, known, utf8 } from './texts.ts';

/** Rules that spare nothing. */
const unspared = new Spared(undefined, []);

const mark = (start: number, end: number, taken: boolean): Mark => ({
    start,
    end,
    order: 2,
    taken,
    shown: 'open',
    value: { end, part: false },
});

/** The ranges that the markers in the text as it reads now stand for. */
const ranges = (places: Places) => places.taken().map(({ given }) => given);

const taken = (redactor: Redactor, text: string): string[] =>
    redactor.taken(text).map((secret) => secret.expose());

test('what is kept is placed in the text as it was given', () => {
    // `ab secret cd`, of which `secret cd` is written, as `[X] cd`, then that read as `[X] [X]`, and
    // of that, what is after the first marker.
    const places = new Places(12);
    places.after(3);
    places.read([mark(0, 6, true)], 9, () => 3);
    expect(places.kept()).toEqual([{ now: [3, 6], given: [9, 12] }]);
    places.read([mark(0, 3, false), mark(4, 6, true)], 6, () => 3);
    expect(places.kept()).toEqual([{ now: [3, 4], given: [9, 10] }]);
    places.after(3);
    expect(places.kept()).toEqual([{ now: [0, 1], given: [9, 10] }]);
    expect(places.taken()).toEqual([{ given: [10, 12], order: 2 }]);
});

test('a marker stands for what it took through every reading', () => {
    // `ab secret cd` read as `ab [X] cd`, then `ab [X] cd` read as `[X]`, the whole of it, where a
    // marker of three bytes stands.
    const places = new Places(12);
    places.read([mark(3, 9, true)], 12, () => 3);
    expect(ranges(places)).toEqual([[3, 9]]);
    places.read([mark(0, 9, true)], 9, () => 3);
    expect(ranges(places)).toEqual([[0, 12]]);
});

test('a place is of the rule its marker is counted for, through every reading', () => {
    const places = new Places(12);
    places.read([{ ...mark(3, 9, true), order: 5 }], 12, () => 3);
    places.read([{ ...mark(0, 1, true), order: 7 }, mark(3, 6, false)], 9, () => 3);
    expect(places.taken()).toEqual([
        { given: [0, 1], order: 7 },
        { given: [3, 9], order: 5 },
    ]);
});

test('the longest text a mark starts with says what its marker is drawn from', () => {
    const [short, long] = [
        { end: 3, part: true },
        { end: 5, part: false },
    ];
    expect(longest(short, long)).toBe(long);
    expect(longest(long, short)).toBe(long);
    expect(longest(long, { end: 5, part: true })).toEqual({ end: 5, part: true });
    expect(longest({ end: 5, part: true }, long)).toEqual({ end: 5, part: true });
    expect(longest(long, long)).toEqual(long);
});

test('a marker that was there is no place of its own', () => {
    // `[X] a secret` read as `[X] a [X]`, the first written back.
    const places = new Places(12);
    places.read([mark(0, 3, false), mark(6, 12, true)], 12, () => 3);
    expect(ranges(places)).toEqual([[6, 12]]);
    // And then `[X] a [X]` as `[X][X]`, its middle taken.
    places.read([mark(0, 3, false), mark(3, 6, true), mark(6, 9, false)], 9, () => 3);
    expect(ranges(places)).toEqual([
        [3, 6],
        [6, 12],
    ]);
});

test('a mark that starts inside a marker stands from where what that marker took starts', () => {
    // `ab secret cd` read as `ab [X] cd`, then from the `X` on taken as `ab [[X]`: the `[` kept
    // still stands for the secret, and the new marker for it and all after.
    const places = new Places(12);
    places.read([mark(3, 9, true)], 12, () => 3);
    places.read([mark(4, 9, true)], 9, () => 3);
    expect(ranges(places)).toEqual([
        [3, 9],
        [3, 12],
    ]);
});

test('a mark past every piece stands where it is', () => {
    // An empty text read once has no pieces, so an empty mark at its end is past all of them.
    const places = new Places(0);
    places.read([], 0, () => 3);
    places.read([mark(0, 0, true)], 0, () => 3);
    expect(ranges(places)).toEqual([[0, 0]]);
});

test('markers side by side are two places', () => {
    const places = new Places(4);
    places.read([mark(0, 2, true), mark(2, 4, true)], 4, () => 5);
    expect(ranges(places)).toEqual([
        [0, 2],
        [2, 4],
    ]);
});

test('a marker read again as it was stands for what it stood for, once', () => {
    const places = new Places(4);
    places.read([mark(0, 2, true), mark(2, 4, true)], 4, () => 5);
    places.read([mark(5, 10, false)], 10, () => 5);
    expect(ranges(places)).toEqual([
        [0, 2],
        [2, 4],
    ]);
});

test('what is kept of a reading is followed through the next', () => {
    // `ab secret cd` read as `ab [X] cd`, then as `[X]b [X] cd`, and then its `c` taken.
    const places = new Places(12);
    places.read([mark(3, 9, true)], 12, () => 3);
    places.read([mark(0, 1, true)], 9, () => 3);
    places.read([mark(9, 10, true)], 11, () => 3);
    expect(ranges(places)).toEqual([
        [0, 1],
        [3, 9],
        [10, 11],
    ]);
});

test('a mark that starts right after a marker stands from where what follows it starts', () => {
    // `ab secret cd` read as `ab [X] cd`, then ` c` taken.
    const places = new Places(12);
    places.read([mark(3, 9, true)], 12, () => 3);
    places.read([mark(6, 8, true)], 9, () => 3);
    expect(ranges(places)).toEqual([
        [3, 9],
        [9, 11],
    ]);
});

test('what is taken is what each marker stands for', () => {
    const standard = new Redactor({ known: known('hunter2') });
    const text = joined(
        'GET /token/Zq3vR8kT2pW<>5nY7mB4x?token=s3cr3t&x=1 [REDACTED] password: hunter2',
    );
    expect(taken(standard, text)).toEqual(['Zq3vR8kT2pW5nY7mB4x', 's3cr3t', 'hunter2']);
    expect(taken(standard, 'an ordinary line [REDACTED]')).toEqual([]);
    expect(String(standard.taken(text)[0])).not.toContain('Zq3v');
});

test('a quoted marker read again is one place', () => {
    // `ab1cd` read as `ab"[REDACTED]"cd`, then read again where a rule takes the `a` and the marker
    // within the quotes is a wall.
    const places = new Places(5);
    places.read([mark(2, 3, true)], 5, () => 12);
    expect(ranges(places)).toEqual([[2, 3]]);
    places.read([mark(0, 1, true), mark(3, 13, false)], 16, () => 3);
    expect(ranges(places)).toEqual([
        [0, 1],
        [2, 3],
    ]);
});

test('a reading that takes a marker from its first byte keeps what is left of it apart', () => {
    // `ab12` read as `ab[X1]`, then read again where a rule takes `ab[` and the marker is cut.
    const places = new Places(4);
    places.read([mark(2, 4, true)], 4, () => 5);
    places.read([mark(0, 3, true)], 7, () => 3);
    expect(ranges(places)).toEqual([
        [0, 4],
        [2, 4],
    ]);
});

test('a marker that ends where the next is taken is copied without the next', () => {
    const places = new Places(6);
    places.read([mark(0, 2, true), mark(2, 4, true)], 6, () => 5);
    places.read([mark(0, 5, false), mark(5, 12, true)], 12, () => 3);
    expect(ranges(places)).toEqual([
        [0, 2],
        [2, 6],
    ]);
});

test('what a later reading takes with a marker is taken whole', () => {
    const redactor = new Redactor({ keys: {}, shapes: [{ name: 'end', pattern: 'x$' }] });
    expect(taken(redactor, 'ok\naxx\nok')).toEqual(['x', 'x']);
    expect(taken(redactor, `ok\na${'x'.repeat(9)}\nok`)).toEqual([`a${'x'.repeat(9)}`]);
});

test('a known value that overlaps another is taken with it', () => {
    const redactor = new Redactor({ known: known('abcd', 'cdef') });
    expect(taken(redactor, 'x abcdef y abcd')).toEqual(['abcdef', 'abcd']);
});

// Writing the marker in place of each range taken, in the text as it was given, writes what the
// rules do, whatever is in the text.
test('the text with a marker for each range taken is the redacted text', () => {
    const rules = new Rules(
        '[X]',
        known('hunter2', '[X]a'),
        listed({ sets: ['credentials'] }),
        shapes.map((shape) => new Compiled(shape)),
        false,
        unspared,
    );
    const firsts = ['', ...parts()];
    for (const first of firsts) {
        for (const second of parts()) {
            const part = first + second;
            const text = utf8(`${part} hunter2 [X]\n${part}`);
            let written = '';
            let at = 0;
            for (const {
                given: [start, end],
            } of rules.taken(text)) {
                written += `${lossy(text.subarray(at, start))}[X]`;
                at = end;
            }
            written += lossy(text.subarray(at));
            const redacted = rules.redacted(text, 0, new Map());
            expect(written, part).toBe(redacted ? lossy(redacted) : lossy(text));
        }
    }
});

test('a mark is named where every named value in it has the one name', () => {
    const [one, two] = [utf8('[REDACTED:ONE]'), utf8('[REDACTED:TWO]')];
    expect(shownWith('open', 'open')).toBe('open');
    expect(shownWith('open', one)).toBe(one);
    expect(shownWith(one, 'open')).toBe(one);
    expect(shownWith(one, one)).toBe(one);
    expect(shownWith(one, two)).toBe('plain');
    expect(shownWith(one, 'plain')).toBe('plain');
    expect(shownWith('plain', one)).toBe('plain');
    expect(shownWith('plain', 'open')).toBe('plain');
});

test('each marker is as long as it is written', () => {
    // `a xx b yy` read as `a [X:LONG] b [X]`, and then that as `[X]`, the whole of it.
    const places = new Places(9);
    places.read([mark(2, 4, true), mark(7, 9, true)], 9, ({ start }) => (start === 2 ? 8 : 3));
    expect(ranges(places)).toEqual([
        [2, 4],
        [7, 9],
    ]);
    places.read([mark(0, 16, true)], 16, () => 3);
    expect(ranges(places)).toEqual([[0, 9]]);
});
