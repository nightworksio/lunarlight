// Where an item is added to an array: after its last, as a person would write it.

import { indentAt, lineEnd, spliced } from '@nightworksio/lunarlight-shared';

import type { Node } from './document.ts';
import { lineAfter, lineOf } from './header.ts';

/** `text` with the item `written` after the last item of the array `held`, as `Toml.push` says. */
export function itemAdded(text: string, held: Node, written: string): string {
    const last = held.members.at(-1);
    if (last === undefined) {
        // An array is `[` and `]` at least, so what is between them is within its value.
        const within: [number, number] = [held.value[0] + 1, held.value[1] - 1];
        const blank = /^[ \t]*$/u.test(text.slice(...within));
        return spliced(text, within[0], blank ? within[1] : within[0], written);
    }
    const [start, end] = last;
    if (!text.slice(held.value[0], start).includes('\n')) {
        return spliced(text, end, end, `, ${written}`);
    }
    const indent = indentAt(text, lineOf(text, start));
    const ending = lineEnd(text);
    // Where the last item's line holds nothing after it but a `,` and a comment, the new item is
    // a line of its own after that line, and the comment stays with the item it is about. A `,`
    // after the last item follows the new one, as the author ends the array's items.
    const line = lineAfter(text, end);
    if (line !== undefined) {
        const { comma, next } = line;
        return (
            text.slice(0, end) +
            (comma ? '' : ',') +
            text.slice(end, next) +
            `${indent}${written}${comma ? ',' : ''}${ending}` +
            text.slice(next)
        );
    }
    return spliced(text, end, end, `,${ending}${indent}${written}`);
}
