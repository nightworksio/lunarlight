// A report, written for a person and for a GitHub Actions run. What a report says is the same in
// each, and in its JSON: only who reads it differs.
import type { Status } from './finding.ts';
import type { Checked, Report } from './report.ts';

/** What a line begins with when it continues the value of the line above. */
const CONTINUED = '  | ';

/**
 * The characters that show as nothing and still change what a reader sees, each written as its
 * escape: the format characters of Unicode that have no mark of their own, and the two separators
 * that end a line without being a line feed. They are listed, and not asked of a table, so that
 * every implementation escapes exactly the same ones.
 */
const INVISIBLE: readonly (readonly [number, number])[] = [
    // The soft hyphen.
    [0xad, 0xad],
    // The Arabic letter mark, which turns the direction of text.
    [0x61c, 0x61c],
    // The Mongolian vowel separator.
    [0x180e, 0x180e],
    // Zero-width spaces and joiners, and the left-to-right and right-to-left marks.
    [0x200b, 0x200f],
    // The line and paragraph separators, and the embeddings and overrides of direction.
    [0x2028, 0x202e],
    // The word joiner, the invisible operators and the isolates.
    [0x2060, 0x206f],
    // The byte order mark, a zero-width space anywhere but first.
    [0xfeff, 0xfeff],
    // The interlinear annotation marks.
    [0xfff9, 0xfffb],
    // The format controls of Egyptian hieroglyphs.
    [0x13430, 0x1343f],
    // The format controls of shorthand.
    [0x1bca0, 0x1bca3],
    // The format controls of musical notation.
    [0x1d173, 0x1d17a],
    // The tag characters, which spell text nobody sees.
    [0xe0000, 0xe007f],
];

/** `status` as a line begins with it, padded so what follows lines up. */
function tag(status: Status): string {
    return `[${status}]`.padEnd(7);
}

/** Whether the character `point` is a control character or one of {@link INVISIBLE}. */
export function escaped(point: number): boolean {
    return (
        point <= 0x1f ||
        (point >= 0x7f && point <= 0x9f) ||
        INVISIBLE.some(([first, last]) => point >= first && point <= last)
    );
}

/** The escape of an escaped character, as Rust writes it. */
function escape(character: string, point: number): string {
    return character === '\t' ? '\\t' : character === '\r' ? '\\r' : `\\u{${point.toString(16)}}`;
}

/**
 * `text` after `lead`, each further line of it after {@link CONTINUED}, and every control and
 * invisible character in it as its escape. A line ends at a line feed, and a carriage return
 * before it belongs to the ending; anywhere else it is escaped.
 *
 * A doctor quotes what it was handed, and printed as it came a value holding a line break would
 * start a line of its own, which a GitHub Actions runner reads as a command where it starts with
 * `::`. So every line begins with text this renderer chose, and no value can move the cursor,
 * recolour the terminal, or read as another value than it is.
 */
function lines(lead: string, text: string): string {
    return text
        .split('\n')
        .map((line, at) => {
            const ended = line.endsWith('\r') ? line.slice(0, -1) : line;
            let written = at === 0 ? lead : CONTINUED;
            for (const character of ended) {
                const point = Number(character.codePointAt(0));
                written += escaped(point) ? escape(character, point) : character;
            }
            return `${written}\n`;
        })
        .join('');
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

/** What the annotation says, one sentence or one piece of evidence to a line. */
function message({ finding }: Checked): string {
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
