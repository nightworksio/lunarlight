// What a log, a clone or a serialiser that walks an object's own properties sees of one of this
// package's types, which may hold a token.
import { inspect } from 'node:util';

/**
 * `one`'s entries, a spread of it, a clone and `one` itself, each inspected to the end and written
 * as JSON: everything that reaches what an object holds by walking its own properties.
 */
export function walked(one: object): string {
    const spread: object = { ...one };
    return [Object.entries(one), spread, structuredClone(one), one]
        .flatMap((walk) => [inspect(walk, { depth: null }), JSON.stringify(walk)])
        .join('\n');
}
