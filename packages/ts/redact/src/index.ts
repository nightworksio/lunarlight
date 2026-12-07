/**
 * Removing credentials from text, JSON and streams.
 *
 * Three kinds of rule work together in a {@link Redactor}: by key, by shape and by known value. Four
 * promises hold for every one of them:
 *
 * - **The rules read the text as it arrived.** What any rule matched is removed, and where matches
 *   overlap the whole of them becomes one marker.
 * - **Redacting twice is redacting once.** A marker that is already in the text is a wall no rule reads
 *   into or across.
 * - **A {@link Stream} answers as {@link Redactor.text} does**, wherever its input was cut.
 * - **Twice the text is twice the work**, whatever is in it. A log line is written by whoever sends the
 *   request.
 *
 * The rules are plain data. The Rust and PHP implementations answer the same cases, in
 * `vectors/redact/`, and the Rust crate's documentation lists what is left and what is taken that need
 * not be.
 *
 * Beside the redactor:
 *
 * - **The gate** ({@link Gate}) checks a text once more, for the secrets the caller holds, before it
 *   is written, and hands back a {@link Checked} text. It shares no code with the redactor, so a fault
 *   in one is not hidden by the other, and it reads a text as it is and as JSON, URLs, forms, XML,
 *   Base64 and hexadecimal write one, {@link MOST_LAYERS} deep.
 * - **Spellings** ({@link spellings}): a known value as a URL, a form, a JSON string and Base64 write
 *   it, each a value of its own to hand a redactor.
 * - **Values learned while the process runs** ({@link Learned}): a token minted at run time, a secret
 *   read when it is first needed, held until they can no longer be valid by a {@link Clock}, and none
 *   let go before its time, however many there are.
 * - **Matching by shape** ({@link Alike}): whether a recorded body holds what is taken again, where a
 *   service makes some values afresh on every run, and the first {@link Difference} as JSON Pointers.
 *
 * Those four are the package's own code wherever the module is in use: they are small, and the gate
 * is one on purpose that shares nothing with the redactor.
 *
 * The engine is the Rust crate's, built as the wasm module, wherever {@link useWasm} is given one: the
 * package's own code is for a host that cannot afford the module, and answers the same.
 */

export { Alike, Difference } from './alike.ts';
export { MOST_DEPTH, MOST_VALUES, type Options, type Stream } from './engine.ts';
export { RuleError, TooMany } from './error.ts';
export { Checked, Gate, Leak, MOST_LAYERS } from './gate.ts';
export type { KeySet, Keys } from './keys.ts';
export type { Clock } from '@nightworksio/lunarlight-clock';
export { Learned } from './learned.ts';
export { Redactor } from './redactor.ts';
export type { Report } from './report.ts';
export type { Known } from './rules.ts';
export { type Shape, shapes } from './shape.ts';
export { SPELLINGS, type Spelling, spelled, spellings, spellingsInEitherCase } from './spelling.ts';
export { useWasm, whyNot } from './wasm.ts';
