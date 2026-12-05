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
 */

export { RuleError } from './error.ts';
export type { KeySet, Keys } from './keys.ts';
export { type Options, Redactor } from './redactor.ts';
export type { Report } from './report.ts';
export type { Known } from './rules.ts';
export { type Shape, shapes } from './shape.ts';
export type { Stream } from './stream.ts';
