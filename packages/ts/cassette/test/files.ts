// The vectors of `vectors/cassette`, each with the text of the file it names in place of its path,
// so that what answers them reads no file: a Worker reads none.
import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';

import { repository, vectorsOf } from '../../tools/files.ts';
import { type Vector, fields } from '../../tools/vectors.ts';

/** Every vector of `vectors/cassette`, with each file it names read. */
export function vectors(): Vector[] {
    return vectorsOf('cassette').map((vector) => {
        const { file } = fields(vector.input);
        if (typeof file !== 'string') {
            return vector;
        }
        const named = join(repository, 'vectors/cassette', dirname(vector.path), file);
        return { ...vector, input: { ...vector.input, file: readFileSync(named, 'utf8') } };
    });
}
