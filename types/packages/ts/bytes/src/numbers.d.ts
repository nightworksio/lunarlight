/**
 * A fixed count of numbers, each 0 until it is set, read and written by its place: what a Rust
 * crate holds in a `vec![0.0; length]`. Every place holds a number, so a reader is handed one and
 * never nothing; a place past the end is a `RangeError`, as an index past a Rust vector's end
 * panics.
 */
export declare class Numbers {
    #private;
    constructor(length: number);
    /** How many places it has. */
    get length(): number;
    /** The number at `place`. */
    at(place: number): number;
    /** Sets the number at `place` to `value`. */
    set(place: number, value: number): void;
}
