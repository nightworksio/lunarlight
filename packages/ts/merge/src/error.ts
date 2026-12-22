// Why three texts are not merged, by the name each reason has in every language, and the words the
// Rust crate says it in.

import { numbered } from '@nightworksio/lunarlight-bytes';

/** One of the three texts of a merge. */
export type Version = 'base' | 'ours' | 'theirs';

/** Every version, in the order a merge reads them. */
export const VERSIONS: readonly Version[] = ['base', 'ours', 'theirs'];

/** Why three texts are not merged. */
export type Reason = 'too_many_lines' | 'too_many_edits';

/** What each reason says, without which text or how much, in the order the crate declares them. */
const WORDS: Readonly<Record<Reason, string>> = {
    too_many_lines: 'a text has more lines than are merged',
    too_many_edits: 'a side differs from the base by more lines than are merged',
};

/** Every reason, in the order the Rust crate declares them, with what it says. */
export const KINDS: readonly (readonly [Reason, string])[] = Object.entries(WORDS) as [
    Reason,
    string,
][];

/** What `reason` says, without which text or how much. */
export function says(reason: Reason): string {
    return WORDS[reason];
}

/**
 * Why three texts were refused, and which of them it is about. It holds nothing of a text: a text
 * may be anything its author wrote, a credential included, and an error is the thing most often
 * printed.
 */
export class MergeError extends Error {
    override readonly name = 'MergeError';
    /** The reason's name, the same in every language. */
    readonly kind: Reason;
    /** The text it is about: the one with too many lines, or the side that differs by too many. */
    readonly version: Version;
    /** The limit the texts passed. */
    readonly most: number;

    /** @internal */
    constructor(kind: Reason, version: Version, most: number) {
        super(`${version}: ${says(kind)}, which is ${numbered(most, 'line', 'lines')}`);
        this.kind = kind;
        this.version = version;
        this.most = most;
    }
}
