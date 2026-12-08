// How a vector writes a float, apart from the vectors themselves: the answer inside workerd writes
// floats this way too, and a Worker cannot reach the files the vectors are read from.

/**
 * A float, as a vector writes one: `nan`, `inf`, `-inf`, or a decimal that reads as the double,
 * so that it is never taken for an integer. `-0` keeps its sign.
 */
export function float(value: number): { $float: string } {
    if (Number.isNaN(value)) {
        return { $float: 'nan' };
    }
    if (!Number.isFinite(value)) {
        return { $float: value > 0 ? 'inf' : '-inf' };
    }
    return { $float: Object.is(value, -0) ? '-0' : String(value) };
}
