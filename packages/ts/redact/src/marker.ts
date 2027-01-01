// What a marker has to be to be told from the text around it.
import { isWellFormed, same, utf8 } from '@nightworksio/lunarlight-shared';

import { isBlank } from './bytes.ts';

/**
 * The fewest bytes a marker has. A shorter one is a sign text is full of, `*` or `-`, which a known
 * value holds more often than not, and a reader searching a log for it finds everywhere.
 */
export const SHORTEST_MARKER = 3;

/** Why a text that replaces a known value is refused. Not which, as it may hold one. */
export const REPLACEMENT: string = [
    'a text that replaces a known value cannot stand in its place;',
    `use one line of text, ${SHORTEST_MARKER} bytes or more, that holds no known value`,
    'and neither begins nor ends as it or another marker does, such as [GONE]',
].join(' ');

/**
 * Whether `marker` can be told from what is around it: one line of at least
 * {@link SHORTEST_MARKER} bytes, not blank, and not ending the way it begins. `***` beside an
 * asterisk could be found in two places, and a second pass would read another text than the first
 * wrote.
 *
 * It is text, with no half of a pair of surrogates, as it is in every language: a marker is what a
 * reader searches a log for.
 */
export function standsAlone(marker: string): boolean {
    const bytes = utf8(marker);
    return (
        bytes.length >= SHORTEST_MARKER &&
        isWellFormed(marker) &&
        !isBlank(marker) &&
        !/[\n\r]/.test(marker) &&
        !beginsWithin(bytes, bytes)
    );
}

/**
 * Whether `text`, which replaces a known value, can be told from what is around it, and from each of
 * `others`, the markers a redactor writes beside it: none of them begins within another, or as
 * another does.
 */
export function isToldApart(text: string, others: readonly Uint8Array[]): boolean {
    const bytes = utf8(text);
    return (
        standsAlone(text) &&
        others
            .filter((other) => !same(other, bytes))
            .every((other) => {
                const length = Math.min(other.length, bytes.length);
                return !(
                    beginsWithin(bytes, other) ||
                    beginsWithin(other, bytes) ||
                    same(other.subarray(0, length), bytes.subarray(0, length))
                );
            })
    );
}

/**
 * Whether `other` begins within `marker`, past its start, so that the end of `marker` may be the
 * beginning of `other`. Of a marker `x[`, an `x` before `[REDACTED:DB]` would be found as one, and be
 * kept from the rules that take it out where another marker follows.
 */
export function beginsWithin(marker: Uint8Array, other: Uint8Array): boolean {
    return marker.some((_, at) => {
        const end = marker.subarray(at, at + other.length);
        return at > 0 && same(end, other.subarray(0, end.length));
    });
}
