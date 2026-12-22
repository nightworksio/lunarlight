import { type System } from './unit.ts';
/**
 * The most bytes of a size's text, as UTF-8: a size is a number and a unit, and a text longer than
 * this is no size anybody wrote, so it is refused before it is read.
 */
export declare const MOST_TEXT_BYTES = 64;
/**
 * The most digits after the point that are read, once the zeros at their end are left off. The
 * largest unit is 2⁶⁰ bytes, less than 10¹⁹, so a nineteenth digit of any unit is worth less than a
 * byte.
 */
export declare const MOST_FRACTION_DIGITS = 18;
/**
 * The most bytes a size is: the most a signed count of 64 bits holds, 8 EiB less a byte. A file's
 * size is signed 64 bits on every system, and so is PHP's integer, so every language reads the same
 * sizes and none holds one another cannot.
 */
export declare const MOST_BYTES: bigint;
/**
 * What a bare letter, `K`, `M`, `G`, `T`, `P` or `E` in either case, means: `refused`, the default,
 * since a download client writes `10G` for 1024³ bytes and a disk tool for 1000³ and nothing in the
 * letter says which; or the system the program read from means by one.
 */
export type Bare = 'refused' | System;
/**
 * The count of bytes `text` writes, a number and a unit, as a `bigint`.
 *
 * The number is digits, with at most one point between two of them; the unit is a symbol as it is
 * written, case included, or nothing, which is bytes. ASCII white space may stand around both and
 * between them. A fraction is read to the nearest byte, a half up. A spelling that names a unit
 * only by a convention some programs keep and others do not is refused: `KB`, `kb`, `Mb`, `kib`; a
 * bare letter is read as `bare` says, and refused where it says nothing. A {@link UnitsError} says
 * why a text is no size.
 */
export declare function read(text: string, bare?: Bare): bigint;
