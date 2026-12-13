/**
 * JSON as RFC 8259 defines it, read as the Rust crate `lunarlight-json` reads it: every value
 * with the bytes it stands at, a key written twice noticed and never dropped, and the same
 * refusals by the same names.
 *
 * `JSON.parse` keeps the last of two keys without a word, reads a number as a double that loses
 * what was written, and says little of why it refuses, so a text is read here.
 *
 * - {@link parse} reads a text into a {@link Document}: each value a {@link Node}, with its span
 *   in bytes of UTF-8, its path and its key, and each key an object has twice.
 * - {@link read} and {@link Document.value} give what a text says, as a {@link Json}, and refuse
 *   one with a key twice as `repeated`.
 * - {@link JsonError} names its reason by the word every language uses, with the byte and the
 *   line it is at, and never quotes the text.
 * - {@link NewValue} is a value a caller writes, and {@link NewValue.compact} writes it as compact
 *   JSON, the same bytes the Rust crate's `New::compact` writes.
 * - {@link Pointer} reads a JSON Pointer (RFC 6901) within the same limits and writes it back
 *   escaped; {@link pointed} resolves one and {@link pointerOf} names any value.
 * - {@link Node.nanoseconds} reads a number as a span of time in a {@link TimeUnit}, the unit of
 *   time of `units`, as a service names a wait in a body, in decimal as it is written and not
 *   through a double, so that `2500.5` milliseconds is the same wait in every language.
 * - {@link Limits} bound the bytes and the depth read.
 */

// The unit {@link Node.nanoseconds} takes is `units`' own, as the Rust crate's is.
export type { TimeUnit } from '@nightworksio/lunarlight-units';
export {
    Document,
    type Json,
    JsonNumber,
    JsonObject,
    type Key,
    type Kind,
    type Node,
} from './document.ts';
export { JsonError, type Reason } from './error.ts';
export { type Indent, type LineEnd, NewValue } from './new.ts';
export { BYTES, DEPTH, Limits, parse, read } from './parse.ts';
export { Pointer, PointerError, type PointerKind, pointed, pointerOf } from './pointer.ts';
export { quoted } from './write.ts';
