// The rows that were walked over with Shift, by their places.

/** Rows side by side: the place of the first, and the one just past the last. */
export interface Walk {
    readonly from: number;
    readonly end: number;
}

/** Whether the row at `at` is one of `walk`. */
export function within(walk: Walk, at: number): boolean {
    return at >= walk.from && at < walk.end;
}

/**
 * `walks` with `walk` among them. A walk from one end of a list to the other is two numbers, where
 * its keys may be a million. No two walks touch: one that comes to another is one with it.
 */
export function joined(walks: readonly Walk[], walk: Walk): readonly Walk[] {
    let whole = walk;
    const apart = walks.filter((other) => {
        if (other.end < whole.from || whole.end < other.from) {
            return true;
        }
        whole = {
            from: Math.min(whole.from, other.from),
            end: Math.max(whole.end, other.end),
        };
        return false;
    });
    return [...apart, whole];
}
