// The markers the spans of a text are written as.
import type { Range } from './scan.ts';
import { MARKER, OVERLONG, type Span } from './span.ts';
import { type LeftOpen, type Mark, type Shown, type Value, longest, shownWith } from './taken.ts';

/** The markers that spans are written as. */
export interface Marked {
    /**
     * Where the text starts to be written: past what a span that began before the part covers, as a
     * marker written earlier answers for it.
     */
    from: number;
    readonly marks: Mark[];
    /** How far the last mark, or a span before the part, stands for. */
    covered: number;
    /**
     * Whether the last mark goes on over the lines of a private key after the one the key begins on.
     * What is in those names it no more.
     */
    joined: boolean;
}

/**
 * Takes out the last mark of `found` where it goes on past `end` and is named, and so is not written
 * yet: a value of another name that starts further on and overlaps it would make it the plain marker.
 */
export function leftOpen(
    found: Marked,
    end: number,
): (Mark & { readonly shown: Uint8Array }) | undefined {
    const last = found.marks.at(-1);
    if (
        found.covered <= end ||
        found.joined ||
        last === undefined ||
        typeof last.shown === 'string'
    ) {
        return undefined;
    }
    found.marks.pop();
    return { ...last, shown: last.shown };
}

/**
 * The markers `spans` are written as, in a part that starts at `from`. Spans that overlap, or that
 * join the one before, are one marker, shown as each span of it is by `shown`, the order of its rule,
 * but for what is on the lines of a private key after the one it begins on: a stream has written the
 * marker by then. A mark that the text before left `open` goes on from `from`.
 *
 * A marker is written between the quote of a span that asks for one where it stands for exactly that
 * span. Where it stands for more, what is around the span is gone with it, and so is what the quotes
 * were for.
 */
export function marked(
    spans: readonly Span[],
    from: number,
    shown: (order: number) => Shown,
    open?: LeftOpen,
): Marked {
    // What follows the last break of a text is a line of nothing. Whether the key goes on there is
    // said by what comes after it.
    const sorted = spans
        .filter(({ start, end, joins }) => joins !== true || start !== end)
        .toSorted((one, other) => one.start - other.start || one.order - other.order);
    const marks: Mark[] = open === undefined ? [] : [{ ...open, start: from, end: from }];
    const found: Marked = { from, marks, covered: from, joined: false };
    // Where in this text the last mark starts: one left open, nowhere.
    let begun: number | undefined;
    // The quote that a span asks the last mark to be written between, and where that span ends.
    let quoted: Quoted | undefined;
    for (const span of sorted) {
        const { start, end, order, joins } = span;
        const taken = order !== MARKER;
        const starts = start > found.covered || (start === found.covered && joins !== true);
        if (found.marks.length === 0 && starts) {
            found.from = found.covered;
        }
        found.covered = Math.max(found.covered, end);
        const last = found.marks.at(-1);
        if (starts) {
            quoteLast(found.marks, quoted);
            quoted = asked(span);
            found.joined = false;
            begun = start;
            found.marks.push({
                start,
                end: found.covered,
                order,
                taken,
                shown: shown(order),
                value: valueOf(span),
            });
        } else if (last !== undefined) {
            if (start === begun) {
                last.value = longest(last.value, valueOf(span));
                quoted = asked(span) ?? quoted;
            }
            goesOn(found, last, span, shown);
        }
    }
    quoteLast(found.marks, quoted);
    if (found.marks.length === 0) {
        found.from = found.covered;
    }
    return found;
}

/**
 * What a marker of `span` is drawn from. What is of a line too long to be read, or of the lines after
 * the one a private key begins on, is a part alone.
 */
function valueOf({ end, order, part }: Span): Value {
    return { end, part: part === true || order === OVERLONG };
}

/** The quote a span asks its mark to be written between, and where the span ends. */
interface Quoted {
    readonly end: number;
    readonly quote: Range;
}

/**
 * Has `last`, the last mark of `found`, stand for `span` as well. A known value that holds a marker
 * from its first byte is what the mark is written and counted for.
 */
function goesOn(found: Marked, last: Mark, span: Span, shown: (order: number) => Shown): void {
    last.end = found.covered;
    // Markers are apart, so what overlaps one that is left is taken.
    if (!last.taken) {
        last.order = span.order;
        last.taken = true;
    }
    found.joined ||= span.joins === true;
    if (!found.joined) {
        last.shown = shownWith(last.shown, shown(span.order));
    }
}

/** The quote `span` asks its mark to be written between, where it asks for one. */
function asked({ end, quote }: Span): Quoted | undefined {
    return quote && { end, quote };
}

/** Writes the last of `marks` between `quoted`'s quote, where it stands for exactly what ends there. */
function quoteLast(marks: Mark[], quoted: Quoted | undefined): void {
    const last = marks.at(-1);
    if (last !== undefined && quoted?.end === last.end) {
        last.quote = quoted.quote;
    }
}
