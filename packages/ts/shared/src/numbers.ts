// A fixed count of numbers read and written by their place.

/**
 * A fixed count of numbers, each 0 until it is set, read and written by its place: what a Rust
 * crate holds in a `vec![0.0; length]`. Every place holds a number, so a reader is handed one and
 * never nothing; a place past the end is a `RangeError`, as an index past a Rust vector's end
 * panics.
 */
export class Numbers {
    readonly #view: DataView;

    constructor(length: number) {
        this.#view = new DataView(new ArrayBuffer(length * 8));
    }

    /** How many places it has. */
    get length(): number {
        return this.#view.byteLength / 8;
    }

    /** The number at `place`. */
    at(place: number): number {
        return this.#view.getFloat64(place * 8);
    }

    /** Sets the number at `place` to `value`. */
    set(place: number, value: number): void {
        this.#view.setFloat64(place * 8, value);
    }
}
