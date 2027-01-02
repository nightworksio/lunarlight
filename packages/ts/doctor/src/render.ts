// A report, written for a person and for a GitHub Actions run. What a report says is the same in
// each, and in its JSON: only who reads it differs.
import { type Level, annotation } from '@nightworksio/lunarlight-ci';
import type { Message } from '@nightworksio/lunarlight-said';
import { columns, shown, shownLines } from '@nightworksio/lunarlight-shown';

import type { Location, Status } from './finding.ts';
import * as messages from './messages.ts';
import type { Checked, Report } from './report.ts';
import { type Say, words } from './words.ts';

/** What a line begins with when it continues the value of the line above. */
const CONTINUED = '  | ';
/** A line break in a value, and what begins the line after it. */
const CONTINUED_BREAK = `\n${CONTINUED}`;

/** `status` as a line begins with it, padded so what follows lines up. */
function tag(status: Status): string {
    return `[${status}]`.padEnd(7);
}

/**
 * `text` after `lead`, each further line of it after {@link CONTINUED}, and every control and
 * invisible character in it as its escape, as {@link shownLines} writes it. Every line break of
 * what that writes is one of the text's own, so each is followed by the lead of a line that
 * continues a value.
 *
 * A doctor quotes what it was handed, and printed as it came a value holding a line break would
 * start a line of its own, which a GitHub Actions runner reads as a command where it starts with
 * `::`. So every line begins with text this renderer chose, and no value can move the cursor,
 * recolour the terminal, or read as another value than it is.
 */
function lines(lead: string, text: string): string {
    return `${lead}${shownLines(text).replaceAll('\n', CONTINUED_BREAK)}\n`;
}

/**
 * What each part of a finding begins its line with: its name as `say` puts it, padded to the widest
 * of them, so that what follows lines up.
 */
function leads(say: Say | undefined): readonly [string, string, string, string] {
    const named = (message: Message): string => shown(words(message, say));
    const [what, means] = [named(messages.fieldWhat()), named(messages.fieldMeans())];
    const [todo, at] = [named(messages.fieldTodo()), named(messages.fieldAt())];
    const widest = Math.max(columns(what), columns(means), columns(todo), columns(at));
    const lead = (name: string): string => `  ${name}:${' '.repeat(widest - columns(name))} `;
    return [lead(what), lead(means), lead(todo), lead(at)];
}

/**
 * A report as lines for a person to read: each check under its status, id and title, and a last
 * line that counts them, since the end of the output is what a terminal still shows. Each word it
 * says itself is as `say` puts it, and in English where that has none for it.
 */
export function text(report: Report, say?: Say): string {
    const [what, means, todo, at] = leads(say);
    let out = '';
    for (const { id, title, finding } of report.checks) {
        out += lines(tag(finding.status), `${id}: ${title}`);
        out += lines(what, finding.what);
        if (finding.means !== undefined) {
            out += lines(means, finding.means);
        }
        if (finding.todo !== undefined) {
            out += lines(todo, finding.todo);
        }
        if (finding.location !== undefined) {
            out += lines(at, finding.location.toString());
        }
        for (const evidence of finding.evidence) {
            out += lines('  - ', `${evidence.name}: ${evidence.printed()}`);
        }
    }
    const counted = messages.counted(
        report.name,
        report.count('fail'),
        report.count('warn'),
        report.count('ok'),
        report.count('skip'),
    );
    return out + lines(tag(report.status), words(counted, say));
}

/** The workflow command that annotates a check of `status`, where one does. */
const COMMANDS: Readonly<Record<Status, Level | undefined>> = {
    fail: 'error',
    warn: 'warning',
    skip: 'notice',
    ok: undefined,
};

/**
 * A report as GitHub Actions workflow commands: an annotation for each check that did not simply
 * hold, titled with the doctor's name and the check's title, and placed on the file and line its
 * finding points at. Print it only where the run is on Actions: anywhere else it is noise.
 *
 * Each is written as `annotation` of `@nightworksio/lunarlight-ci` writes one: every control and
 * format character but a tab and the ends of lines is dropped from the message, the title and the
 * file, as a log drops them, so that no escape sequence reaches the log. Then they are escaped as
 * the runner's own toolkit escapes them, so a line break in a value stays inside its annotation and
 * a file's name cannot add a property.
 */
export function github(report: Report): string {
    return report.checks
        .map((checked) => {
            const level = COMMANDS[checked.finding.status];
            if (level === undefined) {
                return '';
            }
            const location = placed(checked);
            return `${annotation(level, message(checked), {
                title: `${report.name}: ${checked.title}`,
                file: location?.file,
                line: location?.line,
                column: location?.column,
            })}\n`;
        })
        .join('');
}

/**
 * Where a rendering for a CI places `checked`: where its finding points, where that is a file
 * written from the root. A finding whose file is absolute, on a drive or climbs out by `..` is
 * placed as one that points at no file, so that nothing publishes the path of a machine or is put
 * where nothing is shown.
 */
export function placed({ finding: { location } }: Checked): Location | undefined {
    return location?.isWithinRoot() === true ? location : undefined;
}

/**
 * What a finding says to a CI, one sentence or one piece of evidence to a line, each credential
 * redacted: an annotation, a SARIF result and a Code Quality issue each say this.
 */
export function message({ finding }: Checked): string {
    const said = [finding.what, finding.means, finding.todo].filter((one) => one !== undefined);
    const seen = finding.evidence.map((evidence) => `${evidence.name}: ${evidence.printed()}`);
    return [...said, ...seen].join('\n');
}
