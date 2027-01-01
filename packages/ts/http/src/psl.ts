// The Public Suffix List as the Rust crate `lunarlight-http` carries it behind its `psl` feature.
//
// It is a module of its own, which nothing else in the package imports, so a bundle that never
// asks for the list leaves its hundred kilobytes out.
import { PUBLIC_SUFFIX_LIST } from './suffix-list.ts';

/**
 * Every line of the Public Suffix List this package carries, a rule or a comment, written as the
 * list writes it, Unicode and all, for `Jar.publicSuffixes` to read: the Rust crate's
 * `jar::public_suffix_list`.
 */
export function publicSuffixList(): string[] {
    return PUBLIC_SUFFIX_LIST.split('\n').slice(1, -1);
}
