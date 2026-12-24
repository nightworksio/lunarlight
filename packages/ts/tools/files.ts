import { globSync, readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';

import { type Vector, vector } from './vectors.ts';

import { repository } from './repository.ts';

export { repository };

const here = join(import.meta.dirname, '..');

/** Every package, by its component. */
export const components: readonly string[] = globSync('*/package.json', { cwd: here })
    .map(dirname)
    .sort();

/**
 * Every entry `component`'s package exports, each as the path below the package's name it is
 * imported by, `''` for its `.` and `/x` for its `./x`, with the source it is built from, under the
 * packages: `.` from `src/index.ts`, and `./x` from `src/x.ts`.
 */
export function entriesOf(component: string): [string, string][] {
    const manifest = JSON.parse(readFileSync(join(here, component, 'package.json'), 'utf8')) as {
        readonly exports?: Readonly<Record<string, unknown>>;
    };
    return Object.keys(manifest.exports ?? { '.': {} }).map((path): [string, string] => [
        path.slice(1),
        join(component, path === '.' ? 'src/index.ts' : `src/${path.slice(2)}.ts`),
    ]);
}

/**
 * The file that marks a directory of vectors the crate alone answers, which says why: a binding or
 * a twin passes over every vector below it.
 */
export const CRATE_ONLY = 'CRATE-ONLY.md';

/**
 * The directories under `directory` marked {@link CRATE_ONLY}, each as the prefix of the paths of
 * the vectors below it: a marker at the top marks every vector, which the empty prefix names.
 */
export function crateOnlyIn(directory: string): string[] {
    return globSync(`**/${CRATE_ONLY}`, { cwd: directory }).map((marker) =>
        dirname(marker) === '.' ? '' : `${dirname(marker)}/`,
    );
}

/**
 * Every vector of `component` a twin answers, by reading its directory, so that none is left off a
 * list, but for those below a directory marked {@link CRATE_ONLY}.
 */
export function vectorsOf(component: string): Vector[] {
    const directory = join(repository, 'vectors', component);
    const crateOnly = crateOnlyIn(directory);
    const found = globSync('**/*.json', { cwd: directory })
        .filter((path) => !crateOnly.some((below) => path.startsWith(below)))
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
 * The runs of the set a table of Unicode's holds, each by its first and last code point: a file of
 * `crates/lunarlight-unicode/data`, or a package's copy of one, whose second line is the set's
 * name and then its runs, `first-last` in hexadecimal or one code point alone.
 */
export function runsOf(table: string): (readonly [number, number])[] {
    return String(table.split('\n')[1])
        .split(' ')
        .slice(1)
        .map((word) => {
            const ends = word.split('-').map((end) => Number.parseInt(end, 16));
            return [Number(ends[0]), Number(ends.at(-1))];
        });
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
