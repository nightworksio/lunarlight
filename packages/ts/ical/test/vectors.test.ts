import { expect, test } from 'vitest';

import { failures } from '../../tools/vectors.ts';
import { answer, places } from './answer.ts';
import { cases } from './cases.ts';

test('every vector of every kind is answered', async () => {
    const all = cases();
    for (const part of [
        'fold/',
        'escape/',
        'unescape/',
        'read/',
        'events/',
        'write/',
        'rule/',
        'expand/',
        'vtimezone/',
        'freebusy/',
        'alarm/',
        'busy/',
    ]) {
        expect(all.some(({ path }) => path.startsWith(part))).toBe(true);
    }
    expect(await failures(all, answer, places)).toEqual([]);
});

test('an input this runner does not know is refused', () => {
    expect(() => answer({ kind: 'guess' })).toThrow('no kind of case guess');
    expect(() => answer({ kind: 'fold', line: 'a', more: 1 })).toThrow(
        'does not know how to answer more',
    );
    expect(() => answer({ kind: 'read' })).toThrow('a file is a text or base64');
    expect(() => answer({ kind: 'read', text: 'a', limits: { bytes: '1' } })).toThrow(
        '"1" is no number',
    );
    expect(() => answer({ kind: 'write', product: 'p', properties: [{ name: 'X' }] })).toThrow(
        'one of text, texts and raw',
    );
    expect(() =>
        answer({
            kind: 'write',
            product: 'p',
            events: [{ uid: 'u', stamp: '2026-01-01T00:00:00Z', start: { date: 'x' } }],
        }),
    ).toThrow('x is no time');
    expect(() =>
        answer({
            kind: 'write',
            product: 'p',
            events: [{ uid: 'u', stamp: '2026-01-01T00:00:00Z', duration: 'x' }],
        }),
    ).toThrow('x is no length');
});

test('a refusal names its byte and its line, and only where it is anywhere', () => {
    expect(places(new Error('other'))).toEqual({});
    expect(places({ at: 40, line: 3 })).toEqual({ at: 40, line: 3 });
});
