import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';

import { repository, vectorsOf } from '../../tools/files.ts';
import type { Vector } from '../../tools/vectors.ts';

const root = join(repository, 'vectors/statement');

/** Every vector, with the file it names handed in as its bytes, and the files they name. */
export function held(): { readonly vectors: Vector[]; readonly read: Set<string> } {
    const read = new Set<string>();
    const vectors = vectorsOf('statement').map(({ path, input: { file, ...input }, expect }) => {
        const named = join(dirname(path), String(file));
        read.add(named);
        return {
            path,
            expect,
            input: { ...input, bytes: readFileSync(join(root, named)).toString('base64') },
        };
    });
    return { vectors, read };
}
