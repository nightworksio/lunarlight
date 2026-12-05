import { existsSync, globSync, readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';

import { type Vector, vector } from './vectors.ts';

const here = join(import.meta.dirname, '..');

/** The directory of the repository: the one above that holds the vectors. */
export const repository: string = above(here);

function above(directory: string): string {
    // Not a fixed number of steps up, because the mutants run in a copy that is further down.
    return existsSync(join(directory, 'vectors/README.md'))
        ? directory
        : above(join(directory, '..'));
}

/** Every package, by its component. */
export const components: readonly string[] = globSync('*/package.json', { cwd: here })
    .map(dirname)
    .sort();

/** Every vector of `component`, by reading its directory, so that none is left off a list. */
export function vectorsOf(component: string): Vector[] {
    const directory = join(repository, 'vectors', component);
    const found = globSync('**/*.json', { cwd: directory })
        .sort()
        .map((path) => vector(path, readFileSync(join(directory, path), 'utf8')));
    if (found.length === 0) {
        throw new Error(`${directory} holds no vector`);
    }
    return found;
}

/** The text of a file of the repository. */
export function source(path: string): string {
    return readFileSync(join(repository, path), 'utf8');
}
