/**
 * Removing credentials from text, JSON and streams.
 *
 * Three kinds of rule work together in a {@link Redactor}: by key, by shape and by known value. A
 * shape may also be an IBAN or a Dutch BSN whose {@link Checksum} holds, or a secret in a URL's path:
 * Slack's, Discord's and Telegram's ship, with a key after a segment named for one, and
 * {@link segmentAfter} names the segment after a prefix the caller knows. Four promises hold for every
 * one of them:
 *
 * - **The rules read the text as it arrived.** What any rule matched is removed, and where matches
 *   overlap the whole of them becomes one marker.
 * - **Redacting twice is redacting once.** A marker that is already in the text is a wall no rule reads
 *   into or across. It ends no value that goes on past its line: what is beside it there, and on the
 *   lines after it, goes.
 * - **A {@link Stream} answers as {@link Redactor.text} does**, wherever its input was cut.
 * - **Twice the text is twice the work**, whatever is in it. A log line is written by whoever sends the
 *   request.
 *
 * The rules are plain data. The Rust crate and the PHP extension answer the same cases, in
 * `vectors/redact/`, and the Rust crate's documentation lists what is left and what is taken that need
 * not be.
 *
 * With {@link Options.markerKey}, each marker is drawn from its value, so two places that held one
 * secret can be told to be the same, and {@link Redactor.scan} says which rules found a secret in a
 * text and where, and nothing of the secret.
 *
 * Beside the redactor:
 *
 * - **The gate** ({@link Gate}) checks a text once more, for the secrets the caller holds, before it
 *   is written, and hands back a {@link Checked} text. It shares no code with the redactor, so a fault
 *   in one is not hidden by the other, and it reads a text as it is and as JSON, URLs, forms, XML,
 *   Base64, hexadecimal, quoted-printable and UTF-16 write one, broken over lines or not,
 *   {@link MOST_LAYERS} deep. It reads no other encoding, such as Base32.
 * - **Spellings** ({@link spellings}): a known value as Base64 writes it, each a value of its own to
 *   hand a redactor. What a URL, a form and a JSON string escape a redactor reads by itself.
 * - **Values learned while the process runs** ({@link Learned}): a token minted at run time, a secret
 *   read when it is first needed, held until they can no longer be valid by a {@link Clock}, and none
 *   let go before its time, however many there are.
 * - **Matching by shape** ({@link Alike}): whether a recorded body holds what is taken again, where a
 *   service makes some values afresh on every run, and the first {@link Difference} as JSON Pointers.
 * - **Names of keys** ({@link holdsKey}): whether a name alone says that what is under it is to be
 *   removed, for a program that decides before it has a value.
 * - **Names of secrets** (`reference`): whether a text is a name a redactor leaves as a reference,
 *   `SERVER_TOKEN`, and the bounds of one, for a program's own names of secrets.
 *
 * The engine is the Rust crate's, built as the wasm module, wherever {@link useWasm} is given one: the
 * redactor, the gate, the spellings and the matching by shape each hand their work to it, and the
 * values learned make their redactors and gates with it. The gate the module holds is the crate's
 * own, which shares nothing with its redactor either. The package's own code is for a host that
 * cannot afford the module, and answers the same. It also answers a spelling of a text that holds
 * half of a pair of surrogates, which the module reads as U+FFFD, and a comparison of values the
 * module cannot be handed as JSON. With {@link requireWasm} it answers nothing, and each of those is
 * a `TypeError`.
 */

export { Alike, Difference } from './alike.ts';
export { CHECKSUMS, type Checksum } from './checksum.ts';
export { MOST_DEPTH, MOST_VALUES, type Options, type Sighting, type Stream } from './engine.ts';
export { RuleError, TooMany } from './error.ts';
export { Checked, Gate, Leak, MOST_LAYERS } from './gate.ts';
export { holdsKey } from './holds.ts';
export type { KeySet, Keys } from './keys.ts';
export type { Clock } from '@nightworksio/lunarlight-clock';
export { Learned } from './learned.ts';
export { Redactor } from './redactor.ts';
export * as reference from './reference.ts';
export type { Report } from './report.ts';
export type { KnownAs, KnownValue, SecretValue } from './known.ts';
export type { Known } from './rules.ts';
export { type Shape, segmentAfter, shapes } from './shape.ts';
export { SPELLINGS, type Spelling, spelled, spellings, spellingsInEitherCase } from './spelling.ts';
export { VERSION, requireWasm, useWasm, whyNot } from './wasm.ts';
export { ModuleRequired } from '@nightworksio/lunarlight-handoff';
