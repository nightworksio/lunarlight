// The vectors of `vectors/messageformat/` this package answers, with what is asked of each message
// that is written in its input: a message's answer has what is asked of it, and the answer is
// handed the input alone.
import { vectorsOf } from '../../tools/files.ts';
import { type Vector, fields, list } from '../../tools/vectors.ts';

/**
 * Every vector but those of `placeholder/`, which the crate alone reads, each message that is
 * written with what its answer is expected to have.
 */
export function cases(): Vector[] {
    const ours = vectorsOf('messageformat').filter(({ path }) => !path.startsWith('placeholder/'));
    return ours.map(({ path, input, expect }) => {
        if (input['format'] === undefined) {
            return { path, input, expect };
        }
        const expected = list(fields(expect)['ok']);
        const format = list(input['format']).map((one, at) => ({
            ...fields(one),
            expected: expected[at],
        }));
        return { path, expect, input: { ...input, format } };
    });
}
