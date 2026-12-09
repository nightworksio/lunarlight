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

/**
 * Every table of the Rust crate of `component`, by the name of its constant: what a unit test of
 * the crate writes into `tables.json`, and fails on when the file is not what they are. Reading
 * them from there keeps a package from drifting from the crate, without reading the Rust source.
 */
export function tables(component: string): Readonly<Record<string, unknown>> {
    return JSON.parse(source(`crates/lunarlight-${component}/tables.json`)) as Record<
        string,
        unknown
    >;
}
