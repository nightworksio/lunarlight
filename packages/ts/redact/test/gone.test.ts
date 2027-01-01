// A value that goes on over a line whose end is gone with a known value, as the line after it is
// then of the same line.
import { expect, test } from 'vitest';

import { Redactor } from '../src/index.ts';
import { MOST_HELD_BYTES } from '../src/rules.ts';
import { known, streamed, utf8, whole } from './texts.ts';

test('what is glued to a value goes past the end of a line that is gone', () => {
    const redactor = new Redactor({ known: known('x\ny') });
    for (const [text, expected] of [
        // To a string, to a word, and to a word that may be the key of what is after it.
        ['password=":"x\nyab cd', 'password="[REDACTED]"[REDACTED] cd'],
        ['password: #\\x\nyab cd', 'password: [REDACTED]'],
        ['token=>x\ny: abc def', 'token=>[REDACTED]'],
        // What a string that is glued to one is, and what a command is given.
        ['{"password":;\'x\ny\'\\,12', '{"password":[REDACTED]'],
        ['password=$(x\ny<<<"ab" cd', 'password=[REDACTED]'],
        ['password=$(x\ny<<<"ab', 'password=[REDACTED]'],
    ] as const) {
        expect(whole(redactor, text)[0], text).toBe(expected);
    }
});

test('a # after the word `pass` may be a note, with the value below it', () => {
    const redactor = new Redactor();
    expect(redactor.text('pass: #word\n  hunter2')).toBe('pass: #word\n  [REDACTED]');
    expect(redactor.text('pass: word\n  hunter2')).toBe('pass: word\n  hunter2');
});

test('a number a marker is written between quotes for is let go of with a word that stands in', () => {
    const line = `${'QUJD'.repeat(500)}\n`;
    const held = Math.floor(MOST_HELD_BYTES / line.length);
    const text = `{"password":12}\n${line.repeat(held + 2)}`;
    const [out] = streamed(new Redactor().stream(), [utf8(text)]);
    const stoodIn = '[REDACTED]\n'.repeat(2);
    expect(out).toBe(`{"password":"[REDACTED]"}\n${stoodIn}${line.repeat(held)}`);
});
