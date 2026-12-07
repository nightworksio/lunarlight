import { expect, test } from 'vitest';

import { failures } from '../../tools/vectors.ts';
import { answer } from './answer.ts';
import { cases } from './cases.ts';

test('every vector is answered', async () => {
    const all = cases();
    expect(all.length).toBeGreaterThanOrEqual(40);
    expect(await failures(all, answer)).toEqual([]);
});

test('an input this runner does not know is refused', () => {
    expect(() => answer({ kind: 'discord', steps: [], more: 1 })).toThrow(
        'does not know how to answer more',
    );
    expect(() => answer({ kind: 'guess', steps: [] })).toThrow('no platform guess');
    expect(() => answer({ kind: 'discord', steps: [{ at_ms: 0 }] })).toThrow(
        'a Discord step this runner does not know',
    );
    expect(() => answer({ kind: 'slack', steps: [{ at_ms: 0 }] })).toThrow(
        'a Slack step this runner does not know',
    );
    expect(() => answer({ kind: 'slack', steps: [{ at_ms: '0' }] })).toThrow('"0" is no number');
});
