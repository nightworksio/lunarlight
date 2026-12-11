// Text as the Rust crate reads it, which every implementation of the format reads alike: its
// comparisons of names ignore the case of ASCII alone. Its spaces are Unicode's White_Space, which
// `bytes` reads.

import { lower, utf8 } from '@nightworksio/lunarlight-bytes';

/** Whether `one` and `other` are the same text, whatever the case of their ASCII letters. */
export function sameName(one: string, other: string): boolean {
    return lower(one) === lower(other);
}

/** The length of `text` in bytes of UTF-8. */
export function bytesIn(text: string): number {
    return utf8(text).length;
}
