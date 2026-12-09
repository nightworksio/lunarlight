// Regions of a file somebody else owns, which the caller writes and owns, as the Rust crate's
// `Regions` reads and writes them.

import { ConfigError } from './error.ts';
import type { Limits } from './limits.ts';
import { breaks, lineEnd, linesOf } from './lines.ts';

/** One region found intact: its owner, where its lines start and end, and its body. */
type Found = readonly [owner: string, start: number, end: number, body: string];

/** A line that is one of the marks, and the owner it names. */
type Mark = readonly ['opens' | 'closes', string];

/**
 * The marks of the caller's regions: a region is marked out by a line before and a line after, both
 * naming whose it is. The opening line is `opens`, the owner and the note; the closing line is
 * `closes` and the owner. Which lines are the caller's is decided by finding both marks exactly as
 * written: a region whose marks were edited or removed is not found at all, so nothing is taken
 * out. A line ends at `\n`, a `\r` before which is part of its end, and a line a region adds takes
 * the file's first line end.
 */
export class Regions {
    readonly opens: string;
    readonly closes: string;
    readonly note: string;
    /** The bounds of the file {@link Regions.put} and {@link Regions.carried} read and write. */
    readonly limits: Limits;

    /** @throws {ConfigError} `marks` where either is empty or holds a line end, or one starts the other */
    constructor(opens: string, closes: string, note = '', limits: Limits = {}) {
        const apart = !opens.startsWith(closes) && !closes.startsWith(opens);
        if (
            opens.trim() === '' ||
            closes.trim() === '' ||
            breaks(opens + closes + note) ||
            !apart
        ) {
            throw new ConfigError('marks');
        }
        this.opens = opens;
        this.closes = closes;
        this.note = note;
        this.limits = limits;
    }

    /** The line that opens `owner`'s region. */
    opening(owner: string): string {
        return this.opens + owner + this.note;
    }

    /** The line that closes `owner`'s region. */
    closing(owner: string): string {
        return this.closes + owner;
    }

    /** What `owner`'s region holds, where `text` has one intact. */
    within(text: string, owner: string): string | undefined {
        return this.#found(text).find((found) => found[0] === owner)?.[3];
    }

    /** The owner of every region `text` holds intact, in the order they stand. */
    owners(text: string): string[] {
        return this.#found(text).map((found) => found[0]);
    }

    /** Whether `text` holds a line that opens a region, intact or not. */
    holds(text: string): boolean {
        return text.split('\n').some((line) => line.startsWith(this.opens));
    }

    /** `text` with `owner`'s region taken out, exactly the lines {@link Regions.put} added. */
    without(text: string, owner: string): string | undefined {
        const found = this.#found(text).find((region) => region[0] === owner);
        return found === undefined ? undefined : text.slice(0, found[1]) + text.slice(found[2]);
    }

    /**
     * `text` with `owner`'s region holding `body`, set apart at the end of the file by a blank line.
     * Every region the file holds for that owner is taken out first, so there is only ever one: each
     * found intact, and each that taking one out leaves intact.
     *
     * @throws {ConfigError} `line_break` where the owner holds a line end, `key` where it is empty,
     * `body` where a line of the body starts as one of the marks, and `too_large` and
     * `too_many_lines` for a file past the limits, or one the region would make so
     */
    put(text: string, owner: string, body: string): string {
        if (breaks(owner)) {
            throw new ConfigError('line_break');
        }
        if (owner === '') {
            throw new ConfigError('key');
        }
        if (
            body
                .split('\n')
                .some((line) => line.startsWith(this.opens) || line.startsWith(this.closes))
        ) {
            throw new ConfigError('body');
        }
        linesOf(text, this.limits);
        const end = lineEnd(text);
        let written = this.#cleared(text, owner);
        if (written !== '') {
            written += (written.endsWith('\n') ? '' : end) + end;
        }
        written += this.opening(owner) + end + body;
        if (body !== '' && !body.endsWith('\n')) {
            written += end;
        }
        written += this.closing(owner) + end;
        linesOf(written, this.limits);
        return written;
    }

    /**
     * `desired` with every region `onDisk` holds intact carried into it, in order.
     *
     * @throws {ConfigError} `too_large` and `too_many_lines` for a file on disk past the limits, and
     * as {@link Regions.put} of each region, whose body read intact is never refused but whose file
     * may grow past them
     */
    carried(onDisk: string, desired: string): string {
        linesOf(onDisk, this.limits);
        return this.#found(onDisk).reduce(
            (text, [owner, , , body]) => this.put(text, owner, body),
            desired,
        );
    }

    /**
     * `text` with every region of `owner` taken out, in one pass, as the Rust crate takes them out.
     *
     * Taking out the first region found and looking again until none is left gives this answer
     * too, as each region taken out is two marks with none between them, which no other region
     * taken out changes. So each mark kept is held on a stack: a closing line of the owner takes out
     * the region that the opening line on top of the stack starts, and is kept itself where any
     * other mark is on top. What stands before a region's opening line, which says whether the
     * blank line before it goes with it, is what is kept by then.
     */
    #cleared(text: string, owner: string): string {
        let kept = '';
        // Each mark kept: where the region an opening line of the owner starts, or nothing for any
        // other mark.
        const marks: (number | undefined)[] = [];
        for (const line of lines(text)) {
            const [mark, named] = this.#mark(line) ?? [];
            const start = marks.at(-1);
            if (mark === 'closes' && named === owner && start !== undefined) {
                marks.pop();
                kept = kept.slice(0, start);
                continue;
            }
            if (mark !== undefined) {
                const opened = mark === 'opens' && named === owner;
                marks.push(opened ? setApart(kept, kept.length) : undefined);
            }
            kept += line;
        }
        return kept;
    }

    /**
     * Every region in `text` whose two marks are both intact, in the order they stand. An opening
     * line pairs with the mark after it alone: where that is a closing line that names the same
     * owner, the two are a region. A closing line ends what any opening line before it opened,
     * whatever owner it names, and a second opening line takes the first one's place.
     */
    #found(text: string): Found[] {
        const found: Found[] = [];
        let open: readonly [string, number, number] | undefined;
        let at = 0;
        for (const line of lines(text)) {
            const next = at + line.length;
            const [mark, named = ''] = this.#mark(line) ?? [];
            if (mark === 'opens') {
                open = [named, setApart(text, at), next];
            } else if (mark === 'closes') {
                if (open?.[0] === named) {
                    found.push([named, open[1], next, text.slice(open[2], at)]);
                }
                open = undefined;
            }
            at = next;
        }
        return found;
    }

    /** The mark `line` is, its line end left out, and the owner it names. */
    #mark(line: string): Mark | undefined {
        const bare = line.replace(/\r?\n$/u, '');
        const owner = between(bare, this.opens, this.note);
        if (owner !== undefined) {
            return ['opens', owner];
        }
        return bare.startsWith(this.closes)
            ? ['closes', bare.slice(this.closes.length)]
            : undefined;
    }
}

/** The lines of `text`, each with its line end. */
function lines(text: string): string[] {
    return text.split(/(?<=\n)/u).filter((line) => line !== '');
}

/** What stands between `before` and `after` in `line`, where it starts and ends with them. */
function between(line: string, before: string, after: string): string | undefined {
    if (!line.startsWith(before)) {
        return undefined;
    }
    const rest = line.slice(before.length);
    if (after === '') {
        return rest;
    }
    return rest.endsWith(after) ? rest.slice(0, rest.length - after.length) : undefined;
}

/**
 * Where a region whose opening line starts at `at` of `text` starts: on the blank line before it,
 * where {@link Regions.put} set it apart with one. A blank line that starts the file is not one put
 * wrote. Only the characters just before it are looked at.
 */
function setApart(text: string, at: number): number {
    const before = text.slice(Math.max(0, at - 3), at);
    if (before.endsWith('\n\r\n')) {
        return at - 2;
    }
    return before.endsWith('\n\n') ? at - 1 : at;
}
