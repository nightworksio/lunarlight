// What a list is grown by, its largest and smallest number, and the text its code points are, each
// taken an item at a time.
//
// A spread passes each item of a list as an argument of its own, and an engine takes some 120,000
// at most: past that, `push`, `Math.max`, `Math.min` and `String.fromCodePoint` throw a bare
// `RangeError`. A list a caller's limit or a caller's value sizes can reach that, so none is spread
// into them; these take one item at a time, at any length.

/**
 * The item of `list` at `index`, which the caller knows it holds: a RangeError where it holds none,
 * as Rust's indexing panics, and never an item that is nothing.
 */
export function itemAt<T>(list: readonly T[], index: number): T {
    const item = list[index];
    if (item === undefined) {
        throw new RangeError(`there is no item ${String(index)} of ${String(list.length)}`);
    }
    return item;
}

/** Adds each of `items` to the end of `list`, in their order. */
export function append<T>(list: T[], items: Iterable<NoInfer<T>>): void {
    for (const item of items) {
        list.push(item);
    }
}

/** The largest of `values` and `floor`: `floor` alone where there are no values. */
export function largest(values: Iterable<number>, floor?: number): number {
    let most = floor ?? -Infinity;
    for (const value of values) {
        most = Math.max(most, value);
    }
    return most;
}

/** The smallest of `values` and `ceiling`: `ceiling` alone where there are no values. */
export function smallest(values: Iterable<number>, ceiling?: number): number {
    let least = ceiling ?? Infinity;
    for (const value of values) {
        least = Math.min(least, value);
    }
    return least;
}

/**
 * The text whose code points are `points`, each a number to 0x10FFFF, as `String.fromCodePoint`
 * makes it: a byte read as Latin-1 is its own code point.
 */
export function fromPoints(points: Iterable<number>): string {
    let text = '';
    for (const point of points) {
        text += String.fromCodePoint(point);
    }
    return text;
}
