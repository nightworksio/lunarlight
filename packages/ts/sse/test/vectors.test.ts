import { expect, test } from 'vitest';

import { failures } from '../../tools/vectors.ts';
import { answer } from './answer.ts';
import { cases } from './cases.ts';

test('every vector of parse/ and write/ is answered', async () => {
    const all = cases();
    expect(all.length).toBeGreaterThanOrEqual(100);
    expect(await failures(all, answer)).toEqual([]);
});

test('an input this runner does not know is refused', () => {
    expect(() => answer({ kind: 'guess' })).toThrow('no kind of case guess');
    expect(() => answer({ kind: 'parse' })).toThrow('give stream or stream_base64');
    expect(() => answer({ kind: 'write', more: 1 })).toThrow('does not know how to answer more');
});
