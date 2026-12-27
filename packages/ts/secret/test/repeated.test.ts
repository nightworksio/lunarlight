// A text is a stranger's, and one that is read again for each piece of it costs the square of its
// length. The pieces are those of `vectors/secret/repeated/`, which every language reads.
import { expect, test } from 'vitest';

import { vectorsOf } from '../../tools/files.ts';
import { list, text } from '../../tools/vectors.ts';
import { SecretText, pathWithoutCredentials, withheld, withheldText } from '../src/index.ts';

/**
 * How long a text is, which is read in a small part of {@link LONGEST}, and in many times it once
 * for each piece.
 */
const LONG = 200_000;

/** The longest one text may take, in milliseconds. */
const LONGEST = 5000;

test('a long text is read once, whatever it repeats', { timeout: 120_000 }, () => {
    const pieces = vectorsOf('secret')
        .filter(({ path }) => path.startsWith('repeated/'))
        .flatMap(({ input }) => list(input['repeated']).map(text));
    expect(pieces).not.toEqual([]);
    for (const piece of pieces) {
        for (const front of ['', 'a']) {
            const long = front.repeat(LONG) + piece.repeat(Math.floor(LONG / piece.length));
            const start = performance.now();
            withheld(long);
            withheldText(long);
            SecretText.of(`https://a/${long}`).withoutCredentials();
            pathWithoutCredentials(long);
            expect(performance.now() - start, `${piece} behind ${front}`).toBeLessThan(LONGEST);
        }
    }
});
