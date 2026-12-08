// What this package answers for a vector of `vectors/yaml/`, here and inside workerd, as the Rust
// crate's `tests/vectors.rs` describes them.

import { type Fields, fields, text } from '../../tools/vectors.ts';
import { type Node, type Options, read, readAll, Sequence, YamlError } from '../src/index.ts';
import { float } from './float.ts';

/** The largest integer every reader of JSON reads exactly. */
const SAFE = 2n ** 53n - 1n;

/** What this package answers for `input`, whose kind is the first directory of its case. */
export function answer(input: Fields): unknown {
    const { kind, text: written, limits } = fields(input, ['kind', 'text', 'limits']);
    const options: Options =
        limits === undefined ? {} : fields(limits, ['bytes', 'depth', 'values']);
    const yaml = text(written);
    switch (kind) {
        case 'read':
            return value(read(yaml, options).root());
        case 'stream':
        case 'suite':
            return readAll(yaml, options).map((document) => value(document.root()));
        case 'where':
            try {
                return { read: value(read(yaml, options).root()) };
            } catch (error) {
                if (!(error instanceof YamlError)) {
                    throw error;
                }
                return { error: error.kind, at: error.at, line: error.line };
            }
        default:
            throw new TypeError(`no kind of case ${String(kind)}`);
    }
}

/**
 * The value of `root`, as a vector writes one. A walk of its own, with a list of what is still to
 * write, as a caller that does not trust the depth would walk it.
 */
function value(root: Node): unknown {
    type Step =
        | { readonly write: Node }
        | { readonly sequence: number }
        | { readonly mapping: readonly string[] };
    const steps: Step[] = [{ write: root }];
    const written: unknown[] = [];
    for (let step = steps.pop(); step !== undefined; step = steps.pop()) {
        if ('sequence' in step) {
            written.push(written.splice(written.length - step.sequence));
        } else if ('mapping' in step) {
            const values = written.splice(written.length - step.mapping.length);
            written.push(Object.fromEntries(step.mapping.map((key, at) => [key, values[at]])));
        } else {
            const held = step.write.value();
            if (typeof held === 'bigint') {
                written.push(
                    held >= -SAFE && held <= SAFE ? Number(held) : { $integer: String(held) },
                );
            } else if (typeof held === 'number') {
                written.push(float(held));
            } else if (held === null || typeof held !== 'object') {
                written.push(held);
            } else if (held instanceof Sequence) {
                steps.push(
                    { sequence: held.length },
                    ...held
                        .items()
                        .reverse()
                        .map((write) => ({ write })),
                );
            } else {
                const members = held.members();
                const keys = members.map(([key]) => key.name());
                if (keys.some((key) => key.startsWith('$'))) {
                    throw new TypeError("a vector's document has a key that starts with `$`");
                }
                steps.push({ mapping: keys }, ...members.reverse().map(([, write]) => ({ write })));
            }
        }
    }
    return written.pop();
}
