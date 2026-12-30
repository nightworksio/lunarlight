import { longerThan, textOf as decoded } from '@nightworksio/lunarlight-shared';
import type { Message, Said, Says } from '@nightworksio/lunarlight-said';

import * as messages from './messages.ts';

/** The longest tag that is read, in bytes. The RFC sets no limit, and a tag often comes from a stranger. */
export const MOST_BYTES = 128;

const SAID = {
    too_long: (): Message => messages.tagTooLong(MOST_BYTES),
    not_utf8: (): Message => messages.tagNotUtf8(),
    malformed: (subtag: string): Message => messages.tagMalformed(subtag),
    repeated: (subtag: string): Message => messages.tagRepeated(subtag),
    unregistered: (subtag: string): Message => messages.tagUnregistered(subtag),
    unspellable: (part: string): Message => messages.tagUnspellable(part),
    no_likely_subtags: (language: string): Message => messages.tagNoLikelySubtags(language),
} as const;

/** The kind of a {@link TagError}: the name it has in every language. */
export type Kind = keyof typeof SAID;

/**
 * Why a text is not a language tag, or not one that can be used.
 *
 * It may hold a part of the text, which can be anything: the message quotes it as Rust's `{:?}`
 * does, so that it reads the same in every language. The part is what makes the message useful,
 * so it is kept, and it is bounded, since no tag longer than {@link MOST_BYTES} is read; what the
 * error says in no language keeps it private.
 */
export class TagError extends Error implements Says {
    override readonly name = 'TagError';
    readonly kind: Kind;
    /**
     * The subtag: the one that cannot be where it is, which is empty where two hyphens meet; the
     * variant or the letter of the extension that is there twice; or the one that is not in the
     * registry. Empty for a tag that is too long. For a `Spelling` that cannot say a part,
     * that part, as the side it was found on writes it: `euro` of `de_DE@euro`. For a language
     * CLDR knows nothing of, that language.
     */
    readonly subtag: string;
    /** What it says in no language, the subtag private in it. */
    readonly said: Said;

    constructor(kind: Kind, subtag = '') {
        const message = SAID[kind](subtag);
        super(message.english);
        this.said = message.said;
        this.kind = kind;
        this.subtag = subtag;
    }
}

/** Whether `text` is longer than {@link MOST_BYTES} in UTF-8, as the Rust crate counts it. */
export function tooLong(text: string): boolean {
    return longerThan(text, MOST_BYTES);
}

/**
 * The text of a tag handed over as bytes. The length is checked first, so a stranger's long run of
 * bytes is refused before any of it is decoded.
 *
 * @throws {@link TagError} of kind `too_long` for more than {@link MOST_BYTES} bytes, and `not_utf8`
 *   for bytes that are not UTF-8.
 */
export function textOf(bytes: Uint8Array): string {
    if (bytes.length > MOST_BYTES) {
        throw new TagError('too_long');
    }
    const text = decoded(bytes);
    if (text === undefined) {
        throw new TagError('not_utf8');
    }
    return text;
}
