// How wide a whole number is, as its `format` says.

/** The type a whole number is held in where a language has one for each width, as Rust does. */
export type Width = 'i8' | 'i16' | 'i32' | 'i64' | 'u8' | 'u16' | 'u32' | 'u64';

/**
 * The width each `format` names by its bits. `uint` alone is a machine's own, held in 64 bits so
 * that no machine reads less than another, as `int` is.
 */
const WIDTHS: ReadonlyMap<string | undefined, Width> = new Map([
    ['int8', 'i8'],
    ['int16', 'i16'],
    ['int32', 'i32'],
    ['uint8', 'u8'],
    ['uint16', 'u16'],
    ['uint32', 'u32'],
    ['uint64', 'u64'],
    ['uint', 'u64'],
]);

/**
 * The width of a number of `format`: 64 bits with a sign where it says nothing of one, or names one
 * wider than 64 bits, which serde reads inside no tagged union.
 */
export function widthOf(format: string | undefined): Width {
    return WIDTHS.get(format) ?? 'i64';
}
