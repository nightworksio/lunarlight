// The properties a scalar may be written with, an anchor and a tag in either order, found where they
// are written. Every character looked for is ASCII, so a text is read alike as its characters or as
// its UTF-16 code units: no unit of a character past ASCII is one of them.

/** The white space and the line ends between properties; nothing past the text is none. @internal */
export const BLANKS: readonly (string | undefined)[] = [' ', '\t', '\n', '\r'];

/**
 * What ends a tag or an anchor on a scalar: white space, a line end, the end of the text, or a flow
 * indicator that ends an entry. A scalar never starts with `[` or `{`.
 */
const ENDS: ReadonlySet<string | undefined> = new Set([...BLANKS, ',', ']', '}', undefined]);

/** What ends a comment: a line end or the end of the text. */
const LINE_ENDS: ReadonlySet<string | undefined> = new Set(['\n', '\r', undefined]);

/** The properties that start somewhere: the tag among them as it is written, and where the last ends. */
export interface Properties {
    readonly tag: string | undefined;
    readonly end: number;
}

/**
 * The properties that start at `at` of `text`, up to `most` of them, or all, white space and comments
 * between them: where there are none, they end at `at`. A tag is `!` and what follows up to a
 * space, a line end or a flow indicator, or a verbatim tag, `!<` up to its `>`. @internal
 */
export function properties(text: ArrayLike<string>, at: number, most?: number): Properties {
    const limit = most ?? Infinity;
    let tag: string | undefined;
    let end = at;
    let start = at;
    for (let count = 0; count < limit; count++) {
        const first = text[start];
        if (first !== '!' && first !== '&') {
            break;
        }
        const past = propertyEnd(text, start);
        if (first === '!') {
            tag = Array.prototype.slice.call(text, start, past).join('');
        }
        end = past;
        start = blanks(text, past);
    }
    return { tag, end };
}

/**
 * Where the tag or the anchor that starts at `start` of `text` ends: past a verbatim tag's `>`, or
 * at what ends any other.
 */
function propertyEnd(text: ArrayLike<string>, start: number): number {
    if (text[start] === '!' && text[start + 1] === '<') {
        // A text other than the one read may not close it.
        const close = Array.prototype.indexOf.call(text, '>', start);
        return close === -1 ? text.length : close + 1;
    }
    let past = start;
    while (!ENDS.has(text[past])) {
        past++;
    }
    return past;
}

/**
 * Where the scalar whose properties start at `at` of `text` starts itself: past them, and the white
 * space and the comments that may stand between them and it. One with no properties starts at
 * `at`, where there is no white space and no comment. @internal
 */
export function own(text: ArrayLike<string>, at: number): number {
    return blanks(text, properties(text, at).end);
}

/** `at` of `text` moved past white space, line ends and comments. @internal */
export function blanks(text: ArrayLike<string>, at: number): number {
    let next = at;
    for (;;) {
        while (BLANKS.includes(text[next])) {
            next++;
        }
        if (text[next] !== '#') {
            return next;
        }
        while (!LINE_ENDS.has(text[next])) {
            next++;
        }
    }
}
