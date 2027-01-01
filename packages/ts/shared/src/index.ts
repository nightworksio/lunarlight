/**
 * Text as bytes, bytes as text, two texts ordered by their bytes or compared in any ASCII case, an
 * ASCII digit, a space or a tab, a control character, how many characters a text is, a count with the word for what it counts, SHA-256, a number in
 * hexadecimal with capitals, JSON as
 * serde_json reads it and a list told from any other value, a count, a whole number within
 * bounds, the less of two counts, the bounds a reader's limits hold and those of Rust's 64-bit integers, the moments a timestamp
 * holds, an instant to the nanosecond, a
 * source of random bytes with the draw a wait is spread by, an XML document read an event at a
 * time, a fixed count of numbers read by their place, the words of 32 and 64 bits a hash or a
 * cipher written by hand turns, a host name as DNS writes it in ASCII, a label written in
 * Punycode and read back, a header held to what can be written as one, and a list grown, its
 * largest and smallest number and the text of its code points, taken an item at a time, work that
 * is under way once at a time, and what was caught held to the class it is read as.
 *
 * Internal to the Lunarlight packages, and the twin of no crate: each helper answers as the crate
 * whose part it is does. A structure's bytes read big-endian are `@nightworksio/lunarlight-bytes`',
 * the twin of `lunarlight-bytes`. Every implementation reads a text as its bytes of UTF-8,
 * so a length, half a character and a byte order mark mean the same in each of them: this is the
 * one copy of the helpers that say so, so that no two packages can come to read bytes differently.
 */

export { Asking } from './asking.ts';
export {
    counted,
    counts,
    least,
    LEAST_I64,
    MOST_I64,
    MOST_U64,
    numbered,
    wholeWithin,
} from './bounds.ts';
export {
    type HostNameFault,
    type HostRules,
    hostNameFault,
    hostNameSays,
    isHostName,
    isNumberLabel,
    MOST_HOST_BYTES,
    MOST_HOST_LABEL_BYTES,
} from './host.ts';
export { type HeaderFault, headerFault, receivedHeaderFault } from './header.ts';
export { isList, JSON_DEPTH, jsonMembers, jsonObject, jsonTree, jsonUnique } from './json.ts';
export { Limits } from './limits.ts';
export { append, fromPoints, itemAt, largest, smallest } from './lists.ts';
export {
    byteRanges,
    bytesBefore,
    columnOf,
    dotted,
    indentAt,
    lineEnd,
    type Placed,
    placed,
} from './lined.ts';
export {
    asSecond,
    dateAt,
    epochNanos,
    LATEST_INSTANT,
    nanosAt,
    nanosPast,
    secondBefore,
    secondIn,
    secondInDate,
} from './instant.ts';
export { Numbers } from './numbers.ts';
export { pairs } from './pairs.ts';
export { fromPunycode, punycode } from './punycode.ts';
export { HOST_RANDOM, type Random, draw } from './random.ts';
export { firstLineEnd, lineAt, RefusedAt, RefusedOnLine } from './refused.ts';
export { Sha256, sha256 } from './sha256.ts';
export {
    EARLIEST_TIMESTAMP,
    EARLIEST_TIMESTAMP_MILLIS,
    LATEST_TIMESTAMP,
    LATEST_TIMESTAMP_MILLIS,
    millisLater,
    millisOf,
    secondsOf,
} from './timestamp.ts';
export {
    type Bytes,
    byBytes,
    byUnits,
    byteLength,
    bytewise,
    characters,
    cut,
    debugQuoted,
    decoderOf,
    first,
    holdsControl,
    isBlank,
    isControl,
    isDigit,
    isWellFormed,
    isWhite,
    isWhole,
    joined,
    longerThan,
    lossy,
    points,
    lower,
    same,
    sameAscii,
    spliced,
    stepIndex,
    textOf,
    trimmed,
    trimmedAscii,
    trimmedEnd,
    trimmedWhite,
    trimmedWhiteEnd,
    trimmedWhiteStart,
    upper,
    upperHex,
    utf8,
    validUpTo,
    wellFormed,
    wellFormedSteps,
    widthOf,
} from './text.ts';
export { search } from './search.ts';
export { type Thrown, thrownAs } from './thrown.ts';
export { halves, turned32, turned64 } from './words.ts';
export {
    type Attribute as XmlAttribute,
    type Element as XmlElement,
    ENTITIES as XML_ENTITIES,
    type Event as XmlEvent,
    Reader as XmlReader,
    Refusal as XmlRefusal,
    type Text as XmlText,
    child as xmlChild,
    children as xmlChildren,
    holds as xmlHolds,
    ownText as xmlOwnText,
    path as xmlPath,
} from './xml.ts';
