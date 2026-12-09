// Regions of a file somebody else owns, which the caller writes and owns, as the Rust crate's
// `Regions` reads and writes them.

import { ConfigError } from './error.ts';
import { breaks, lineEnd } from './lines.ts';

/** One region found intact: its owner, where its lines start and end, and its body. */
type Found = readonly [owner: string, start: number, end: number, body: string];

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

    /** @throws {ConfigError} `marks` where either is empty or holds a line end, or one starts the other */
    constructor(opens: string, closes: string, note = '') {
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
     * Every region the file holds for that owner is taken out first, so there is only ever one.
     *
     * @throws {ConfigError} `line_break` where the owner holds a line end, `key` where it is empty,
     * and `body` where a line of the body starts as one of the marks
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
        const end = lineEnd(text);
        let written = text;
        for (let without = this.without(written, owner); without !== undefined;) {
            written = without;
            without = this.without(written, owner);
        }
        if (written !== '') {
            written += (written.endsWith('\n') ? '' : end) + end;
        }
        written += this.opening(owner) + end + body;
        if (body !== '' && !body.endsWith('\n')) {
            written += end;
        }
        return written + this.closing(owner) + end;
    }

    /**
     * `desired` with every region `onDisk` holds intact carried into it, in order.
     *
     * @throws {ConfigError} as {@link Regions.put}, which a region read intact never is
     */
    carried(onDisk: string, desired: string): string {
        return this.#found(onDisk).reduce(
            (text, [owner, , , body]) => this.put(text, owner, body),
            desired,
        );
    }

    /**
     * Every region in `text` whose two marks are both intact, in the order they stand. An opening
     * line is paired with the first closing line after it that names the same owner.
     */
    #found(text: string): Found[] {
        const found: Found[] = [];
        let open: readonly [string, number, number] | undefined;
        let at = 0;
        for (const line of text.split(/(?<=\n)/u)) {
            const next = at + line.length;
            const bare = line.replace(/\r?\n$/u, '');
            const owner = between(bare, this.opens, this.note);
            if (owner !== undefined) {
                open = [owner, setApart(text, at), next];
            } else if (bare.startsWith(this.closes)) {
                const closed = bare.slice(this.closes.length);
                if (open?.[0] === closed) {
                    found.push([closed, open[1], next, text.slice(open[2], at)]);
                }
                open = undefined;
            }
            at = next;
        }
        return found;
    }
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

/** Where a region whose opening line starts at `at` starts: on the blank line before it, if any. */
function setApart(text: string, at: number): number {
    const before = text.slice(0, at);
    const rest = before.endsWith('\r\n')
        ? before.slice(0, -2)
        : before.endsWith('\n')
          ? before.slice(0, -1)
          : undefined;
    return rest?.endsWith('\n') === true ? rest.length : at;
}
