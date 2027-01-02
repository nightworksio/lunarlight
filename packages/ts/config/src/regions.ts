// Regions of a file somebody else owns, which the caller writes and owns, as the Rust crate's
// `Regions` reads and writes them.

import { lineEnd, trimmedWhite } from '@nightworksio/lunarlight-shared';

import { ConfigError } from './error.ts';
import { Limits } from './limits.ts';
import { breaks, linesOf } from './lines.ts';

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
    constructor(opens: string, closes: string, note = '', limits: Limits = new Limits()) {
        const apart = !opens.startsWith(closes) && !closes.startsWith(opens);
        if (
            trimmedWhite(opens) === '' ||
            trimmedWhite(closes) === '' ||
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
        linesOf(text, this.limits);
        const end = lineEnd(text);
        const written = this.#appended(
            this.#cleared(text, (named) => named === owner),
            owner,
            body,
            end,
        );
        linesOf(written, this.limits);
        return written;
    }

    /**
     * `desired` with every region `onDisk` holds intact carried into it, in order: every region of an
     * owner the file on disk has one of is taken out of `desired` first, in one pass, and each
     * owner's last region on disk is written at the end, in the order those stand, each set apart by
     * a blank line and written with the line end of `desired`'s first line.
     *
     * @throws {ConfigError} `too_large` and `too_many_lines` for either file past the limits, or one
     * the regions would make so, and `body` for a body read intact with a line that starts as an
     * opening mark without its note
     */
    carried(onDisk: string, desired: string): string {
        linesOf(onDisk, this.limits);
        linesOf(desired, this.limits);
        const found = this.#found(onDisk);
        const last = new Map(found.map(([owner], index) => [owner, index]));
        const end = lineEnd(desired);
        let written = this.#cleared(desired, (named) => last.has(named));
        for (const [index, [owner, , , body]] of found.entries()) {
            if (last.get(owner) === index) {
                written = this.#appended(written, owner, body, end);
            }
        }
        linesOf(written, this.limits);
        return written;
    }

    /**
     * `written` with `owner`'s region holding `body` after it, set apart from what is above it by one
     * blank line, where anything is above it.
     *
     * @throws {ConfigError} `body` where a line of the body starts as one of the marks
     */
    #appended(written: string, owner: string, body: string, end: string): string {
        if (
            body
                .split('\n')
                .some((line) => line.startsWith(this.opens) || line.startsWith(this.closes))
        ) {
            throw new ConfigError('body');
        }
        let text = written;
        if (text !== '') {
            text += (text.endsWith('\n') ? '' : end) + end;
        }
        text += this.opening(owner) + end + body;
        if (body !== '' && !body.endsWith('\n')) {
            text += end;
        }
        return text + this.closing(owner) + end;
    }

    /**
     * `text` with every region of an owner `owns` names taken out, in one pass, as the Rust crate
     * takes them out.
     *
     * Taking out the first region found and looking again until none is left gives this answer
     * too, as each region taken out is two marks with none between them, which no other region
     * taken out changes. So each mark kept is held on a stack: a closing line of such an owner takes
     * out the region that the opening line of that owner on top of the stack starts, and is kept
     * itself where any other mark is on top. What stands before a region's opening line, which says whether the
     * blank line before it goes with it, is what is kept by then.
     */
    #cleared(text: string, owns: (owner: string) => boolean): string {
        // The lines kept, whole, so that taking a region out takes lines off the end.
        const kept: string[] = [];
        // Each mark kept: the owner an opening line names, where `owns` names it, and the line its
        // region starts on, or nothing for any other mark.
        const marks: (readonly [string, number] | undefined)[] = [];
        for (const line of lines(text)) {
            const mark = this.#mark(line);
            const top = marks.at(-1);
            if (mark?.[0] === 'closes' && top?.[0] === mark[1]) {
                marks.pop();
                kept.length = top[1];
                continue;
            }
            if (mark !== undefined) {
                const [kind, named] = mark;
                const opened = kind === 'opens' && owns(named);
                marks.push(opened ? [named, setApartIn(kept)] : undefined);
            }
            kept.push(line);
        }
        return kept.join('');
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
            const mark = this.#mark(line);
            if (mark?.[0] === 'opens') {
                open = [mark[1], setApart(text, at), next];
            } else if (mark !== undefined) {
                if (open?.[0] === mark[1]) {
                    found.push([mark[1], open[1], next, text.slice(open[2], at)]);
                }
                open = undefined;
            }
            at = next;
        }
        return found;
    }

    /** The mark `line` is, its line end left out, and the owner it names. */
    #mark(line: string): Mark | undefined {
        // A line holds one `\n`, at its end.
        const bare = line.replace(/\r?\n/u, '');
        const owner = between(bare, this.opens, this.note);
        if (owner !== undefined) {
            return ['opens', owner];
        }
        return bare.startsWith(this.closes)
            ? ['closes', bare.slice(this.closes.length)]
            : undefined;
    }
}

/** The lines of `text`, each with its line end. An empty text is one empty line, which is no mark. */
function lines(text: string): string[] {
    return text.split(/(?<=\n)/u);
}

/**
 * The line of `kept` a region whose opening line comes next starts on: the blank line before it,
 * where {@link Regions.put} set it apart with one, which a blank line that starts the file is not.
 */
function setApartIn(kept: readonly string[]): number {
    const blank = kept.at(-1) === '\n' || kept.at(-1) === '\r\n';
    return blank && kept.length > 1 ? kept.length - 1 : kept.length;
}

/** What stands between `before` and `after` in `line`, where it starts and ends with them. */
function between(line: string, before: string, after: string): string | undefined {
    if (!line.startsWith(before)) {
        return undefined;
    }
    const rest = line.slice(before.length);
    return rest.endsWith(after) ? rest.slice(0, rest.length - after.length) : undefined;
}

/**
 * Where a region whose opening line starts at `at` of `text` starts: on the blank line before it,
 * where {@link Regions.put} set it apart with one. A blank line that starts the file is not one put
 * wrote. Only the characters just before it are looked at.
 */
function setApart(text: string, at: number): number {
    const before = text.slice(Math.max(0, at - 3), at);
    if (before === '\n\r\n') {
        return at - 2;
    }
    return before.endsWith('\n\n') ? at - 1 : at;
}
