import { expect, test } from 'vitest';

import { failures } from '../../tools/vectors.ts';
import { answer, places } from './answer.ts';
import { cases } from './cases.ts';

test('every vector is answered', async () => {
    const all = cases();
    expect(all.length).toBeGreaterThanOrEqual(232);
    expect(await failures(all, answer, places)).toEqual([]);
});

test('an input this runner does not know is refused', () => {
    expect(() => answer({ kind: 'guess' })).toThrow('no kind of case guess');
    expect(() => answer({ kind: 'cdp/command', id: 1, method: 'm', params: {}, more: 1 })).toThrow(
        'does not know how to answer more',
    );
    expect(() =>
        answer({ kind: 'bidi/command', id: 1, session: 'S', method: 'm', params: {} }),
    ).toThrow('BiDi names no session');
    expect(() => answer({ kind: 'cdp/tree', frame: '{"method":"m"}' })).toThrow(
        'the frame is no reply',
    );
    const plan = { urls: ['https://a.example/'] };
    expect(() => answer({ kind: 'shots/cdp', plan, steps: [{ at_ms: 0 }] })).toThrow(
        'a step this runner does not know',
    );
});
