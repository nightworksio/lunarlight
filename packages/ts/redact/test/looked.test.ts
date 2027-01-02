// What a stream keeps of what it has looked through, as the front of what it holds is let go of.
import { expect, test, vi } from 'vitest';

import { Looked, aboveHeld } from '../src/above.ts';
import { Redactor, shapes } from '../src/index.ts';
import { Rules } from '../src/rules.ts';
import { Compiled } from '../src/shape.ts';
import { Spared, withScheme } from '../src/spared.ts';
import { joined, utf8 } from './texts.ts';

test('what is let go of is forgotten, and the rest moves up by it', () => {
    const looked = new Looked();
    // One is held once however often it is found.
    looked.find({ which: 2, range: [14, 15] });
    looked.find({ which: 0, range: [9, 12] });
    looked.find({ which: 1, range: [10, 13] });
    looked.find({ which: 2, range: [14, 15] });
    looked.above = [
        [10, { start: 4 }],
        [16, { start: 10 }],
        [20, { start: 16 }],
    ];
    looked.read = 25;
    looked.ended = 16;
    looked.long = [
        [0, 10],
        [10, 20],
        [24, 30],
    ];
    looked.measured = 31;
    looked.forget(10);
    // What starts right where the rest does is of the rest.
    expect([...looked.found.values()]).toEqual([
        { which: 2, range: [4, 5] },
        { which: 1, range: [0, 3] },
    ]);
    expect(looked.above).toEqual([
        [6, { start: 0 }],
        [10, { start: 6 }],
    ]);
    expect([looked.read, looked.ended]).toEqual([15, 6]);
    expect([looked.long, looked.measured]).toEqual([
        [
            [0, 10],
            [14, 20],
        ],
        21,
    ]);
    // Past what was read, nothing is known of the rest, and it is read from its start.
    looked.forget(22);
    expect([looked.found.size, looked.above, looked.read, looked.ended]).toEqual([0, [], 0, 0]);
    expect([looked.long, looked.measured]).toEqual([[], 0]);
});

test('a line is read for what it is to a body once, from any floor at its start or before it', () => {
    const line = 'QUJD'.repeat(16);
    const text = utf8(`first\n${line}\n`);
    const looked = new Looked();
    const held = aboveHeld(text, 0, text.length, looked);
    expect(held.start).toBe(6);
    expect(held.word?.length).toBe(64);
    for (const floor of [0, 5, 6]) {
        expect(aboveHeld(text, floor, text.length, looked), `${floor}`).toBe(held);
    }
    // From within the line it is another, and what is kept is the whole.
    expect(aboveHeld(text, 8, text.length, looked)).toMatchObject({
        start: 8,
        word: { length: 62 },
    });
    expect(looked.above).toEqual([[text.length, held]]);
    // The line before it is kept in front of it.
    const first = aboveHeld(text, 0, 6, looked);
    expect(looked.above).toEqual([
        [6, first],
        [text.length, held],
    ]);
});

const rules = new Rules(
    '[X]',
    [],
    [],
    shapes.map((shape) => new Compiled(shape)),
    false,
    new Spared(undefined, []),
);
const body = `${'QUJD'.repeat(16)}\n`;
const end = joined('-----END PRIV<>ATE KEY-----');

test('a line that is held is read for an end once it has ended, up to one that holds one', () => {
    for (const [held, ended] of [
        [`${body}${body}QUJD`, 2 * body.length],
        [`${body}${end}${body}${body}`, body.length],
        [`${end}${body}${body}`, 0],
    ] as const) {
        const looked = new Looked();
        rules.spans(utf8(`x y\n${held}`), 4, {}, [], undefined, looked);
        // Nothing is known of the first line where that one holds an end.
        expect(looked.ended, held).toBe(ended === 0 ? 0 : 4 + ended);
    }
});

test('a line that is known to hold no end is not read for one again', () => {
    const text = utf8(`${body}${end}\n`);
    const ends = (ended: number) => {
        const looked = new Looked();
        looked.ended = ended;
        return rules.spans(text, body.length, {}, [], undefined, looked).map(({ start }) => start);
    };
    expect(ends(0)).toEqual([0]);
    expect(ends(text.length)).toEqual([]);
});

test('a word as long as a scheme that shares letters with it is none', () => {
    for (const word of ['Search', 'bravos', 'Banic']) {
        const text = utf8(`${word} T`);
        expect(withScheme(text, [text.length - 1, text.length]), word).toBe(text.length - 1);
    }
});

test('where each part of a text came from is told for the lines of a body alone', () => {
    const places = vi.spyOn(Rules.prototype, 'places');
    const stream = new Redactor().stream();
    stream.push(utf8('a line\npassword=hunter2\n'));
    stream.finish();
    expect(places).toHaveBeenCalledTimes(0);
    places.mockRestore();
});
