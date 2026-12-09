/**
 * What a code generator writes for each language it writes, as the Rust crate `lunarlight-codegen`
 * writes it, for Rust, TypeScript, PHP and Python:
 *
 * - {@link words} and {@link cased}: a name split into words and joined in any {@link Casing}, by
 *   one rule for acronyms and digits.
 * - {@link reserved}, {@link isReserved}, {@link unreserved} and {@link identifier}: the words a
 *   name cannot be in each {@link Place}, each list cited, and a name kept clear of them.
 * - {@link literal}: a string literal that reads back as exactly its text, in a {@link Style}
 *   where the language leaves a choice.
 * - {@link Writer}: lines indented by an {@link Indent}, with doc comments and comments in the form
 *   of each language, which nothing in their text can end early.
 */

export { CASINGS, type Casing, cased, words } from './casing.ts';
export { HalfCharacter, type Language, LANGUAGES } from './escape.ts';
export { literal, type Quote, type Style } from './literal.ts';
export { identifier, isReserved, PLACES, type Place, reserved, unreserved } from './reserved.ts';
export { type Indent, indentOf, Writer } from './writer.ts';
