/**
 * CBOR (RFC 8949) read within bounds, in its one deterministic form, as the Rust crate
 * `lunarlight-cbor` reads it: a passkey's public key in its COSE form, an authenticator's
 * attestation and the extensions it answers with.
 *
 * Each is read from bytes an attacker chose, so a reader that takes more than one spelling of a value
 * lets two readers see two values in the same bytes. Only the deterministic form of RFC 8949 §4.2.1
 * is read: every head in its fewest bytes, every length given before its item, the keys of a map each
 * after the one before as their encoded bytes compare (bytewise, which is CTAP2's length-first order
 * for integer and text keys), text in UTF-8, and no tag, no floating-point number and no simple
 * value but `false`, `true` and `null`. `Limits` bounds the bytes, the depth and the items read,
 * and a length or a count past the bytes left is refused at once.
 *
 * @module
 */

export { Document, Entries, Integer, Item, type Shape } from './document.ts';
export { CborError, KINDS, type Kind, says } from './error.ts';
export { Limits, MOST_BYTES, MOST_DEPTH, MOST_ITEMS } from './limits.ts';
