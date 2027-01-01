// The marks in what a message says: its markup, and the tags in its text, each as its kind
// (`open`, `close` or `standalone`), its name and where it is; and where in a text its tags are.
import type { Pattern, Text } from './tree.ts';

export type Mark = readonly ['open' | 'close' | 'standalone', string, number, number];

/** Tags that nothing closes. */
const VOID: ReadonlySet<string> = new Set(['br', 'hr', 'img', 'input', 'wbr']);

/** The marks of a pattern, without those of the variants within it. */
export function marksOf(pattern: Pattern): Mark[] {
    const marks = new Marks();
    for (const part of pattern) {
        if (part.type === 'text') {
            marks.text(part);
        } else if (part.type === 'markup') {
            marks.found.push([part.kind, part.name, part.start, part.end]);
        }
    }
    return marks.found;
}

/** A part of a text that is of a tag: where it starts in the text as it is read, and where it ends. */
export type Tag = readonly [number, number];

/**
 * Where the tags of a pattern are in its texts, by the place of each text in the pattern.
 *
 * They are the tags {@link marksOf} finds, each from its `<` to its `>`, so a tag with a value in
 * it, as `<a href="{url}">`, is in the text before the value and in the one after it. A `<` that
 * starts no tag, and a tag no `>` of the pattern ends, are text like any other.
 */
export function tagged(pattern: Pattern): ReadonlyMap<number, readonly Tag[]> {
    const tags = new Tags();
    for (const [at, part] of pattern.entries()) {
        if (part.type === 'text') {
            tags.text(at, part);
        }
    }
    return tags.found;
}

/** The marks that open something nothing closes, or close what is not open. */
export function unpaired(marks: readonly Mark[]): Mark[] {
    const open: Mark[] = [];
    const lonely: Mark[] = [];
    for (const mark of marks) {
        if (mark[0] === 'open') {
            open.push(mark);
        } else if (mark[0] === 'close') {
            if (open.at(-1)?.[1] === mark[1]) {
                open.pop();
            } else {
                lonely.push(mark);
            }
        }
    }
    return [...lonely, ...open];
}

class Marks {
    readonly found: Mark[] = [];
    /** The tag whose `>` is still to come: its attributes may have values in them, as in `<a href="{url}">`. */
    #within: Mark | undefined = undefined;

    text(part: Text): void {
        let rest = part.text;
        for (;;) {
            if (this.#within !== undefined) {
                const close = rest.indexOf('>');
                if (close < 0) {
                    return;
                }
                const inside = rest.slice(0, close);
                const [kind, name, start, end] = this.#within;
                const alone = inside.endsWith('/') || VOID.has(name);
                this.found.push([alone ? 'standalone' : kind, name, start, end]);
                this.#within = undefined;
                rest = rest.slice(close + 1);
            }
            const open = rest.indexOf('<');
            if (open < 0) {
                return;
            }
            rest = rest.slice(open + 1);
            this.#within = tag(rest, part);
        }
    }
}

class Tags {
    readonly found: Map<number, Tag[]> = new Map<number, Tag[]>();
    /** What the tag whose `>` is still to come has in the texts before the one that is read. */
    #open: (readonly [number, Tag])[] | undefined = undefined;

    text(at: number, part: Text): void {
        const { text } = part;
        // Where the open tag starts in this text, and where it is read from.
        let start = 0;
        let from = 0;
        for (;;) {
            if (this.#open !== undefined) {
                const close = text.indexOf('>', from);
                if (close < 0) {
                    this.#open.push([at, [start, text.length]]);
                    return;
                }
                from = close + 1;
                const parts: readonly (readonly [number, Tag])[] = [
                    ...this.#open,
                    [at, [start, from]],
                ];
                for (const [place, piece] of parts) {
                    this.found.set(place, [...(this.found.get(place) ?? []), piece]);
                }
                this.#open = undefined;
            }
            start = text.indexOf('<', from);
            if (start < 0) {
                return;
            }
            from = start + 1;
            this.#open = tag(text.slice(from), part) === undefined ? undefined : [];
        }
    }
}

/**
 * A tag's name after its `<`, or its `</`, and what ends it. The name is a letter and then letters,
 * digits, `-`, `_`, `.` and `:`, as HTML's custom elements and XML's prefixes write one. White
 * space, a `/`, a `>` or the end of the text is after it, and what has anything else there is no
 * tag: `<ann@example.org>` is an address in brackets.
 */
const NAMED = /^(\/?)([A-Za-z][\w.:-]*)(?=[\t\n\f\r />]|$)/;

/** The tag whose `<` is before `text`, if it is one. */
function tag(text: string, part: Text): Mark | undefined {
    const found = NAMED.exec(text);
    return found === null
        ? undefined
        : [found[1] === '/' ? 'close' : 'open', String(found[2]), part.start, part.end];
}
