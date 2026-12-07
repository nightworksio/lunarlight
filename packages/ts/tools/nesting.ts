// The two inputs of the redact vectors that stand for a value too large to write out: `nested`, a
// value within so many lists or objects, and `repeated`, a list of one value so many times. Each is
// built, and the answer is described again the way the vector wrote it, for the pure TypeScript
// runner and the one of the wasm module alike. `deep` is a value within lists and objects in turn,
// for the tests that hand one to the package's own code and to the module.
import { type Fields, fields, optional, sorted } from './vectors.ts';

/** A value within `levels` lists or objects, and under the name `under` where one is given. */
export interface Nesting {
    readonly levels: number;
    readonly lists: boolean;
    readonly value: unknown;
    readonly under: string | undefined;
}

/** The `nested` input `given`. */
export function nesting(given: unknown): Nesting {
    const { levels, within, value, under } = fields(given, ['levels', 'within', 'value', 'under']);
    if (within !== 'list' && within !== 'object') {
        throw new TypeError(
            `a value is nested within list or object, not ${JSON.stringify(within)}`,
        );
    }
    return { levels: count(levels), lists: within === 'list', value, under: optional(under) };
}

/** The value `given` stands for. */
export function nest({ levels, lists, value, under }: Nesting): unknown {
    let nested = value;
    for (let level = 0; level < levels; level++) {
        nested = lists ? [nested] : { a: nested };
    }
    return under === undefined ? nested : { [under]: nested };
}

/** `inner` within `levels` lists and objects in turn, a list first. */
export function deep(levels: number, inner: unknown = 1): unknown {
    let value = inner;
    for (let level = 0; level < levels; level++) {
        value = level % 2 === 0 ? [value] : { a: value };
    }
    return value;
}

/** `answer`, described as `given` was. */
export function described(given: Nesting, answer: unknown): unknown {
    let value = answer;
    if (given.under !== undefined) {
        const only = fields(value);
        same(Object.keys(only), [given.under], 'the answer is under another name');
        value = only[given.under];
    }
    let levels = 0;
    for (;;) {
        const inner = within(value, given.lists);
        if (inner === undefined) {
            break;
        }
        value = inner[0];
        levels++;
    }
    return {
        ...(given.under === undefined ? {} : { under: given.under }),
        levels,
        within: given.lists ? 'list' : 'object',
        value,
    };
}

/** What a list of one item, or an object of the one field `a`, holds. */
function within(value: unknown, lists: boolean): [unknown] | undefined {
    if (lists) {
        return Array.isArray(value) && value.length === 1 ? [value[0]] : undefined;
    }
    if (typeof value !== 'object' || value === null || Array.isArray(value)) {
        return undefined;
    }
    const names = Object.keys(value);
    return names.length === 1 && names[0] === 'a' ? [(value as Fields)['a']] : undefined;
}

/**
 * The list the `repeated` input `given` stands for, whose items are one and the same value:
 * JavaScript holds one list or object in many places, and it is read in each.
 */
export function repeat(given: unknown): unknown[] {
    const { times, value } = fields(given, ['times', 'value']);
    return Array.from({ length: count(times) }, () => value);
}

/** `answer`, a list of equal items, described as what it was given as. */
export function repeated(answer: unknown): unknown {
    if (!Array.isArray(answer) || answer.length === 0) {
        throw new TypeError('the answer is no list of items');
    }
    const items: readonly unknown[] = answer;
    const first = sorted(items[0]);
    if (items.some((item) => sorted(item) !== first)) {
        throw new Error('the items differ');
    }
    return { times: items.length, value: items[0] };
}

function count(given: unknown): number {
    if (!Number.isSafeInteger(given) || (given as number) < 0) {
        throw new TypeError(`${JSON.stringify(given)} is no count`);
    }
    return given as number;
}

/** Throws `otherwise` where `one` and `other` differ. */
export function same(one: unknown, other: unknown, otherwise: string): void {
    if (sorted(one) !== sorted(other)) {
        throw new Error(`${otherwise}: ${sorted(one)} and not ${sorted(other)}`);
    }
}
