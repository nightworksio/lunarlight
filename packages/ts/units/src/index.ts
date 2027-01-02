/**
 * Sizes in bytes, read and written in decimal and binary units, each by its own symbol, and lengths
 * of time and rates in words, as the Rust crate `lunarlight-units` reads and writes them.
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
 * - {@link readDuration} and {@link writeDuration}: a length of time in milliseconds, read from a
 *   whole number and a symbol, `ms`, `s`, `m`, `h`, `d` or `w`, and written in the largest unit
 *   that holds it whole; {@link Rate}, a count, a slash and a unit, `120/m`. A symbol in another
 *   case is refused, since `M` is a month to some programs, and a {@link TimeError} says why.
 * - {@link readDecimalDuration}: a number of a unit, a fraction and an exponent among it, read
 *   exactly as it is written in decimal to a `bigint` of nanoseconds, a part of one a whole one: a
 *   wait a service names, `1.5` seconds or `2500.5` milliseconds; {@link wholeMilliseconds},
 *   {@link wholeSeconds}, {@link floatSeconds} and {@link writeSeconds} turn such a `bigint` into
 *   the unit a caller writes it in, as the Rust `Duration`'s methods do, and write it without an
 *   exponent, as Rust writes a float.
 * - {@link iso8601Parts} walks a duration as ISO 8601 writes one, `P1DT2H30M`, into its parts for
 *   a reader that holds them to its own rules, and {@link writeIso8601} writes a length in `bigint`
 *   nanoseconds as `PT1H30M`.
 */

export { MOST_DECIMAL_BYTES, readDecimalDuration } from './decimal.ts';
export { KINDS, type Kind, UnitsError, meantSays, says } from './error.ts';
export { type Iso8601Part, iso8601Parts, writeIso8601 } from './iso8601.ts';
export { floatSeconds, wholeMilliseconds, wholeSeconds, writeSeconds } from './nanoseconds.ts';
export { type Bare, MOST_BYTES, MOST_FRACTION_DIGITS, MOST_TEXT_BYTES, read } from './read.ts';
export { STEP, type System, type Unit, UNITS, UNITS_OF, bytesOf } from './unit.ts';
export {
    MOST_MILLISECONDS,
    Rate,
    TIME_KINDS,
    TIME_UNITS,
    TimeError,
    type TimeKind,
    type TimeUnit,
    millisecondsOf,
    readDuration,
    readTimeUnit,
    timeSays,
    writeDuration,
} from './time.ts';
export { MOST_PLACES, Places, Written, write } from './write.ts';
