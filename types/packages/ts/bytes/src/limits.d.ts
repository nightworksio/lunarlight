/**
 * The most a reader of a text takes on: how many bytes, and how deep; the Rust crates'
 * `lunarlight_lines::Limits`.
 *
 * What a byte and a level of depth are, and how much is enough, belong to each reader, so the
 * defaults are its own: a reader's `Limits` extends this one with a constructor that gives its
 * `BYTES` and `DEPTH` where they are not said, and says there why they are what they are. Each
 * method that sets a bound answers new limits of the reader's own class.
 */
export declare abstract class Limits {
    #private;
    /** At most `bytes` bytes, at most `depth` deep: a `RangeError` where either is no count. */
    constructor(bytes: number, depth: number);
    /** The same limits, reading at most `bytes` bytes: a `RangeError` where it is no count. */
    bytes(bytes: number): this;
    /** The same limits, reading at most `depth` deep: a `RangeError` where it is no count. */
    depth(depth: number): this;
    /** The most bytes read. */
    mostBytes(): number;
    /** The deepest read. */
    mostDepth(): number;
}
