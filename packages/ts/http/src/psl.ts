// The Public Suffix List as the Rust crate `lunarlight-http` carries it behind its `psl` feature: an
// entry of its own, `@nightworksio/lunarlight-http/psl`, as the list is as large as the rest of the
// package together. Nothing the package's own entry reaches imports it, so whoever needs no list loads none
// of it, with a bundler or without one.
import { PUBLIC_SUFFIX_LIST } from './suffix-list.ts';

export { PUBLIC_SUFFIX_LIST };

/**
 * Every line of the Public Suffix List this package carries, a rule or a comment, written as the
 * list writes it, Unicode and all, for `Jar.publicSuffixes` to read: the Rust crate's
 * `jar::public_suffix_list`.
 */
export function publicSuffixList(): string[] {
    return PUBLIC_SUFFIX_LIST.split('\n').slice(1, -1);
}
