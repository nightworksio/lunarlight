import { expect, test } from 'vitest';

import { vectorsOf } from '../../tools/files.ts';
import { failures } from '../../tools/vectors.ts';
import { answer } from './answer.ts';

test('every vector is answered', async () => {
    const vectors = vectorsOf('prose');
    expect(vectors.length).toBeGreaterThanOrEqual(29);
    expect(await failures(vectors, answer)).toEqual([]);
});

test('a vector holds one key of texts and the thresholds it sets', () => {
    expect(answer({ texts: ['ok', 'user_id'] })).toEqual({
        ok: 'prose',
        user_id: 'identifier:snake',
    });
    expect(answer({ texts: ['ok'], thresholds: { least_letters: 3 } })).toEqual({ ok: 'other' });
    expect(
        answer({
            built: [
                [
                    ['%', 1],
                    ['Y', 1],
                ],
                [['ab', 2]],
            ],
        }),
    ).toEqual(['pattern:date', 'prose']);
});

test('a vector that asks for both, for neither or for something else is refused', () => {
    const both = 'a vector holds `texts` or `built`, and not both';
    expect(() => answer({ texts: [], built: [] })).toThrow(both);
    expect(() => answer({})).toThrow(both);
    expect(() => answer({ text: ['ok'] })).toThrow('does not know how to answer text');
    expect(() => answer({ texts: ['ok'], thresholds: { letters: 3 } })).toThrow(
        'does not know how to answer letters',
    );
    expect(() => answer({ texts: [1] })).toThrow('1 is no text');
});
