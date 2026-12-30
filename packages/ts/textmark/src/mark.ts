import {
    byteLength,
    textOf,
    trimmedWhiteEnd,
    trimmedWhiteStart,
    utf8,
    wellFormed,
} from '@nightworksio/lunarlight-shared';
import type { Message, Said, Says } from '@nightworksio/lunarlight-said';

import { end, start } from './marker.ts';
import * as messages from './messages.ts';

/** The longest name, in bytes of UTF-8. A gettext catalog names a text by its source, which may be a paragraph. */
export const MOST_NAME = 4096;

/** Why a text was not marked, by the name it has in every language. */
export type NotMarkedKind = 'no_name' | 'name_too_long' | 'part_out_of_place';

/** What each kind says. */
const SAID: Readonly<Record<NotMarkedKind, () => Message>> = {
    no_name: messages.noName,
    name_too_long: () => messages.nameTooLong(MOST_NAME),
    part_out_of_place: messages.partOutOfPlace,
};

/** A name that is none, or a part to mark out of its place. */
export class NotMarked extends Error implements Says {
    override readonly name = 'NotMarked';
    /** What it says, in no language. */
    readonly said: Said;
    /** Why, by the name it has in every language. */
    readonly kind: NotMarkedKind;

    /** @internal */
    constructor(kind: NotMarkedKind) {
        const message = SAID[kind]();
        super(message.english);
        this.said = message.said;
        this.kind = kind;
    }
}

/**
 * `text` with `name` around it, within the white space it begins and ends with.
 *
 * ```ts
 * read(`Error: ${mark('Sign in failed', 'auth.failed')}.`).marks[0]?.name; // 'auth.failed'
 * ```
 *
 * @throws {@link NotMarked} for a name of nothing, or one longer than {@link MOST_NAME} bytes
 */
export function mark(text: string, name: string): string {
    return around(wellFormed(text), markers(name));
}

/**
 * `text` with `name` around each of `parts`, ranges of its bytes, and the rest of it as it is: for a
 * message that says one of several texts, such as `{0} None|[1,*] Some`, whose parts are `None` and
 * `Some`.
 *
 * @throws {@link NotMarked} as {@link mark}, and then for a part that starts before the one before
 * it ends, that ends before it starts or past the text, or that starts or ends within a character
 */
export function markEach(
    text: string,
    name: string,
    parts: readonly (readonly [start: number, end: number])[],
): string {
    const both = markers(name);
    const bytes = utf8(text);
    let written = '';
    let at = 0;
    for (const [from, to] of parts) {
        written += between(bytes, at, from) + around(between(bytes, from, to), both);
        at = to;
    }
    return written + between(bytes, at, bytes.length);
}

/**
 * The text of `bytes` between two places, each between two characters. One past the end is refused by
 * the text after it, which would end before it starts.
 */
function between(bytes: Uint8Array, from: number, to: number): string {
    const placed = Number.isInteger(from) && Number.isInteger(to);
    const text = placed && from <= to ? textOf(bytes.subarray(from, to)) : undefined;
    if (text === undefined) {
        throw new NotMarked('part_out_of_place');
    }
    return text;
}

/** The markers of `name`, the one before a text and the one after it. */
function markers(name: string): readonly [string, string] {
    if (name === '') {
        throw new NotMarked('no_name');
    }
    if (byteLength(name) > MOST_NAME) {
        throw new NotMarked('name_too_long');
    }
    return [start(name), end(name)];
}

/** `text` between its markers, which are within the white space around it. */
function around(text: string, [before, after]: readonly [string, string]): string {
    const rest = trimmedWhiteStart(text);
    const said = trimmedWhiteEnd(rest);
    const lead = text.slice(0, text.length - rest.length);
    return lead + before + said + after + rest.slice(said.length);
}
