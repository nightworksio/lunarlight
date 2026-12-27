// A mark of a list read again from where an application kept it.

import type { Mark } from './list.ts';

/** The greatest number a mark holds, as in Rust, where each is of 32 bits. @internal */
export const MOST_NUMBER = 0xff_ff_ff_ff;

/** Whether `value` is a whole number a mark may hold. */
function isWhole(value: unknown): value is number {
    return Number.isInteger(value) && Number(value) >= 0 && Number(value) <= MOST_NUMBER;
}

/** The members of `value`, and none where it is nothing. */
function members(value: unknown): Readonly<Record<string, unknown>> {
    return { ...(value as object | null | undefined) };
}

/**
 * The mark `value` is, as `JSON.parse` or a history's state gives back what `List.mark` answered.
 * Nothing where it is something else: a page may find what an older one kept, or what a person
 * changed, and a height that is no number would leave every row after it with none.
 */
export function markOf(value: unknown): Mark | undefined {
    const { active, at, first, into, rows } = members(value);
    if (active !== undefined && typeof active !== 'string') {
        return undefined;
    }
    if (!isWhole(at) || !isWhole(first) || !isWhole(into) || !Array.isArray(rows)) {
        return undefined;
    }
    const seen = rows.flatMap((row: unknown) => {
        const { key, height } = members(row);
        return typeof key === 'string' && isWhole(height) ? [{ key, height }] : [];
    });
    return seen.length === rows.length ? { active, at, first, into, rows: seen } : undefined;
}
