import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';

import { repository, vectorsOf } from '../../tools/files.ts';
import { type Vector, text } from '../../tools/vectors.ts';

const root = join(repository, 'vectors/statement');

/**
 * Every vector, with the file it names handed in as its bytes, and the files they name. A vector
 * that asks about its options alone names none.
 */
export function held(): { readonly vectors: Vector[]; readonly read: Set<string> } {
    const read = new Set<string>();
    const vectors = vectorsOf('statement').map(({ path, input: { file, ...input }, expect }) => {
        if (file === undefined) {
            return { path, expect, input };
        }
        const named = join(dirname(path), text(file));
        read.add(named);
        return {
            path,
            expect,
            input: { ...input, bytes: readFileSync(join(root, named)).toString('base64') },
        };
    });
    return { vectors, read };
}
