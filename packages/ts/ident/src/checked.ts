// What a check of a VAT number answers, and the steps every check is made of.

import type { Kind } from './error.ts';
import { digits } from './text.ts';

/** What is wrong with a number, or nothing where it holds. */
export type Checked = Kind | undefined;

/** `undefined` where the number `holds`, and `kind` where it does not. */
export function so(holds: boolean, kind: Kind): Checked {
    return holds ? undefined : kind;
}

/** Whether `number` is `length` digits. */
export function digitsOf(number: string, length: number): Checked {
    return so(number.length === length, 'length') ?? so(digits(number), 'form');
}

/** Whether the digit at `at` is `expected`. */
export function digitIs(number: string, at: number, expected: number): Checked {
    return so(number.charAt(at) === String(expected), 'check');
}
