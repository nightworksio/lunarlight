// How wide a whole number is, as its `format` says.

/** The type a whole number is held in where a language has one for each width, as Rust does. */
export type Width = 'i8' | 'i16' | 'i32' | 'i64' | 'u8' | 'u16' | 'u32' | 'u64';

/**
 * Each `format` that names how wide a whole number is, with the Rust type a number of it is held
 * in, as the crate lists them.
 *
 * A `format` names a width by its bits, `int32` or `uint8`, and `uint` and `int` alone are a
 * machine's own, held in 64 bits so that no machine reads less than another. It is the one list of
 * them: a generator reads a width from it, and whoever holds a schema to the formats a client is
 * written from reads the names from it.
 */
export const WIDTHS: readonly (readonly [string, Width])[] = [
    ['int8', 'i8'],
    ['int16', 'i16'],
    ['int32', 'i32'],
    ['int64', 'i64'],
    ['int', 'i64'],
    ['uint8', 'u8'],
    ['uint16', 'u16'],
    ['uint32', 'u32'],
    ['uint64', 'u64'],
    ['uint', 'u64'],
];

/** The width of each `format` of {@link WIDTHS}. */
const HELD: ReadonlyMap<string | undefined, Width> = new Map(WIDTHS);

/**
 * The width of a number of `format`: 64 bits with a sign where it names none of {@link WIDTHS}, or
 * names one wider than 64 bits, which serde reads inside no tagged union.
 */
export function widthOf(format: string | undefined): Width {
    return HELD.get(format) ?? 'i64';
}
