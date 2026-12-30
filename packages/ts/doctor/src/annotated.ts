// A report as the annotations of a check run, which a forge shows on the lines of the change under
// review.

import type { Status } from './finding.ts';
import { message, placed } from './render.ts';
import type { Checked, Report } from './report.ts';

/** How loud an annotation is, as GitHub names each level. */
export type AnnotationLevel = 'notice' | 'warning' | 'failure';

/** How loud the annotation of a check of each status is, where it has one. */
const LEVELS: Readonly<Record<Status, AnnotationLevel | undefined>> = {
    fail: 'failure',
    warn: 'warning',
    skip: 'notice',
    ok: undefined,
};

/**
 * One check as an annotation of a check run: where it is and what it says, in the shape the
 * `updateCheckRun` of `@nightworksio/lunarlight-forge-ci` takes an annotation in, so a list of
 * them is handed to it as it is. This package needs none of the forge's: it makes the record, and
 * the caller sends it.
 */
export interface Placed {
    /** The check it is of. */
    readonly checked: Checked;
    /** The file it is in: the finding's, or the one the caller names for a finding with none. */
    readonly path: string;
    /** The line it is on, counted from one: the finding's, or line 1 where it names none. */
    readonly line: number;
    /** The column it starts and ends on, counted from one, twice, where the finding names one. */
    readonly columns: readonly [number, number] | undefined;
    /** How loud it is: a failure, a warning, or a notice for a check that was skipped. */
    readonly level: AnnotationLevel;
    /** The doctor's name and the check's title. */
    readonly title: string;
    /** The finding's sentences and its evidence, one to a line, each credential redacted. */
    readonly message: string;
}

/**
 * A report as the annotations of a check run, and the checks no annotation is of: every check of
 * the report either holds, is one of `placed` or is one of `unplaced`, so none is left out unsaid.
 */
export interface Annotated {
    /** Each check that is an annotation, in the order of the report. */
    readonly placed: readonly Placed[];
    /**
     * Each check that did not simply hold and that no annotation is of, as it points at no file
     * and the caller named none, in the order of the report: for the run's summary.
     */
    readonly unplaced: readonly Checked[];
}

/**
 * `report` as the annotations of a check run: one for each check that did not simply hold, on the
 * line its finding points at, on line 1 of its file where it is about the whole file, or on line
 * 1 of `unplaced` where it points at no file, or at one not written from the root
 * (`Location.isWithinRoot`). A check run takes an annotation only with a file and a line, so a
 * finding that points at no file is no annotation where `unplaced` names none.
 *
 * Nothing here cuts a text or changes a path: the forge package holds each annotation to what
 * GitHub takes when the run is changed, and refuses the change by a kind.
 */
export function annotated(report: Report, unplaced: string | undefined): Annotated {
    const annotations: Placed[] = [];
    const left: Checked[] = [];
    for (const checked of report.checks) {
        const level = LEVELS[checked.finding.status];
        if (level === undefined) {
            continue;
        }
        const location = placed(checked);
        const path = location?.file ?? unplaced;
        if (path === undefined) {
            left.push(checked);
            continue;
        }
        const column = location?.column;
        annotations.push({
            checked,
            path,
            line: location?.line ?? 1,
            columns: column === undefined ? undefined : [column, column],
            level,
            title: `${report.name}: ${checked.title}`,
            message: message(checked),
        });
    }
    return { placed: annotations, unplaced: left };
}

/**
 * `report` as the annotations of a check run, written as JSON for a program in any language to
 * send: `placed`, each annotation as its `path`, `line`, `column`, `level`, `title` and `message`,
 * and `unplaced`, the id of each check that is none. It is one line, or indented where `indented`
 * is asked, and the same bytes as the Rust crate writes.
 */
export function annotations(
    report: Report,
    unplaced: string | undefined,
    indented: boolean,
): string {
    const { placed, unplaced: left } = annotated(report, unplaced);
    const written = {
        placed: placed.map(({ path, line, columns, level, title, message }) => ({
            path,
            line,
            column: columns?.[0] ?? null,
            level,
            title,
            message,
        })),
        unplaced: left.map(({ id }) => id),
    };
    return indented ? JSON.stringify(written, null, 2) : JSON.stringify(written);
}
