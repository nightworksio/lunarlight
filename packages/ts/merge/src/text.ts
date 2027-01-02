// Two texts merged by their lines, over the text both started from.

import { smallest } from '@nightworksio/lunarlight-shared';

import { type Change, type Run, changes } from './diff.ts';
import { MergeError, type Version } from './error.ts';
import { Limits } from './limits.ts';

/** What opens a conflict, before ours' lines. */
export const MARKER_OURS = '<<<<<<<';
/** What opens the base's lines of a conflict, where they are written. */
export const MARKER_BASE = '|||||||';
/** What parts ours' lines of a conflict, or the base's, from theirs'. */
export const MARKER_THEIRS = '=======';
/** What closes a conflict, after theirs' lines. */
export const MARKER_END = '>>>>>>>';

/** The four markers, in the order a conflict is written with them. */
export const MARKERS: readonly string[] = [MARKER_OURS, MARKER_BASE, MARKER_THEIRS, MARKER_END];

/** How three texts are merged. */
export interface TextOptions {
    /** The limits they are merged within, the merge's own where none are given. */
    readonly limits?: Limits;
}

/**
 * A part of a merged text. Each holds its lines as they were written, line ends and all, so the
 * parts one after another are a text again.
 *
 * - `clean`: lines that are settled: those neither side changed, those one side changed, and those
 *   both changed to the same.
 * - `conflict`: lines both sides changed, each to something else, with no line both kept between
 *   the changes, as the base, ours and theirs each have them.
 */
export type Hunk =
    | { readonly kind: 'clean'; readonly text: string }
    | {
          readonly kind: 'conflict';
          readonly base: string;
          readonly ours: string;
          readonly theirs: string;
      };

/**
 * The labels a written conflict's markers carry, so a reader knows which lines are whose: `ours`
 * and `theirs`, and `base` where the base's lines are written between them, which is what a reader
 * needs to see which side changed what. An empty label is a marker alone.
 *
 * A label is one line: what follows its first line end is left out, so no label can end a marker
 * early and pass for a line of the text.
 */
export interface Markers {
    readonly ours: string;
    readonly theirs: string;
    readonly base?: string;
}

/** `label` up to its first line end. */
function oneLine(label: string): string {
    const end = label.search(/[\r\n]/);
    return end === -1 ? label : label.slice(0, end);
}

/**
 * Three texts merged: the parts that are settled, and the parts the sides disagree on. The parts
 * are behind `hunks()`, so a merge that is printed shows whether it is clean and nothing a text
 * says: a text may hold anything its author wrote, a credential included.
 */
export class TextMerge {
    readonly #hunks: readonly Hunk[];
    /** Whether every part is settled, so that the parts are the merged text. */
    readonly clean: boolean;

    /** @internal */
    constructor(hunks: readonly Hunk[]) {
        this.#hunks = hunks;
        this.clean = hunks.every((hunk) => hunk.kind === 'clean');
    }

    /**
     * The parts, in the order of the text. No two settled parts follow one another, and none is
     * empty.
     */
    hunks(): readonly Hunk[] {
        return this.#hunks;
    }

    /** The merged text, where every part of it is settled. */
    text(): string | undefined {
        let text = '';
        for (const hunk of this.#hunks) {
            if (hunk.kind === 'conflict') {
                return undefined;
            }
            text += hunk.text;
        }
        return text;
    }

    /**
     * The merged text with each conflict written between markers, as `git` writes one: ours' lines
     * after `<<<<<<<` and its label, the base's after `|||||||` and its label where `markers`
     * names one, theirs' after `=======`, and `>>>>>>>` and its label after them.
     *
     * A marker ends as the first line of the merge that has a line end does, with `\r\n` or `\n`,
     * and with `\n` where no line has one. Lines that do not end in a line end, the last of a
     * text, are given the marker's before the next marker, which is the one place a character is
     * written that no text had.
     */
    written(markers: Markers): string {
        const end = this.#lineEnd();
        let out = '';
        const marker = (sign: string, label: string): void => {
            if (out !== '' && !out.endsWith('\n')) {
                out += end;
            }
            out += (label === '' ? sign : `${sign} ${label}`) + end;
        };
        for (const hunk of this.#hunks) {
            if (hunk.kind === 'clean') {
                out += hunk.text;
                continue;
            }
            marker(MARKER_OURS, oneLine(markers.ours));
            out += hunk.ours;
            if (markers.base !== undefined) {
                marker(MARKER_BASE, oneLine(markers.base));
                out += hunk.base;
            }
            marker(MARKER_THEIRS, '');
            out += hunk.theirs;
            marker(MARKER_END, oneLine(markers.theirs));
        }
        return out;
    }

    /**
     * The line end of the first line that has one, reading each conflict in the order it is
     * written, or `\n` where no line has one.
     */
    #lineEnd(): string {
        for (const hunk of this.#hunks) {
            const texts = hunk.kind === 'clean' ? [hunk.text] : [hunk.ours, hunk.base, hunk.theirs];
            for (const text of texts) {
                const at = text.indexOf('\n');
                if (at !== -1) {
                    return text[at - 1] === '\r' ? '\r\n' : '\n';
                }
            }
        }
        return '\n';
    }
}

/**
 * A text as its lines, each with its line end, and the number each is known by, the same number
 * for the same line in any of the three texts.
 */
interface Read {
    readonly lines: readonly string[];
    readonly numbers: readonly number[];
}

/**
 * `text` as its lines, each numbered as `seen` numbers it; a {@link MergeError} about `version`
 * where it has more than `most`.
 *
 * A line ends at `\n`, with the `\r` before it, as `git` counts lines, and a lone `\r` is a
 * character of its line. A text that ends in a line end has no line after it: the empty line an
 * editor shows there holds nothing to merge.
 */
function read(text: string, seen: Map<string, number>, most: number, version: Version): Read {
    const lines: string[] = [];
    const numbers: number[] = [];
    for (let at = 0; at < text.length;) {
        if (lines.length === most) {
            throw new MergeError('too_many_lines', version, most);
        }
        const found = text.indexOf('\n', at);
        const end = found === -1 ? text.length : found + 1;
        const line = text.slice(at, end);
        const number = seen.get(line) ?? seen.size;
        seen.set(line, number);
        lines.push(line);
        numbers.push(number);
        at = end;
    }
    return { lines, numbers };
}

/** The text of the lines `from` up to `to` of `text`. */
function linesOf(text: Read, from: number, to: number): string {
    return text.lines.slice(from, to).join('');
}

/**
 * `ours` and `theirs` merged over `base`, the text both started from, line by line.
 *
 * A line is its characters up to and with its line end, `\n` or `\r\n`, so a line whose line end a
 * side changed is a line that side changed, and the last line of a text is another line with a
 * line end than without. Every line of the merge is a line of one of the three texts, as it was
 * written.
 *
 * Each side's changes are the runs of lines by which it differs from the base, in the shortest
 * list of lines left out and put in. Lines neither side changed are kept. A run one side changed is
 * taken as that side has it. Runs of the two sides that share a line of the base, or that touch
 * with no line both kept between them, are one run, which is settled where both sides have the
 * same lines for it and is a conflict otherwise: with nothing between two changes, there is no
 * telling in which order they belong.
 *
 * @throws {MergeError} `too_many_lines` where a text has more lines than the limits take, and
 * `too_many_edits` where a side differs from the base by more lines than they take. Nothing
 * coarser is tried in place of what is refused.
 */
export function mergeText(
    base: string,
    ours: string,
    theirs: string,
    options: TextOptions = {},
): TextMerge {
    const limits = options.limits ?? new Limits();
    const seen = new Map<string, number>();
    const [was, mine, yours] = [
        read(base, seen, limits.mostLines(), 'base'),
        read(ours, seen, limits.mostLines(), 'ours'),
        read(theirs, seen, limits.mostLines(), 'theirs'),
    ];
    const differing = (side: Read, version: Version): Change[] => {
        const found = changes(was.numbers, side.numbers, limits.mostEdits());
        if (found === undefined) {
            throw new MergeError('too_many_edits', version, limits.mostEdits());
        }
        return found;
    };
    const [oursChanges, theirsChanges] = [differing(mine, 'ours'), differing(yours, 'theirs')];
    return new TextMerge(woven(was, mine, yours, oursChanges, theirsChanges));
}

/**
 * The parts of a merge: the base walked from its first line to its last, with each side's changes
 * in the order of the base.
 */
function woven(
    base: Read,
    ours: Read,
    theirs: Read,
    oursChanges: readonly Change[],
    theirsChanges: readonly Change[],
): Hunk[] {
    const hunks: Hunk[] = [];
    const behind: Behind = { ours: 0, theirs: 0 };
    // How many lines of the base and of each side are behind the walk. Between two runs of
    // changes the three texts have the same lines.
    let [at, oursAt, theirsAt] = [0, 0, 0];
    for (;;) {
        const starts = [oursChanges[behind.ours], theirsChanges[behind.theirs]].flatMap((change) =>
            change === undefined ? [] : [change.base[0]],
        );
        if (starts.length === 0) {
            break;
        }
        const start = smallest(starts);
        settle(hunks, linesOf(ours, oursAt, oursAt + start - at));
        [oursAt, theirsAt] = [oursAt + start - at, theirsAt + start - at];
        const { run, oursLast, theirsLast } = grown(start, oursChanges, theirsChanges, behind);
        const oursEnd = sideEnd(oursAt, run, oursLast);
        const theirsEnd = sideEnd(theirsAt, run, theirsLast);
        const mine = linesOf(ours, oursAt, oursEnd);
        const yours = linesOf(theirs, theirsAt, theirsEnd);
        if (theirsLast === undefined || oursLast === undefined || mine === yours) {
            settle(hunks, theirsLast === undefined ? mine : yours);
        } else {
            const was = linesOf(base, run[0], run[1]);
            hunks.push({ kind: 'conflict', base: was, ours: mine, theirs: yours });
        }
        [at, oursAt, theirsAt] = [run[1], oursEnd, theirsEnd];
    }
    settle(hunks, linesOf(ours, oursAt, ours.lines.length));
    return hunks;
}

/** Adds `text` to `hunks` as settled, to the settled part before it where there is one. */
function settle(hunks: Hunk[], text: string): void {
    const last = hunks.at(-1);
    if (text === '') {
        return;
    }
    if (last?.kind === 'clean') {
        hunks[hunks.length - 1] = { kind: 'clean', text: last.text + text };
    } else {
        hunks.push({ kind: 'clean', text });
    }
}

/** How many changes of each side are behind the walk of a merge. */
interface Behind {
    ours: number;
    theirs: number;
}

/**
 * Lines of the base that a side changed, or that both did with no line both kept between their
 * changes, and the last change each side has among them, where it has one.
 */
interface Grown {
    readonly run: Run;
    readonly oursLast: Change | undefined;
    readonly theirsLast: Change | undefined;
}

/**
 * The run that starts at the line `start` of the base, with every change it takes in put
 * `behind`: it grows while a change of either side starts within it or right where it ends.
 */
function grown(
    start: number,
    oursChanges: readonly Change[],
    theirsChanges: readonly Change[],
    behind: Behind,
): Grown {
    let end = start;
    let oursLast: Change | undefined;
    let theirsLast: Change | undefined;
    for (;;) {
        const [one, other] = [oursChanges[behind.ours], theirsChanges[behind.theirs]];
        if (one !== undefined && one.base[0] <= end) {
            end = Math.max(end, one.base[1]);
            oursLast = one;
            behind.ours++;
        } else if (other !== undefined && other.base[0] <= end) {
            end = Math.max(end, other.base[1]);
            theirsLast = other;
            behind.theirs++;
        } else {
            break;
        }
    }
    return { run: [start, end], oursLast, theirsLast };
}

/**
 * Where a run of the lines `run` of the base ends in a side that has `behind` lines before it:
 * past the side's lines of the last change `last` it has in the run, and the lines of the base it
 * keeps after that, or past as many lines as the run has where it has no change.
 */
function sideEnd(behind: number, run: Run, last: Change | undefined): number {
    return last === undefined ? behind + run[1] - run[0] : last.side[1] + run[1] - last.base[1];
}
