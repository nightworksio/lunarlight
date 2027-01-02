// Why three texts are not merged, by the name each kind has in every language, and the words the
// Rust crate says it in.

import { KindedError, type Message, kindsOf, saysOf } from '@nightworksio/lunarlight-said';

import * as messages from './messages.ts';

/** One of the three texts of a merge. */
export type Version = 'base' | 'ours' | 'theirs';

/** Every version, in the order a merge reads them. */
export const VERSIONS: readonly Version[] = ['base', 'ours', 'theirs'];

/** Why three texts are not merged. */
export type Kind = 'too_many_lines' | 'too_many_edits';

/** What each kind says, without which text or how much, in the order the crate declares them. */
const SAID: Readonly<Record<Kind, () => Message>> = {
    too_many_lines: messages.kindTooManyLines,
    too_many_edits: messages.kindTooManyEdits,
};

/** Every kind, in the order the Rust crate declares them. */
export const KINDS: readonly Kind[] = kindsOf(SAID);

/** What `kind` says, without which text or how much. */
export const says: (kind: Kind) => string = saysOf(SAID);

/**
 * Why three texts were refused, and which of them it is about. It holds nothing of a text: a text
 * may be anything its author wrote, a credential included, and an error is the thing most often
 * printed.
 */
export class MergeError extends KindedError<Kind> {
    override readonly name = 'MergeError';
    /** The text it is about: the one with too many lines, or the side that differs by too many. */
    readonly version: Version;
    /** The limit the texts passed. */
    readonly most: number;

    /** @internal */
    constructor(kind: Kind, version: Version, most: number) {
        const message = messages.partOf(version, SAID[kind](), most);
        super(kind, message);
        this.version = version;
        this.most = most;
    }
}
