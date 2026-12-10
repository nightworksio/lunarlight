/**
 * Sizes in bytes, read and written in decimal and binary units, each by its own symbol, as the Rust
 * crate `lunarlight-units` reads and writes them.
 *
 * A copy that divides by 1024 and still writes `GB` shows 1.5 GB as 1.4 GB. Here `kB`, `MB`, `GB`,
 * `TB`, `PB` and `EB` are steps of 1000 and `KiB`, `MiB`, `GiB`, `TiB`, `PiB` and `EiB` steps of
 * 1024, each by its own symbol. The shared vectors of `vectors/units/` hold this package and the
 * crate to one answer.
 *
 * - {@link write} and {@link Written}: a count in the largest unit of a {@link System} it fills, to
 *   {@link Places} from 0 to 3, a half rounded up, in `bigint` so no floating point rounds it.
 * - {@link read}: a number and a symbol to a `bigint` count, the nearest byte, refusing a spelling
 *   that could mean another size, and a bare letter unless {@link Bare} says what it means.
 * - {@link UnitsError}, which holds its kind and nothing of the text.
 */

export { KINDS, type Reason, UnitsError, meantSays } from './error.ts';
export { type Bare, MOST_BYTES, MOST_FRACTION_DIGITS, MOST_TEXT_BYTES, read } from './read.ts';
export { STEP, type System, type Unit, UNITS, UNITS_OF, bytesOf } from './unit.ts';
export { MOST_PLACES, Places, Written, write } from './write.ts';
