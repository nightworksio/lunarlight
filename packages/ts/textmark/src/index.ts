/**
 * A name put around a text so that nothing of it is seen, and the names a text holds read back with
 * where each is, as the Rust crate `lunarlight-textmark` answers it.
 *
 * A page shows a sentence, and somebody wants to know which entry of a catalog it is. The text
 * carries its own name: {@link mark} puts it around the text before the application reads it, in
 * characters that are drawn as nothing, and {@link read} finds it in whatever the page came to. The
 * shared vectors of `vectors/textmark/` hold this package and the crate to one answer.
 *
 * Every place is one of bytes, as the crate counts them: the first byte of a text in UTF-8, and the
 * one after the last. Half a character is read as U+FFFD, which is what a string of Rust holds.
 */

export { mark, markEach, NotMarked, type NotMarkedKind } from './mark.ts';
export { MOST_NAME } from './marker.ts';
export { type Fault, type FaultKind, type Mark, read, type Reading } from './read.ts';
