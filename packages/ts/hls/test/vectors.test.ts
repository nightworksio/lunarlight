import { expect, test } from 'vitest';

import { failures } from '../../tools/vectors.ts';
import { answer } from './answer.ts';
import { cases } from './cases.ts';

test('every vector of read/, rewrite/, every/ and value/ is answered', async () => {
    const all = cases();
    for (const kind of ['read', 'rewrite', 'every', 'value']) {
        expect(all.some(({ input }) => input['kind'] === kind)).toBe(true);
    }
    expect(await failures(all, answer)).toEqual([]);
});

test('an input this runner does not know is refused', () => {
    expect(() => answer({ kind: 'guess' })).toThrow('no kind of case guess');
    expect(() => answer({ kind: 'read', playlist: '#EXTM3U', more: 1 })).toThrow(
        'does not know how to answer more',
    );
    expect(() => answer({ kind: 'read' })).toThrow('a playlist is a text or base64');
    expect(() => answer({ kind: 'read', playlist: '#EXTM3U', playlist_base64: '' })).toThrow(
        'a playlist is a text or base64',
    );
    expect(() => answer({ kind: 'read', playlist_base64: 'a' })).toThrow('a is no base64');
    expect(() => answer({ kind: 'read', playlist: '#EXTM3U', replace: {} })).toThrow(
        '`replace` is for rewrites',
    );
    expect(() => answer({ kind: 'rewrite', playlist: '#EXTM3U' })).toThrow(
        'a rewrite names `replace`',
    );
    expect(() => answer({ kind: 'every', playlist: '' })).toThrow(
        'every address is replaced by `replace`',
    );
    expect(() =>
        answer({
            kind: 'read',
            playlist: '#EXTM3U',
            imported: [
                ['a', '1'],
                ['a', '2'],
            ],
        }),
    ).toThrow('a and 2 are no variable');
    expect(() =>
        answer({ kind: 'read', playlist: '#EXTM3U', limits: { bytes: 1, lines: 1 } }),
    ).toThrow('undefined is no number');
});
