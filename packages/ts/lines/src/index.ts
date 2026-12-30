/**
 * Where a byte offset is in a text, as a line and a column, and the way back; text read from bytes;
 * and how long a text is as a limit counts it, each as the Rust crate `lunarlight-lines` answers it.
 *
 * A parser knows where a thing is in bytes, and a person, an editor and an annotation want a line
 * and a column. Every tool that reports a place in a text needs the same small answer, and the places
 * it goes wrong are the same too: `\r\n` counted as two line ends, a column counted in bytes for a
 * reader who counts characters, an offset inside a character, an offset past the end. They are
 * answered here once, in the bytes of the text's UTF-8, which is what every implementation counts an
 * offset in, so a place found in one language is the same place in another.
 *
 * - {@link Lines} indexes a text once, and then answers the line of an offset, the
 *   {@link Position} of an offset, the offset of a position, and the bytes of a line.
 * - {@link split} walks the lines of a text, {@link linesIn} those of bytes already held, which
 *   need not all be UTF-8, and {@link lineOf} finds the line of one offset, each without an index,
 *   for a text asked about once.
 * - {@link firstEnd} is the {@link LineEnd} a text's first line ends in, the one every editor
 *   writes the lines it adds to the text with, and {@link LINE_ENDS} each line end itself.
 * - {@link without} is a text with some of it taken out, as an editor takes lines out of a file: no
 *   empty line is left at its end.
 * - {@link Place} is where a reader that refuses a text says the fault is: the byte and its line,
 *   written `line 3`. {@link Refusal} is the error such a reader gives, and {@link Limits} the bytes
 *   and the depth it takes on, with the reader's own defaults. {@link onLine} is what a fault on a
 *   line says, as a message.
 * - {@link Decoding} reads bytes as text: UTF-8, UTF-16 in either byte order, or Windows-1252 for old
 *   exports, within a bound of bytes, into a {@link Decoded} text that knows the bytes each part was
 *   read from.
 * - {@link measured} says how long a whole text is, and {@link fits} whether it fits a limit, in the
 *   {@link Measure} the limit counts in: bytes, UTF-16 code units, code points or graphemes; and
 *   {@link shortened} holds a text to a limit, cut between graphemes with an ellipsis, which
 *   {@link graphemesWithin} cuts by a count of the caller's own.
 *
 * `\n` and `\r\n` end a line, and `\r\n` is one line end. Whether a lone `\r` ends one too is the
 * caller's choice, as {@link Ends}. A column is counted from 1 in the {@link Unit} the caller asks
 * for. Nothing here throws but for an offset or a position that has no answer, a
 * {@link LinesError}, and bytes that are no text, a {@link DecodeError}; each says its kind and the
 * numbers it is about, and never what the text says.
 */

export { Limits, RefusedOnLine as Refusal } from '@nightworksio/lunarlight-shared';
export {
    DecodeError,
    type DecodeKind,
    Decoded,
    Decoding,
    type Encoding,
    windows1252,
} from './decode.ts';
export { LinesError, type LinesKind } from './error.ts';
export { Lines } from './lines.ts';
export { MEASURES, type Measure, fits, graphemesWithin, measured, shortened } from './measure.ts';
export { Place, onLine } from './place.ts';
export { Position, type Unit } from './position.ts';
export {
    type Ends,
    LINE_ENDS,
    type Line,
    type LineEnd,
    type Range,
    firstEnd,
    lineOf,
    linesIn,
    split,
    without,
} from './split.ts';
