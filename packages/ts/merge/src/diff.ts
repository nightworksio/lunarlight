// The lines by which one text differs from another, as the shortest list of lines left out and put
// in.
//
// This is Myers' algorithm, from "An O(ND) Difference Algorithm and Its Variations": the texts are
// a grid, a line they share is a step along a diagonal that costs nothing, and the list sought is
// the path from one corner to the other with the fewest steps off a diagonal. It is found by how
// far each diagonal is reached with no such step, with one, with two, and so on, until the far
// corner is reached.
//
// A line is compared as a number, the same number for the same line, so a step costs the same
// however long the lines are. Every choice is made as the Rust crate makes it, so the same texts
// differ by the same runs in both.

/** Lines of a text, counted from 0, from `start` up to `end`. */
export type Run = readonly [start: number, end: number];

/**
 * Lines of the base that a side has others in place of: `base` are left out, and `side` are put in
 * where they were. Either may be empty, never both.
 */
export interface Change {
    readonly base: Run;
    readonly side: Run;
}

/**
 * Every run of lines by which `side` differs from `base`, first to last, with at least one shared
 * line between two of them, or nothing where the shortest list of lines left out and put in is
 * longer than `most`.
 */
export function changes(
    base: readonly number[],
    side: readonly number[],
    most: number,
): Change[] | undefined {
    // The lines both start with and both end with are in no change, and leaving them out leaves
    // the shortest list as long as it was.
    const start = slid(base, side, 0, 0);
    const baseRest = base.slice(start);
    const sideRest = side.slice(start);
    const end = slid(baseRest.toReversed(), sideRest.toReversed(), 0, 0);
    const baseMiddle = baseRest.slice(0, baseRest.length - end);
    const sideMiddle = sideRest.slice(0, sideRest.length - end);
    const rows = reached(baseMiddle, sideMiddle, most);
    return rows === undefined
        ? undefined
        : grouped(edits(baseMiddle.length, sideMiddle.length, rows), start);
}

/**
 * How far each diagonal is reached, for each number of steps below the number the far corner
 * takes: row `d` holds, for each of its `d + 1` diagonals, the lines of `base` passed on the path
 * that gets furthest along it with `d` steps. Nothing where the far corner takes more than `most`.
 *
 * Diagonal `i` of row `d` is where `2 * i - d` more lines of `base` than of `side` are passed, so
 * the lines of `side` passed there are the lines of `base`, plus `d`, less `2 * i`.
 */
function reached(
    base: readonly number[],
    side: readonly number[],
    most: number,
): number[][] | undefined {
    const rows: number[][] = [];
    const first = slid(base, side, 0, 0);
    if (first === base.length && first === side.length) {
        return rows;
    }
    let before = [first];
    // No list is longer than every line of both, so the far corner is reached within that many
    // steps wherever `most` allows as many.
    const longest = Math.min(base.length + side.length, most);
    for (let steps = 1; steps <= longest; steps++) {
        const row: number[] = [];
        let done = false;
        for (let diagonal = 0; diagonal <= steps; diagonal++) {
            const [from] = stepped(before, diagonal);
            const passed = slid(base, side, from, beside(from, steps, diagonal));
            done ||= passed === base.length && beside(passed, steps, diagonal) === side.length;
            row.push(passed);
        }
        rows.push(before);
        before = row;
        if (done) {
            return rows;
        }
    }
    return undefined;
}

/**
 * The lines of the side passed where `passed` lines of the base are, on diagonal `diagonal` of the
 * row of `steps` steps.
 */
function beside(passed: number, steps: number, diagonal: number): number {
    return passed + steps - 2 * diagonal;
}

/**
 * Where a path that has passed `passed` lines of `base` and `beside` of `side` comes to along its
 * diagonal: past every line the two share from there on.
 *
 * It stops at the last line of `base`. Past the last line of `side` there is no line, which is the
 * same as no line of `base`, so the end of `side` stops it with no count of its own.
 */
function slid(
    base: readonly number[],
    side: readonly number[],
    passed: number,
    beside: number,
): number {
    let shared = 0;
    while (passed + shared < base.length && base[passed + shared] === side[beside + shared]) {
        shared++;
    }
    return passed + shared;
}

/**
 * Where diagonal `diagonal` of a row starts, from the row `before` it, and whether it comes there
 * by a line put in rather than one left out.
 *
 * It comes from the diagonal on either side of it: from the one above by a line put in, where that
 * one has passed more lines of the base, and otherwise from the one below by a line left out,
 * which passes one more.
 */
function stepped(before: readonly number[], diagonal: number): [from: number, put: boolean] {
    // The first diagonal of a row has none below it and the last none above, and a diagonal that
    // is not there has passed fewer lines than any that is.
    const below = before[diagonal - 1] ?? -1;
    const above = before[diagonal] ?? -1;
    return below < above ? [above, true] : [below + 1, false];
}

/**
 * One step off a diagonal: a line of the base left out, or a line of the side put in, by how many
 * lines of each are passed before it.
 */
interface Edit {
    readonly base: number;
    readonly side: number;
    readonly put: boolean;
}

/**
 * The steps of the path `rows` found to the far corner, where `base` and `side` lines are passed,
 * last to first: the path is walked back from the corner, each row saying where the step into it
 * came from.
 */
function edits(base: number, side: number, rows: readonly (readonly number[])[]): Edit[] {
    let [passed, besideIt] = [base, side];
    const found: Edit[] = [];
    rows.toReversed().forEach((before, back) => {
        const steps = rows.length - back;
        const diagonal = (passed + steps - besideIt) / 2;
        const [from, put] = stepped(before, diagonal);
        const fromBeside = beside(from, steps, diagonal);
        // The step ends at `from`: one put in passes a line of the side to get there, and one left
        // out a line of the base.
        [passed, besideIt] = put ? [from, fromBeside - 1] : [from - 1, fromBeside];
        found.push({ base: passed, side: besideIt, put });
    });
    return found;
}

/**
 * `found`, which are last to first, as changes first to last, each `start` lines further on: steps
 * with no shared line between them are one change.
 *
 * A path passes as many lines of the side as of the base between two steps, the lines the two
 * share. So a step starts where the one before it ended in the side wherever it does in the base,
 * and the base alone tells whether a shared line is between them.
 */
function grouped(found: readonly Edit[], start: number): Change[] {
    const all: { base: [number, number]; side: [number, number] }[] = [];
    for (const edit of found.toReversed()) {
        const [base, side] = [edit.base + start, edit.side + start];
        const [baseEnd, sideEnd] = edit.put ? [base, side + 1] : [base + 1, side];
        const last = all.at(-1);
        if (last !== undefined && last.base[1] === base) {
            last.base[1] = baseEnd;
            last.side[1] = sideEnd;
        } else {
            all.push({ base: [base, baseEnd], side: [side, sideEnd] });
        }
    }
    return all;
}
