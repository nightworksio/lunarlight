// Where an item is added to an array: after its last, as a person would write it.

import { indentAt, lineEnd, spliced } from '@nightworksio/lunarlight-shared';

import type { Node } from './document.ts';
import { lineOf } from './header.ts';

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
    // after the last item follows the new one, as the author ends the array's items. The spaces
    // after a `,` are read only after one, so no run of spaces is split two ways and the pattern
    // never backtracks.
    // Sticky, from `end`, so the rest of the file is not copied to be read.
    const after = /[ \t]*(?:(,)[ \t]*)?(?:#[^\r\n]*)?\r?\n/uy;
    after.lastIndex = end;
    const line = after.exec(text);
    if (line !== null) {
        const comma = line[1] === ',';
        const next = end + line[0].length;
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
