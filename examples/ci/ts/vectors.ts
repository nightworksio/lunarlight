// The fixture's vector runner, written from Lunarlight's vectors/README.md
// alone, as a project that holds its own code to its vectors writes one:
//
//     node vectors.ts <vectors directory> <component> [<part>...]
//
// It answers every case below the component's directory, or below each
// part's, with `add`, and writes a line of JSON for each. Its exit status is
// 0 when every case passed, 1 when one failed or there was none, and 2 when
// it could not run.
import { readdirSync, readFileSync, statSync } from 'node:fs';
import { join, relative, sep } from 'node:path';
import { isDeepStrictEqual } from 'node:util';

import { add } from './src/add.ts';

/** Every `.json` file below `directory`, read from it as it is, passing over
 * each file and directory whose name begins with `.`. */
function collect(directory: string, found: string[]): void {
    for (const name of readdirSync(directory)) {
        if (name.startsWith('.')) {
            continue;
        }
        const path = join(directory, name);
        if (statSync(path).isDirectory()) {
            collect(path, found);
        } else if (name.endsWith('.json')) {
            found.push(path);
        }
    }
}

/** Whether `value` is a JSON object. */
function isObject(value: unknown): value is Record<string, unknown> {
    return typeof value === 'object' && value !== null && !Array.isArray(value);
}

/** Why the case at `path` failed: not in the format, not of the one kind
 * `add` answers, or not answered as its `expect` says; nothing where it
 * passed. */
function answer(component: string, name: string, path: string): string | undefined {
    let vector: unknown;
    try {
        vector = JSON.parse(readFileSync(path, 'utf8'));
    } catch (error) {
        return `not JSON: ${String(error)}`;
    }
    if (!isObject(vector)) {
        return 'a vector is an object';
    }
    const keys = Object.keys(vector).sort().join(', ');
    if (keys !== 'case, component, expect, input') {
        return `its keys are ${keys}, not component, case, input and expect`;
    }
    if (vector.component !== component || vector.case !== name) {
        return 'its component or its case is not its path';
    }
    if (!name.startsWith('sum/')) {
        return 'add answers the kind sum alone';
    }
    const input = vector.input;
    if (!isObject(input) || Object.keys(input).sort().join(', ') !== 'a, b') {
        return 'the input of a sum is an object of a and b';
    }
    const { a, b } = input;
    if (typeof a !== 'number' || typeof b !== 'number' || !Number.isSafeInteger(a) || !Number.isSafeInteger(b)) {
        return 'a and b are integers';
    }
    let answered: unknown;
    try {
        answered = { ok: { sum: add(a, b) } };
    } catch (error) {
        return `add threw: ${String(error)}`;
    }
    if (isDeepStrictEqual(answered, vector.expect)) {
        return undefined;
    }
    return `expected ${JSON.stringify(vector.expect)}, answered ${JSON.stringify(answered)}`;
}

/** The run, as its exit status. */
function main(argv: string[]): number {
    const [directory, component, ...parts] = argv;
    if (directory === undefined || component === undefined) {
        console.error('usage: node vectors.ts <vectors directory> <component> [<part>...]');
        return 2;
    }
    const root = join(directory, component);
    const cases: string[] = [];
    try {
        for (const start of parts.length === 0 ? [root] : parts.map((part) => join(root, part))) {
            collect(start, cases);
        }
    } catch (error) {
        console.error(`vectors: ${String(error)}`);
        return 2;
    }
    cases.sort();
    let passed = cases.length > 0;
    for (const path of cases) {
        const name = relative(root, path).slice(0, -'.json'.length).split(sep).join('/');
        const detail = answer(component, name, path);
        passed &&= detail === undefined;
        const outcome = detail === undefined ? { outcome: 'pass' } : { outcome: 'fail', detail };
        console.log(JSON.stringify({ component, case: name, ...outcome }));
    }
    return passed ? 0 : 1;
}

// The status is set rather than exited with, so what is written to a pipe
// is all written first.
process.exitCode = main(process.argv.slice(2));
