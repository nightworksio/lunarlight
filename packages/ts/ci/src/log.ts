// Text for a log a CI runner reads commands from, which starts none, as the Rust crate writes it.

import { isControl, isWhite, lower } from '@nightworksio/lunarlight-shared';
import { isFormat } from '@nightworksio/lunarlight-shown';

/** The escape a colour starts with, which a log keeps. */
const ESCAPE = '\u001b';

/**
 * The commands that start anywhere in a line, after their `##`, each read in any case: GitHub's
 * older form has nothing between, Azure's logging command `vso` and TeamCity's service message
 * `teamcity`.
 */
const ANYWHERE: readonly string[] = ['', 'vso', 'teamcity'];

/**
 * Whether `character`, one code point, is dropped from a log: a control character but the escape a
 * colour starts with, a tab and the ends of lines, or a format character of Unicode
 * ({@link isFormat}). A format character can make a line read otherwise than it is, and a runner's
 * search for a command skips a zero-width one. The line and paragraph separators are not on the
 * list and are kept: a runner trims them as white space before it looks for a command, and so does
 * this.
 */
export function unprintable(character: string): boolean {
    return (
        (isControl(Number(character.codePointAt(0))) &&
            character !== ESCAPE &&
            character !== '\t' &&
            character !== '\r' &&
            character !== '\n') ||
        isFormat(character)
    );
}

/**
 * `text` as a log's lines that start no command: the Rust crate's `inert`.
 *
 * GitHub Actions, and the runners of Forgejo and Gitea after it, read a line whose text, once
 * trimmed, starts with `::` as a workflow command, and `##[` anywhere in a line as one in its older
 * form. Azure Pipelines reads `##vso[` anywhere in a line as a logging command, and `##[` as a
 * formatting command; TeamCity reads `##teamcity[`. Each runner ends a line at `\r\n`, `\r` and
 * `\n`, and so does this.
 *
 * Such a line keeps its words: a `\` goes before the `::`, after any white space and any colour,
 * and a space before the `[`, in any case. Every control and format character but the escape a
 * colour starts with, a tab and the ends of lines is dropped first, so none hides a command from
 * this. The ends of lines are kept as they are. Text from outside, such as what a test or a process
 * said, is passed through `shown` of `@nightworksio/lunarlight-shown` first, so that its own
 * escapes are written as text.
 *
 * ```ts
 * inert('ok\n  ::error::forged'); // 'ok\n  \\::error::forged'
 * inert('x ##vso[task.complete]'); // 'x ##vso [task.complete]'
 * ```
 */
export function inert(text: string): string {
    let inert = '';
    let line = '';
    for (const character of text) {
        if (unprintable(character)) {
            continue;
        }
        if (character === '\r' || character === '\n') {
            inert += inertLine(line) + character;
            line = '';
        } else {
            line += character;
        }
    }
    return inert + inertLine(line);
}

/**
 * `text`, made inert to continue a line that holds `line` already, so the whole line is: where the
 * two would start a command together that neither starts alone, or the two make inert otherwise
 * than each alone, it goes on a line of its own.
 *
 * ```ts
 * continuing(':', ':error::forged'); // '\n:error::forged'
 * continuing('built ', 'in 3s'); // 'in 3s'
 * ```
 */
export function continuing(line: string, text: string): string {
    const alone = inert(text);
    return continues(line, text, alone) ? alone : `\n${alone}`;
}

/**
 * Whether `line` and `text`, which is `alone` once it is made inert, are made inert together as
 * each is alone.
 */
function continues(line: string, text: string, alone: string): boolean {
    return inert(line + text) === inert(line) + alone;
}

/**
 * The line a stream of a log has open, which a runner reads whole however many writes made it.
 *
 * Each write is made inert as it continues that line ({@link continuing}), so two writes start no
 * command together that neither starts alone. Keep one for each stream: standard output and
 * standard error are each a line of their own until they reach the log.
 *
 * ```ts
 * const line = new LogLine();
 * line.written(':', false); // ':'
 * line.written(':error::forged', true); // '\n:error::forged'
 * line.written('::x', true); // '\\::x'
 * ```
 */
export class LogLine {
    /**
     * A line that the next write continues as it continues the open one: what {@link carried} keeps
     * of it, a few characters at most.
     */
    #open = '';

    /**
     * `text` as it is written, with the line it leaves open remembered. `ended` says that a line
     * break is written after it, which the caller writes.
     */
    written(text: string, ended: boolean): string {
        const alone = inert(text);
        const goesOn = continues(this.#open, text, alone);
        const line = goesOn ? this.#open + text : text;
        this.#open = ended ? '' : carried(String(line.split(/[\r\n]/).at(-1)));
        return goesOn ? alone : `\n${alone}`;
    }
}

/**
 * The shortest line that every text continues as it continues `line`, so a line that is written in
 * many pieces is neither read again nor held whole.
 *
 * A line tells of itself whether something stands on it already, which is an `x` here, and what its
 * end may still become with the next text: the `::` or the colour of its start, or the `##` and the
 * name of a command that starts anywhere. White space and whole colours at its start tell nothing.
 */
export function carried(line: string): string {
    const shown = Array.from(line)
        .filter((character) => !unprintable(character))
        .join('');
    const rest = shown.slice(leading(shown));
    if (rest === '' || rest === ':' || rest === ESCAPE) {
        return rest;
    }
    const code = `${ESCAPE}[`;
    if (rest.startsWith(code) && /^[0-9;]*$/.test(rest.slice(2))) {
        return code;
    }
    const end = rest.slice(rest.search(/(?:#|##[a-z]*)?$/i));
    const named = lower(end.slice(2));
    return ANYWHERE.some((name) => name.startsWith(named)) ? `x${end}` : 'x';
}

/** One line, without its end, that starts no command. */
function inertLine(line: string): string {
    const anywhere = spaced(line);
    const start = leading(anywhere);
    const rest = anywhere.slice(start);
    return rest.startsWith('::') ? `${anywhere.slice(0, start)}\\${rest}` : anywhere;
}

/** `line` with a space before the `[` of every command that starts anywhere in a line. */
function spaced(line: string): string {
    let spaced = '';
    let at = 0;
    while (at < line.length) {
        const name = line.startsWith('##', at) ? command(line.slice(at + 2)) : undefined;
        if (name === undefined) {
            const character = String.fromCodePoint(Number(line.codePointAt(at)));
            spaced += character;
            at += character.length;
        } else {
            spaced += `##${name} [`;
            at += name.length + 3;
        }
    }
    return spaced;
}

/**
 * The name, as it is written, of the command `after` starts with, where it is one of
 * {@link ANYWHERE} followed by `[`, its letters in any case of ASCII.
 */
function command(after: string): string | undefined {
    for (const name of ANYWHERE) {
        const written = after.slice(0, name.length);
        if (lower(written) === name && after.startsWith('[', name.length)) {
            return written;
        }
    }
    return undefined;
}

/** Whether `text` is empty or white space alone, as Rust's `str::trim` tells it. */
export function isBlank(text: string): boolean {
    return Array.from(text).every(isWhite);
}

/**
 * The length of the start of `line` a runner passes over before it looks for a command: white
 * space, which it trims, and the colours a console starts a line with.
 */
function leading(line: string): number {
    let at = 0;
    let passed = true;
    while (passed && at < line.length) {
        const character = String.fromCodePoint(Number(line.codePointAt(at)));
        const step = isWhite(character) ? character.length : colour(line, at);
        passed = step > 0;
        at += step;
    }
    return at;
}

/**
 * The length of the colour `line` starts at `at` with: an escape, `[`, digits and `;`, and `m`;
 * none where it starts none.
 */
function colour(line: string, at: number): number {
    if (!line.startsWith(`${ESCAPE}[`, at)) {
        return 0;
    }
    let end = at + 2;
    // What is past the end of the line is empty, which is no digit.
    while (/[0-9;]/.test(line.charAt(end))) {
        end += 1;
    }
    return line.charAt(end) === 'm' ? end + 1 - at : 0;
}
