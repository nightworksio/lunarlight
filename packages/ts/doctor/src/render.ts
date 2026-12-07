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
 * Every control and format character but a tab and the ends of lines is dropped from the message,
 * the title and the file, as a log drops them ({@link FORMATTING}), so that no escape sequence
 * reaches the log. Then they are escaped as the runner's own toolkit escapes them, so a line break
 * in a value stays inside its annotation and a file's name cannot add a property.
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

/**
 * The format characters of Unicode (general category Cf, Unicode 16) a log drops: each can make a
 * line read otherwise than it is, as a bidi override, an isolate, a zero-width character, a tag or
 * a soft hyphen does. They are listed, and not asked of a table, so that every implementation
 * drops exactly the same ones.
 */
const FORMATTING: readonly (readonly [number, number])[] = [
    [0xad, 0xad],
    [0x600, 0x605],
    [0x61c, 0x61c],
    [0x6dd, 0x6dd],
    [0x70f, 0x70f],
    [0x890, 0x891],
    [0x8e2, 0x8e2],
    [0x180e, 0x180e],
    [0x200b, 0x200f],
    [0x202a, 0x202e],
    [0x2060, 0x2064],
    [0x2066, 0x206f],
    [0xfeff, 0xfeff],
    [0xfff9, 0xfffb],
    [0x110bd, 0x110bd],
    [0x110cd, 0x110cd],
    [0x13430, 0x1343f],
    [0x1bca0, 0x1bca3],
    [0x1d173, 0x1d17a],
    [0xe0000, 0xe007f],
];

/**
 * Whether the character `point` is dropped: a control character but a tab and the ends of lines,
 * or one of {@link FORMATTING}.
 */
function unprintable(point: number): boolean {
    const control = point <= 0x1f || (point >= 0x7f && point <= 0x9f);
    return (
        (control && point !== 0x09 && point !== 0x0a && point !== 0x0d) ||
        FORMATTING.some(([first, last]) => point >= first && point <= last)
    );
}

/**
 * `message` as one command's message: what a log drops is dropped, and a line break would start
 * another command.
 */
function data(message: string): string {
    return Array.from(message)
        .filter((character) => !unprintable(Number(character.codePointAt(0))))
        .join('')
        .replaceAll('%', '%25')
        .replaceAll('\r', '%0D')
        .replaceAll('\n', '%0A');
}

/** `value` as one property, where `:` and `,` end what they are in. */
function property(value: string): string {
    return data(value).replaceAll(':', '%3A').replaceAll(',', '%2C');
}
