// A report, written for a person and for a GitHub Actions run. What a report says is the same in
// each, and in its JSON: only who reads it differs.
import type { Status } from './finding.ts';
import type { Checked, Report } from './report.ts';
import { shownLines } from './shown.ts';

/** What a line begins with when it continues the value of the line above. */
const CONTINUED = '  | ';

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
    return `${lead}${shownLines(text).replaceAll('\n', `\n${CONTINUED}`)}\n`;
}

/**
 * A report as lines for a person to read: each check under its status, id and title, and a last
 * line that counts them, since the end of the output is what a terminal still shows.
 */
export function text(report: Report): string {
    let out = '';
    for (const { id, title, finding } of report.checks) {
        out += lines(tag(finding.status), `${id}: ${title}`);
        out += lines('  what:  ', finding.what);
        if (finding.means !== undefined) {
            out += lines('  means: ', finding.means);
        }
        if (finding.todo !== undefined) {
            out += lines('  todo:  ', finding.todo);
        }
        if (finding.location !== undefined) {
            out += lines('  at:    ', finding.location.toString());
        }
        for (const evidence of finding.evidence) {
            out += lines('  - ', `${evidence.name}: ${evidence.printed()}`);
        }
    }
    const counts = `${report.count('fail')} failed, ${report.count('warn')} warned, ${report.count('ok')} ok, ${report.count('skip')} skipped`;
    return out + lines(tag(report.status), `${report.name}: ${counts}`);
}

/** The workflow command that annotates a check of `status`, where one does. */
const COMMANDS: Readonly<Record<Status, string | undefined>> = {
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
 * The message, the title and the file are escaped as the runner's own toolkit escapes them, so a
 * line break in a value stays inside its annotation and a file's name cannot add a property.
 */
export function github(report: Report): string {
    return report.checks
        .map((checked) => {
            const command = COMMANDS[checked.finding.status];
            return command === undefined
                ? ''
                : `::${command} ${properties(report.name, checked)}::${data(message(checked))}\n`;
        })
        .join('');
}

/** The title of the annotation of `checked`, and where it points. */
function properties(name: string, { title, finding: { location } }: Checked): string {
    let properties = `title=${property(`${name}: ${title}`)}`;
    if (location !== undefined) {
        properties += `,file=${property(location.file)}`;
        if (location.line !== undefined) {
            properties += `,line=${location.line}`;
        }
        if (location.column !== undefined) {
            properties += `,col=${location.column}`;
        }
    }
    return properties;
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

/** `message` as one command's message: a line break would start another command. */
function data(message: string): string {
    return message.replaceAll('%', '%25').replaceAll('\r', '%0D').replaceAll('\n', '%0A');
}

/** `value` as one property, where `:` and `,` end what they are in. */
function property(value: string): string {
    return data(value).replaceAll(':', '%3A').replaceAll(',', '%2C');
}
