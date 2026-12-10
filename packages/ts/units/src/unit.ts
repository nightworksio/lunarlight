// The units a size is written in, each by its own symbol.

/**
 * Which units a size is written in: thousands, as SI counts them (`kB`, `MB`, `GB`, … what a disk,
 * a network and a price list quote), or 1024s, as IEC 80000-13 counts them (`KiB`, `MiB`, `GiB`, …
 * what memory and a file system's blocks are counted in).
 *
 * The two are kept apart by name. A writer that divides by 1024 and still writes `GB` shows 1.5 GB
 * as 1.4 GB; each unit here has one size and one symbol, so a figure means one count whoever reads
 * it.
 */
export type System = 'decimal' | 'binary';

/**
 * A unit of bytes, by its symbol, the one spelling it is written and read in. The exa units are the
 * largest a count of 64 bits reaches, so no zetta or yotta is known.
 */
export type Unit =
    'B' | 'kB' | 'MB' | 'GB' | 'TB' | 'PB' | 'EB' | 'KiB' | 'MiB' | 'GiB' | 'TiB' | 'PiB' | 'EiB';

/** Each system's units, smallest first, starting with the byte, which both share. */
export const UNITS_OF: Readonly<Record<System, readonly Unit[]>> = {
    decimal: ['B', 'kB', 'MB', 'GB', 'TB', 'PB', 'EB'],
    binary: ['B', 'KiB', 'MiB', 'GiB', 'TiB', 'PiB', 'EiB'],
};

/** How many of one unit make the next in each system. */
export const STEP: Readonly<Record<System, bigint>> = { decimal: 1000n, binary: 1024n };

/** Every unit, as the Rust crate lists them: the byte, then the decimal and the binary ones. */
export const UNITS: readonly Unit[] = [...UNITS_OF.decimal, ...UNITS_OF.binary.slice(1)];

/** How many bytes one of `unit` is: the step of its system to the power of its place in it. */
export function bytesOf(unit: Unit): bigint {
    const system: System = UNITS_OF.decimal.includes(unit) ? 'decimal' : 'binary';
    return STEP[system] ** BigInt(UNITS_OF[system].indexOf(unit));
}
