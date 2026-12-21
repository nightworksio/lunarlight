import type { ReadNode, Source } from './document.ts';
/**
 * What becomes of a number written as an integer that the double it reads as writes otherwise,
 * such as `9007199254740993`, which reads as `9007199254740992`.
 *
 * RFC 8785 reads every number as a double, so such an integer is written as another number. An
 * identifier or an amount written as an integer is rarely meant as a double, and changing it
 * silently is a bug that a signature then makes lasting, so by default, `exact`, it is refused as
 * `inexact`, and its author can write it as a string instead. `rounded` reads it as the double
 * nearest to it and writes that double, as RFC 8785 reads every number.
 */
export type Integers = 'exact' | 'rounded';
/**
 * The value `root` of the document read from `source`, written as RFC 8785 writes it.
 *
 * Nothing recurses: what is left to write is held in a list, so no depth of nesting overflows the
 * stack.
 *
 * @throws {JsonError} `repeated` at the later key of an object's first key in sorted order that it
 * has twice, `overflow` for a number past the largest double, and `inexact` for an integer that
 * `integers` refuses, each at the value that has no canonical form, met in the order the value is
 * written in
 */
export declare function canonical(source: Source, root: ReadNode, integers: Integers): string;
