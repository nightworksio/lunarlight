// The end of a private key with no beginning before it runs back over the lines of its body.
import { expect, test } from 'vitest';

import { LONGEST_BODY_LINE } from '../src/body.ts';
import { Redactor, shapes } from '../src/index.ts';
import { joined, streamed, utf8, whole as redacted } from './texts.ts';

const BEGIN = joined('-----BEGIN PRIV<>ATE KEY-----');
const END = joined('-----END PRIV<>ATE KEY-----');
/** A full line of a body, and one of just as many letters as a full one has. */
const FULL = 'QUJD'.repeat(16);
const LEAST = 'QUJD'.repeat(10);
/** What a log writes before each line. */
const LOGGED = '2026-12-14T00:00:00Z';

const standard = new Redactor({ marker: '[X]' });

test('an end runs back over lines of as many letters as a full one, and is counted for its shape', () => {
    expect(redacted(standard, `${LEAST}\n${LEAST}\n${END}\n`)).toEqual([
        '[X]\n',
        { 'shape:private_key': 1 },
    ]);
    const last = shapes.filter((shape) => shape.name === 'private_key');
    const others = shapes.filter((shape) => shape.name !== 'private_key');
    const reordered = new Redactor({ marker: '[X]', shapes: [...others, ...last] });
    expect(redacted(reordered, `${FULL}\n${END}\n`)).toEqual(['[X]\n', { 'shape:private_key': 1 }]);
});

test('without the shape no end runs back', () => {
    const text = `${FULL}\n${FULL}\n${END}\n`;
    expect(redacted(new Redactor({ marker: '[X]', shapes: [] }), text)).toEqual([text, {}]);
});

test('only the nearest line may be short, whatever is written before each', () => {
    expect(standard.text(`${FULL}\nQ\n${END}\n`)).toBe('[X]\n');
    const short = `${LOGGED} ${FULL}\n${LOGGED} QUJD\n`;
    expect(standard.text(`${short}${LOGGED} ${FULL}\n${LOGGED} ${END}\n`)).toBe(
        `${short}${LOGGED} [X]\n`,
    );
});

test('a Windows break is one, and a carriage return alone is a break of its own', () => {
    expect(standard.text(`${FULL}\r\n${FULL}\r\n${END}\r\n`)).toBe('[X]\r\n');
    // The empty line between two carriage returns is of no body.
    expect(standard.text(`${FULL}\r\r${FULL}\r${END}\n`)).toBe(`${FULL}\r\r[X]\n`);
});

test('an end runs back no further than the key that was cut short before it', () => {
    expect(standard.text(`${BEGIN}\n${FULL}\nx ${FULL}\nx ${END}\n`)).toBe('[X]x [X]\n');
    // The line that cut it short is the first one the end runs back over. Right below the key, a
    // second reading would take it too, as the key's marker then stands in front of it; with a line
    // between it and the end, the first reading takes that line and leaves no end to run back from.
    expect(standard.text(`${BEGIN}\n${FULL}\nx ${FULL}\nx ${FULL}\nx ${END}\n`)).toBe('[X]x [X]\n');
});

test('an end runs back over no line longer than one of a body', () => {
    const long = 'QUJD'.repeat(LONGEST_BODY_LINE / 4 + 1);
    const most = 'QUJD'.repeat(LONGEST_BODY_LINE / 4);
    expect(standard.text(`${long}\n${FULL}\n${END}`)).toBe(`${long}\n[X]`);
    expect(standard.text(`${most}\n${FULL}\n${END}`)).toBe('[X]');
});

test('in a stream, an end runs back over no line too long to read', () => {
    const stream = (text: string) =>
        streamed(standard.stream({ longestLine: 40 }), [utf8(text)])[0];
    expect(stream(`${FULL}\n${END}\n`)).toBe(`[X]\n${END}\n`);
    // A marker that begins such a line is text like the rest of it, and the key goes on past it.
    expect(stream(`${BEGIN}\n[X]${FULL}\nQUJD\n${END}\nok\n`)).toBe('[X][X]\nok\n');
});
