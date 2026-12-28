// Why three texts are not merged, by the name each reason has in every language, and the words the
// Rust crate says it in.

import type { Message, Said, Says } from '@nightworksio/lunarlight-said';

import * as messages from './messages.ts';

/** One of the three texts of a merge. */
export type Version = 'base' | 'ours' | 'theirs';

/** Every version, in the order a merge reads them. */
export const VERSIONS: readonly Version[] = ['base', 'ours', 'theirs'];

/** Why three texts are not merged. */
export type Reason = 'too_many_lines' | 'too_many_edits';

/** What each reason says, without which text or how much, in the order the crate declares them. */
const SAID: Readonly<Record<Reason, () => Message>> = {
    too_many_lines: messages.kindTooManyLines,
    too_many_edits: messages.kindTooManyEdits,
};

/** Every reason, in the order the Rust crate declares them, with what it says. */
export const KINDS: readonly (readonly [Reason, string])[] = (Object.keys(SAID) as Reason[]).map(
    (kind) => [kind, SAID[kind]().english],
);

/** What `reason` says, without which text or how much. */
export function says(reason: Reason): string {
    return SAID[reason]().english;
}

/**
 * Why three texts were refused, and which of them it is about. It holds nothing of a text: a text
 * may be anything its author wrote, a credential included, and an error is the thing most often
 * printed.
 */
export class MergeError extends Error implements Says {
    override readonly name = 'MergeError';
    /** What it says, in no language. */
    readonly said: Said;
    /** The reason's name, the same in every language. */
    readonly kind: Reason;
    /** The text it is about: the one with too many lines, or the side that differs by too many. */
    readonly version: Version;
    /** The limit the texts passed. */
    readonly most: number;

    /** @internal */
    constructor(kind: Reason, version: Version, most: number) {
        const message = messages.partOf(version, SAID[kind](), most);
        super(message.english);
        this.said = message.said;
        this.kind = kind;
        this.version = version;
        this.most = most;
    }
}
