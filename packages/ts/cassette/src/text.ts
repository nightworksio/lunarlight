// Text as the Rust crate reads it, which every implementation of the format reads alike: its
// comparisons of names ignore the case of ASCII alone. Its spaces are Unicode's White_Space, which
// `bytes` reads.

import { lower } from '@nightworksio/lunarlight-bytes';

/** Whether `one` and `other` are the same text, whatever the case of their ASCII letters. */
export function sameName(one: string, other: string): boolean {
    return lower(one) === lower(other);
}
