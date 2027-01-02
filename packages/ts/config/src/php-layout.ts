// Where a PHP file's lines and elements are, and how it writes what it holds, as the Rust crate
// reads them before an edit writes: so that what is written looks as if the file's author had.

import { lineEnd } from '@nightworksio/lunarlight-shared';

import type { Quote } from './php-literal.ts';
import { closeOf, type Item, type PhpArray } from './php-read.ts';
import { Scan } from './php-scan.ts';

/** @internal How many characters `text` is, a pair of surrogates one, as a column counts them. */
export function chars(text: string): number {
    return text.replaceAll(/[\u{10000}-\u{10ffff}]/gu, ' ').length;
}

/** @internal What is after an element: its comma, past it, and the next line where only space is between. */
export interface Tail {
    readonly comma: number | undefined;
    readonly after: number;
    readonly line: number | undefined;
}

/** @internal How the file writes what it holds: its quotes, its indentation, its commas, its line end. */
export interface Style {
    readonly quote: Quote;
    readonly unit: string;
    readonly trailing: boolean;
    readonly end: string;
}

/** @internal A file's text, and where things are in it. */
export class Layout {
    readonly scan: Scan;
    readonly text: string;

    constructor(text: string) {
        this.text = text;
        this.scan = new Scan(text);
    }

    /** Where the line `at` is on starts. */
    lineStart(at: number): number {
        return this.text.lastIndexOf('\n', at - 1) + 1;
    }

    /** The space the line `at` is on starts with. */
    indent(at: number): string {
        return this.#indentOfLine(this.lineStart(at));
    }

    /** The space the line that starts at `start` starts with. */
    #indentOfLine(start: number): string {
        let end = start;
        while (this.text[end] === ' ' || this.text[end] === '\t') {
            end += 1;
        }
        return this.text.slice(start, end);
    }

    /** Whether nothing but space and comments is before `at` on its line. */
    heads(at: number): boolean {
        return this.#spaceOnly(this.lineStart(at), at);
    }

    /** Whether nothing but space and comments is from `start` to `at`. */
    #spaceOnly(start: number, at: number): boolean {
        try {
            return this.scan.space(start) === at;
        } catch {
            return false;
        }
    }

    /** The start of the next line where only space and comments are between `at` and it. */
    restOfLine(at: number): number | undefined {
        let next = at;
        for (;;) {
            // An element is in an array, so a line is past it, or what closes the array.
            const character = this.text[next];
            if (character === '\n') {
                return next + 1;
            }
            // Space and comments, up to the line end they hold: what is past it is the next line's.
            const after = this.scan.space(next);
            const feed = this.text.slice(next, after).indexOf('\n');
            const end = feed === -1 ? after : next + feed;
            if (end === next) {
                return undefined;
            }
            next = end;
        }
    }

    /** What is after `item`. */
    tail(item: Item): Tail {
        const next = this.scan.space(item.end);
        const comma = this.text[next] === ',' ? next : undefined;
        const after = comma === undefined ? item.end : comma + 1;
        return { comma, after, line: this.restOfLine(after) };
    }

    /** Where what is before the element at `index` of `array` ends: the element before it, or the bracket. */
    lower(array: PhpArray, index: number): number {
        const before = array.items[index - 1];
        return before === undefined ? array.open : this.tail(before).after;
    }

    /**
     * Where `item`, an element on lines of its own after `lower`, starts with the comments above
     * it: the first of the lines of comments straight above its own line.
     */
    blockStart(lower: number, item: Item): number {
        let start = this.lineStart(item.start);
        // The line `lower` is on holds the element before, or the array's bracket, which nothing
        // above it belongs to, so the lines looked at end there.
        for (;;) {
            const end = start - 1;
            const above = this.lineStart(end);
            // What a line ends with says nothing of how it starts. An attribute, `#[`, starts an
            // element, so none is on a line between two.
            const line = this.text.slice(above + this.indent(above).length, end);
            const comment =
                line.startsWith('//') ||
                line.startsWith('/*') ||
                line.startsWith('*') ||
                line.startsWith('#');
            if (above <= this.lineStart(lower) || !comment) {
                return start;
            }
            start = above;
        }
    }

    /** Whether the elements of `array` are on lines of their own. */
    lined(array: PhpArray): boolean {
        const first = array.items[0]?.start ?? closeOf(array);
        return this.text.slice(array.open, first).includes('\n');
    }

    /** The elements the one at `index` is aligned with: on lines of their own, with nothing between. */
    group(array: PhpArray, index: number): [number, number] {
        const items = array.items;
        const own = (at: number): Item | undefined => {
            const item = items[at];
            return item !== undefined && this.heads(item.start) ? item : undefined;
        };
        const next = (at: number): boolean => {
            const item = items[at];
            const below = own(at + 1);
            if (item === undefined || below === undefined) {
                return false;
            }
            const tail = this.tail(item);
            return tail.line === this.blockStart(tail.after, below);
        };
        if (own(index) === undefined) {
            return [index, index];
        }
        let start = index;
        // There is no element before the first, so `next` stops there.
        while (next(start - 1)) {
            start -= 1;
        }
        let end = index;
        while (next(end)) {
            end += 1;
        }
        return [start, end + 1];
    }

    /**
     * The column the `=>` of the elements `group` of `array` are aligned in: where two or more have
     * a key, each `=>` is in that column, and one has more than a space before it.
     */
    aligned(array: PhpArray, group: readonly [number, number]): number | undefined {
        let column: number | undefined;
        let keyed = 0;
        let padded = false;
        for (const item of array.items.slice(group[0], group[1])) {
            if (item.key === undefined || item.arrow === undefined) {
                continue;
            }
            const at = this.column(item.arrow);
            if (column !== undefined && column !== at) {
                return undefined;
            }
            column = at;
            keyed += 1;
            padded ||= item.arrow - item.key.end > 1;
        }
        return keyed > 1 && padded ? column : undefined;
    }

    /** The column of `at`, in characters from the start of its line. */
    column(at: number): number {
        return chars(this.text.slice(this.lineStart(at), at));
    }

    /** How the file writes what `root` holds. */
    style(root: PhpArray): Style {
        const arrays = arraysIn(root);
        const quotes = arrays.flatMap((array) => array.items.flatMap((item) => this.#quotes(item)));
        let withComma = 0;
        let without = 0;
        let unit: string | undefined;
        for (const array of arrays) {
            const lined = this.lined(array);
            const last = array.items.at(-1);
            if (lined && last !== undefined) {
                const comma = this.tail(last).comma !== undefined;
                withComma += comma ? 1 : 0;
                without += comma ? 0 : 1;
            }
            unit ??= lined ? this.#unit(array) : undefined;
        }
        const single = quotes.filter((quote) => quote === "'").length;
        const double = quotes.filter((quote) => quote === '"').length;
        return {
            quote: double > single ? '"' : "'",
            unit: unit ?? '    ',
            trailing: withComma >= without,
            end: lineEnd(this.text),
        };
    }

    /**
     * What the first element of `array` on a line of its own is indented by, past the array's line.
     *
     * An element heads its line only where a line ends between it and what is before it, and that
     * line starts in the space between the two. Where none ends there, a comma is in that space,
     * and it does not: a line ends before the first element of an array on lines of its own.
     * Reading only that space, and never back over a line other elements share, keeps this linear
     * in the file: a file of many elements on one line would be read back over for each of them.
     */
    #unit(array: PhpArray): string | undefined {
        let outer: string | undefined;
        let gap = array.open;
        for (const item of array.items) {
            const from = gap;
            gap = item.end;
            const start = from + this.text.slice(from, item.start).lastIndexOf('\n') + 1;
            if (!this.#spaceOnly(start, item.start)) {
                continue;
            }
            outer ??= this.indent(array.start);
            const inner = this.#indentOfLine(start);
            if (inner.startsWith(outer) && inner.length > outer.length) {
                return inner.slice(outer.length);
            }
        }
        return undefined;
    }

    /** The marks the key and the text of `item` start with, past a `b`: a string's quote, or no quote. */
    #quotes(item: Item): (string | undefined)[] {
        const starts = item.key === undefined ? [] : [item.key.start];
        if (item.value.kind === 'text') {
            starts.push(item.value.start);
        }
        return starts.map((at) => {
            const skip = this.text[at] === 'b' || this.text[at] === 'B' ? 1 : 0;
            return this.text[at + skip];
        });
    }
}

/** `root` and every array within it, an array's own before those found after it, as a stack takes them. */
function arraysIn(root: PhpArray): PhpArray[] {
    const found: PhpArray[] = [];
    const arrays = [root];
    for (let array = arrays.pop(); array !== undefined; array = arrays.pop()) {
        found.push(array);
        for (const item of array.items) {
            if (item.value.kind === 'array') {
                arrays.push(item.value.array);
            }
        }
    }
    return found;
}
