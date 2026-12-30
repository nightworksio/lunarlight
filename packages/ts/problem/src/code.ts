import { debugQuoted, lower, trimmedAscii } from '@nightworksio/lunarlight-shared';

/**
 * How much a problem matters.
 *
 * Four levels, deliberately. More would not be applied consistently, and severity applied
 * inconsistently is worse than severity that is coarse. A code is declared with one, and a problem
 * reads it from there, so what a problem says about itself and what is published about its code
 * cannot differ.
 *
 * - `advisory`: for the record, nothing has to be done.
 * - `warning`: degraded or risky, and still working.
 * - `error`: something is broken. What a code is unless it says otherwise.
 * - `critical`: the consequences reach outside the machine, or data is at risk.
 */
export type Severity = 'advisory' | 'warning' | 'error' | 'critical';

/** The levels, from the least to the most. */
const SEVERITIES: readonly Severity[] = ['advisory', 'warning', 'error', 'critical'];

/**
 * What a process that ends on a problem exits with, unless its code says otherwise: the code every
 * shell reads as a failure and nothing more.
 */
export const FAILURE = 1;

/**
 * Whether a process may exit with `exit` to say it ended on a problem: from 1 to 125. Zero is
 * success, and a shell answers 126 and 127 for a command it could not run and the numbers above for
 * one a signal ended, so a script reading `$?` could not tell those from the problem.
 */
export function exitsWith(exit: number): boolean {
    return Number.isInteger(exit) && exit >= 1 && exit <= 125;
}

/** One code as it is declared, with everything that is published about it. */
export interface Declaration {
    /** The code, as it is shown, logged and searched for. */
    readonly code: string;
    /** The HTTP status a surface answering requests says a problem with this code with. */
    readonly status: number;
    /** How much a problem with this code matters: `error` where it is left out. */
    readonly severity?: Severity | undefined;
    /**
     * What a process that ends on a problem with this code exits with, for a script that reads
     * nothing else: {@link FAILURE} where it is left out.
     */
    readonly exit?: number | undefined;
    /** What kind of problem it is, in a few words that are the same every time. */
    readonly title: string;
    /**
     * The id of its title in the project's catalog of messages, for whoever tells a problem in
     * another language. Nothing where the title is told in English alone.
     */
    readonly titleId?: string | undefined;
    /** What it means and what to do about it, for a reader with no context. Markdown. */
    readonly docs: string;
    /**
     * The id of its docs in the project's catalog of messages, for whoever publishes the error index
     * in another language. Nothing where the docs are told in English alone.
     */
    readonly docsId?: string | undefined;
    /**
     * What a problem with it means for its reader, in a sentence, whatever happened in particular.
     * Nothing where its docs alone say it.
     */
    readonly means?: string | undefined;
    /** The URL of the page the code is explained on. */
    readonly index: string;
    /** When it stopped being raised, as a version or a date. Nothing while it is raised. */
    readonly retired?: string | undefined;
}

/**
 * The URI that identifies a kind of problem: its place in the error index, so following it
 * explains the problem.
 */
export function uri({ index, code }: Declaration): string {
    return `${index}#${lower(code)}`;
}

/**
 * Whether what is declared about a code explains it: the code can be written in a URL, its status
 * is an error's, and neither its title nor its docs are blank.
 */
export function explained(code: string, status: number, title: string, docs: string): boolean {
    return (
        /^[A-Za-z0-9_-]+$/.test(code) &&
        Number.isInteger(status) &&
        status >= 400 &&
        status <= 599 &&
        trimmedAscii(title) !== '' &&
        trimmedAscii(docs) !== ''
    );
}

/** Whether what a code is declared to mean says something: where it is given, it is not blank. */
export function meansSomething(means?: string): boolean {
    return means === undefined || trimmedAscii(means) !== '';
}

/**
 * A stable identifier for a kind of problem.
 *
 * Stability is the whole point: a reader who searches for a code should find the same answer a year
 * later. So a code is declared once, by {@link codes}, and carries everything that is said about
 * it. A place that raises a problem names the code and nothing else, and cannot disagree with what
 * is published.
 */
export class Code {
    /** Everything published about it. */
    readonly declaration: Declaration;

    private constructor(declaration: Declaration) {
        this.declaration = declaration;
    }

    /**
     * The code `declaration` declares, its severity and its exit code those it names or the
     * defaults. A code made this way is in no registry, and so in no index: {@link codes} makes the
     * codes of a project.
     *
     * @throws TypeError where the declaration explains nothing, which is also where it exits as a
     * success or as a shell would, in the words of the Rust crate with the code quoted as it quotes
     * it, or where it names no severity there is or means something blank.
     */
    static declared(declaration: Declaration): Code {
        const { code, status, title, docs, severity = 'error', exit = FAILURE } = declaration;
        if (!explained(code, status, title, docs) || !exitsWith(exit)) {
            throw new TypeError(
                `${debugQuoted(code)} explains nothing; a code is letters, digits, - and _, its status is from 400 to 599, its exit code from 1 to 125, and its title and docs are not blank`,
            );
        }
        if (!meansSomething(declaration.means)) {
            throw new TypeError(`${code} is declared to mean something, and a blank says nothing`);
        }
        if (!SEVERITIES.includes(severity)) {
            throw new TypeError(
                `${code} has no severity there is: it is one of ${SEVERITIES.join(', ')}`,
            );
        }
        return new Code(Object.freeze({ ...declaration, severity, exit }));
    }

    /**
     * What it means for its reader, whichever problem it is the code of: the sentence it is declared
     * with, and its docs where it has none.
     */
    get means(): string {
        return this.declaration.means ?? this.declaration.docs;
    }

    /** How much a problem with this code matters. */
    get severity(): Severity {
        return this.declaration.severity ?? 'error';
    }

    /** What a process that ends on a problem with this code exits with. */
    get exit(): number {
        return this.declaration.exit ?? FAILURE;
    }

    /** The code alone. What is published about it is in the index. */
    toString(): string {
        return this.declaration.code;
    }
}

/** What a project says about one of its codes. */
export interface Declared {
    /** The code as it is written, where that is not the name it is declared under. */
    readonly code?: string;
    readonly status: number;
    readonly title: string;
    /** The id of its title in the project's catalog of messages. */
    readonly titleId?: string;
    readonly docs: string;
    /** The id of its docs in the project's catalog of messages. */
    readonly docsId?: string;
    /** What a problem with it means for its reader, whatever happened in particular. */
    readonly means?: string;
    /** How much a problem with this code matters: `error` where it is left out. */
    readonly severity?: Severity;
    /** What a process that ends on it exits with, from 1 to 125: {@link FAILURE} where it is left out. */
    readonly exit?: number;
    /** When it stopped being raised. A retired code has no constant, so nothing can raise it. */
    readonly retired?: string;
}

/** The codes `declared` makes: one for each that is not retired, and `CODES` for the index. */
export type Codes<T extends Readonly<Record<string, Declared>>> = {
    readonly [Name in keyof T as T[Name] extends { readonly retired: string } ? never : Name]: Code;
} & {
    /** Every code declared, retired ones included, with what is published about each. */
    readonly CODES: readonly Declaration[];
};

/**
 * Declares a project's codes, each with what is published about it.
 *
 * ```ts
 * const errors = codes('https://acme.example/errors', {
 *     ACME_E0001: { status: 409, title: 'The order has already shipped', docs: 'Return it instead.' },
 *     ACME_E0002: { status: 503, title: 'The warehouse is closed', docs: 'It opens at eight.', retired: '2.0' },
 * });
 * new Problem(errors.ACME_E0001, 'Order 12 has shipped.', 'It cannot be changed.', 'Return it.');
 * ```
 *
 * A code is never taken out of the list and never given to another problem: a reader who searches
 * for an old one must not land on something else. One that is no longer raised says when it was
 * `retired`, has no constant, and stays in `CODES`.
 *
 * A code is an `error` and ends a process with {@link FAILURE} unless it names its `severity` and
 * its `exit`.
 *
 * @throws TypeError where a code explains nothing, means something blank, names no severity there is, exits as a success
 * or as a shell would, is declared twice, or is named `CODES`.
 */
export function codes<const T extends Readonly<Record<string, Declared>>>(
    index: string,
    declared: T,
): Codes<T> {
    const made: Record<string, Code | readonly Declaration[]> = {};
    const all: Declaration[] = [];
    for (const [name, written] of Object.entries(declared)) {
        const {
            code = name,
            status,
            title,
            titleId,
            docs,
            docsId,
            means,
            severity,
            exit,
            retired,
        } = written;
        const one = Code.declared({
            code,
            status,
            title,
            titleId,
            docs,
            docsId,
            means,
            index,
            severity,
            exit,
            retired,
        });
        if (name === 'CODES' || all.some((other) => other.code === code)) {
            throw new TypeError(`${name} cannot be declared: the name or its code is taken`);
        }
        all.push(one.declaration);
        if (retired === undefined) {
            made[name] = one;
        }
    }
    made['CODES'] = Object.freeze(all);
    return Object.freeze(made) as Codes<T>;
}
