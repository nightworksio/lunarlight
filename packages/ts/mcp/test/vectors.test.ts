import { expect, test } from 'vitest';

import { failures } from '../../tools/vectors.ts';
import { answer, places } from './answer.ts';
import { cases } from './cases.ts';

test('every vector of each kind is answered', async () => {
    const all = cases();
    expect(all.length).toBeGreaterThanOrEqual(270);
    for (const kind of [
        'negotiate',
        'session',
        'exchange',
        'refused',
        'stdio/read',
        'stdio/write',
        'http/judge',
        'http/begins',
        'http/exchange',
        'http/session-id',
        'http/stream',
    ]) {
        expect(all.some(({ input }) => input['kind'] === kind)).toBe(true);
    }
    expect(await failures(all, answer, places)).toEqual([]);
});

test('an input this runner does not know is refused', () => {
    const server = { name: 'acme', version: '1' };
    expect(() => answer({ kind: 'guess' })).toThrow('no kind of case guess');
    expect(() => answer({ kind: 'negotiate', requested: 'a', more: 1 })).toThrow(
        'does not know how to answer more',
    );
    expect(() => answer({ kind: 'refused', server: { ...server, limits: { page: '1' } } })).toThrow(
        '"1" is no number',
    );
    expect(() =>
        answer({ kind: 'session', server, resumed: { revision: '2024-11-05', phase: 'new' } }),
    ).toThrow('2024-11-05: no revision');
    expect(() =>
        answer({ kind: 'session', server, resumed: { revision: '2025-06-18', phase: 'done' } }),
    ).toThrow('no phase done');
    expect(() => answer({ kind: 'session', server, steps: [{ list_changed: 'roots' }] })).toThrow(
        'no list roots',
    );
    expect(() => answer({ kind: 'http/stream', number: 1, steps: [{ expose: false }] })).toThrow(
        'a step of a stream this runner does not know',
    );
});
