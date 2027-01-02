// The commands a workflow writes to its log and to the files its runner reads, as the Rust crate
// writes them: an annotation, a mask and a step's output.

import { type Code, type Explain, Problem } from '@nightworksio/lunarlight-problem';
import type { Message, Said, Says } from '@nightworksio/lunarlight-said';
import type { Secret } from '@nightworksio/lunarlight-secret';

import { isBlank, unprintable } from './log.ts';
import * as messages from './messages.ts';

/** How loud an annotation is, as GitHub Actions names its commands. */
export type Level = 'notice' | 'warning' | 'error';

/** Where an annotation is, and what titles it: each left out, or undefined, where it has none. */
export interface Placed {
    /** What titles the annotation. */
    readonly title?: string | undefined;
    /** The file it is about, written from the repository's root. */
    readonly file?: string | undefined;
    /** The line it starts on, counted from one. */
    readonly line?: number | undefined;
    /** The line it ends on. */
    readonly endLine?: number | undefined;
    /** The column it starts at, counted from one. */
    readonly column?: number | undefined;
    /** The column it ends at. */
    readonly endColumn?: number | undefined;
}

/**
 * The annotation of `level` saying `message`, placed and titled as `placed` says, as the workflow
 * command GitHub Actions reads from one line of a log, without its end: the Rust crate's
 * `Annotation`.
 *
 * Its properties are written in one order: `title`, `file`, `line`, `endLine`, `col` and
 * `endColumn`. Every control and format character but a tab and the ends of lines is dropped from
 * the message, the title and the file, the escape a colour starts with too, as a log drops them, so
 * that no escape sequence reaches the log. Then `%`, carriage return and line feed are escaped in
 * all three, and `:` and `,` in the title and the file as well, which are properties and end at
 * either. A line break in a value then stays inside its annotation and cannot begin another
 * command, and a file's name cannot add a property of its own.
 *
 * ```ts
 * annotation('error', 'it broke', { file: 'a.rs', line: 3 });
 * // '::error file=a.rs,line=3::it broke'
 * ```
 */
export function annotation(level: Level, message: string, placed: Placed = {}): string {
    const texts = [
        ['title', placed.title],
        ['file', placed.file],
    ] as const;
    const numbers = [
        ['line', placed.line],
        ['endLine', placed.endLine],
        ['col', placed.column],
        ['endColumn', placed.endColumn],
    ] as const;
    const properties = [
        ...texts.flatMap(([name, value]) =>
            value === undefined ? [] : [`${name}=${escapeProperty(printable(value))}`],
        ),
        ...numbers.flatMap(([name, value]) => (value === undefined ? [] : [`${name}=${value}`])),
    ];
    const gap = properties.length === 0 ? '' : ' ';
    return `::${level}${gap}${properties.join(',')}::${escapeMessage(printable(message))}`;
}

/** `text` with what a log drops dropped, and the escape a colour starts with too. */
function printable(text: string): string {
    return Array.from(text)
        .filter((character) => character !== '\u001b' && !unprintable(character))
        .join('');
}

/**
 * `message` as the message of a workflow command: `%`, carriage return and line feed escaped, as
 * the runner's toolkit escapes them, so that it stays one command.
 */
export function escapeMessage(message: string): string {
    return message.replaceAll('%', '%25').replaceAll('\r', '%0D').replaceAll('\n', '%0A');
}

/**
 * `value` as a property of a workflow command: escaped as a message is, and `:` and `,` as well,
 * which end a property.
 */
export function escapeProperty(value: string): string {
    return escapeMessage(value).replaceAll(':', '%3A').replaceAll(',', '%2C');
}

/**
 * The commands that mask `secret` in the log, each a `Secret` derived from it, so that none is
 * shown where it is printed: the value whole, and each of its lines that is not, for a runner masks
 * a value of several lines a line at a time. A part that is blank is no mask, since it would hide
 * every space of the log. As the Rust crate's `masks`.
 */
export function masks(secret: Secret): Secret[] {
    const value = secret.expose();
    const lines = value.split(/\r\n|\r|\n/).filter((line) => line !== value);
    return [value, ...lines]
        .filter((part) => !isBlank(part))
        .map((part) => secret.derived(`::add-mask::${escapeMessage(part)}`));
}

/** Why a step's output is not written, by the name it has in every language. */
export type OutputKind = 'name' | 'delimiter' | 'delimiter_in_value';

/** Every kind, in the order Rust declares them. */
export const OUTPUT_KINDS: readonly OutputKind[] = ['name', 'delimiter', 'delimiter_in_value'];

/** What each kind says. */
const SAYS: Readonly<Record<OutputKind, () => Message>> = {
    name: messages.outputName,
    delimiter: messages.outputDelimiter,
    delimiter_in_value: messages.outputDelimiterInValue,
};

/**
 * Why a step's output is not written, as the Rust crate's `OutputError` says it. The name and the
 * delimiter are the caller's own, and nothing of the value is shown: it holds its kind alone.
 */
export class OutputError extends Error implements Explain, Says {
    override readonly name = 'OutputError';
    /** What it says, in no language. */
    readonly said: Said;
    readonly #message: Message;
    /** Why, the same in every language. */
    readonly kind: OutputKind;

    /** @internal */
    constructor(kind: OutputKind) {
        const message = SAYS[kind]();
        super(message.english);
        this.said = message.said;
        this.#message = message;
        this.kind = kind;
    }

    explain(code: Code): Problem {
        return Problem.saying(
            code,
            messages.explainedOutputWhat(),
            messages.explainedOutputMeans(),
            this.kind === 'name'
                ? messages.explainedOutputName()
                : messages.explainedOutputDelimiter(),
        ).withDetail(this.#message);
    }
}

/**
 * What is appended to the file a step's outputs are written to (`GITHUB_OUTPUT`), to hand the
 * output `name` holding `value` to later steps, as the Rust crate's `output` writes it: the name, a
 * heredoc of `delimiter`, the value and the delimiter, each on a line of its own. A delimiter drawn
 * at random for each output, as the runner's toolkit draws one, keeps a value from ending it.
 *
 * ```ts
 * output('built', 'yes', 'ghadelimiter_1'); // 'built<<ghadelimiter_1\nyes\nghadelimiter_1\n'
 * ```
 *
 * @throws {@link OutputError} of kind `name` where the name is empty or holds a line break, `=` or
 *   `<`; `delimiter` where the delimiter is empty, holds a line break, or is in the name; and
 *   `delimiter_in_value` where the value holds the delimiter.
 */
export function output(name: string, value: string, delimiter: string): string {
    if (name === '' || /[\r\n=<]/.test(name)) {
        throw new OutputError('name');
    }
    // Every name has an empty delimiter in it.
    if (/[\r\n]/.test(delimiter) || name.includes(delimiter)) {
        throw new OutputError('delimiter');
    }
    if (value.includes(delimiter)) {
        throw new OutputError('delimiter_in_value');
    }
    return `${name}<<${delimiter}\n${value}\n${delimiter}\n`;
}
