/**
 * Secret values that cannot be printed.
 *
 * A token that reaches a log is a token that has to be rotated, and it gets there through a string,
 * a JSON body or an inspection nobody thought about. So a credential is held in a type whose every
 * showing is a marker instead of the value, and whose value leaves only through an explicit
 * `expose`. Every package that carries a credential carries it in one of these types. The Rust
 * crate `lunarlight-secret` holds a secret the same way and shows it with the same marker.
 *
 * - {@link Secret}, one value, and {@link SecretText}, a text with secrets in it, such as a URL or
 *   a header value. {@link REDACTED} is what either shows in place of a value.
 */

export { REDACTED, Secret } from './secret.ts';
export { type Segment, SecretText } from './text.ts';
