// The words that the marker stands in for, in the lines of a body past what a stream holds.
import { expect, test } from 'vitest';

import { Redactor } from '../src/index.ts';
import { MOST_HELD_BYTES } from '../src/rules.ts';
import { chunks, joined, known, streamed, utf8 } from './texts.ts';

const line = `${'QUJD'.repeat(500)}\n`;
const lines = (text: string) => text.split(/(?<=\n)/u).map(utf8);

test('a word let go of after the rest of a known value is the marker, as what is beside it is', () => {
    // The rest of the line is let go of from past the value, and each marker in it is told from the
    // words beside it by where it stands in what is written.
    const redactor = new Redactor({ known: known('two\nab', 'hunter2') });
    for (const [beside, marked, rule] of [
        ['hunter2', '[REDACTED]', { known: 2 }],
        ['"password":12345', '"password":"[REDACTED]"', { 'key:password': 1, known: 1 }],
    ] as const) {
        const text = `two\nab ${beside} ${line}${line.repeat(39)}`;
        expect(streamed(redactor.stream(), lines(text)), beside).toEqual([
            `[REDACTED] ${marked} [REDACTED]\n${'[REDACTED]\n'.repeat(6)}${line.repeat(33)}`,
            { ...rule, overlong: 7 },
        ]);
    }
});

test('a word that something is glued to is let go of for itself alone', () => {
    const answer = streamed(new Redactor().stream(), lines(`log:${line.repeat(40)}`));
    expect(answer).toEqual([`log:${'[REDACTED]\n'.repeat(8)}${line.repeat(32)}`, { overlong: 8 }]);
});

test('an end that is held with a body after it still ends its key', () => {
    const body = 'QUJD'.repeat(MOST_HELD_BYTES / 12);
    const end = joined('-----END PRIV<>ATE KEY-----');
    const text = `${end}${body}\n${body}\n${end}${body}\n${body}\n`;
    expect(streamed(new Redactor().stream(), chunks(utf8(text), 1_000))).toEqual([
        `${end}[REDACTED]\n[REDACTED]${body}\n${body}\n`,
        { overlong: 1, 'shape:private_key': 1 },
    ]);
});
