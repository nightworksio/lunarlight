import { expect, test } from 'vitest';

import { failures } from '../../tools/vectors.ts';
import { answer, places } from './answer.ts';
import { cases } from './cases.ts';

test('every vector of robots/, sitemap/read/ and sitemap/write/ is answered', async () => {
    const all = cases();
    for (const kind of ['robots', 'sitemap/read', 'sitemap/write']) {
        expect(all.some(({ input }) => input['kind'] === kind)).toBe(true);
    }
    expect(await failures(all, answer, places)).toEqual([]);
});

test('an input this runner does not know is refused', () => {
    expect(() => answer({ kind: 'guess' })).toThrow('no kind of case guess');
    expect(() => answer({ kind: 'robots', text: '', agent: 'a', paths: [], more: 1 })).toThrow(
        'does not know how to answer more',
    );
    expect(() =>
        answer({ kind: 'robots', text: '', agent: 'a', grouping: 'loose', paths: [] }),
    ).toThrow('no grouping is called loose');
    expect(() =>
        answer({ kind: 'robots', text: '', agent: 'a', paths: [], limits: { steps: '1' } }),
    ).toThrow('"1" is no number');
    expect(() => answer({ kind: 'sitemap/read' })).toThrow('a sitemap is a text or base64');
    expect(() => answer({ kind: 'sitemap/read', base64: 'a' })).toThrow('a is no base64');
    expect(() => answer({ kind: 'sitemap/write', entries: [{ loc: 1 }] })).toThrow('1 is no text');
});
