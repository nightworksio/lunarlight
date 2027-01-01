import { expect, test } from 'vitest';

import { failures } from '../../tools/vectors.ts';
import { answer, places } from './answer.ts';
import { cases } from './cases.ts';

test('every vector of vectors/cloudevents/ is answered', async () => {
    const all = cases();
    expect(all).toHaveLength(190);
    expect(await failures(all, answer, places)).toEqual([]);
});

test('an input this runner does not know is refused', () => {
    expect(() => answer({ kind: 'json/guess' })).toThrow('no kind of case json/guess');
    expect(() => answer({ kind: 'json/read', document: '{}', more: 1 })).toThrow(
        'does not know how to answer more',
    );
    expect(() => answer({ kind: 'http/write', mode: 'whim', events: [] })).toThrow('no mode whim');
    expect(() => answer({ kind: 'http/write', mode: 'binary', events: [] })).toThrow(
        'one event in the mode binary',
    );
});
