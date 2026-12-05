/** One code as it is declared, with everything that is published about it. */
export interface Declaration {
    /** The code, as it is shown, logged and searched for. */
    readonly code: string;
    /** The HTTP status a surface answering requests says a problem with this code with. */
    readonly status: number;
    /** What kind of problem it is, in a few words that are the same every time. */
    readonly title: string;
    /** What it means and what to do about it, for a reader with no context. Markdown. */
    readonly docs: string;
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
    return `${index}#${code.replace(/[A-Z]+/g, (letters) => letters.toLowerCase())}`;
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
        blank(title) !== '' &&
        blank(docs) !== ''
    );
}

/** `text` without the ASCII white space around it, which is what is asked of a title. */
function blank(text: string): string {
    return text.replace(/^[\t\n\f\r ]+|[\t\n\f\r ]+$/g, '');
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
     * The code `declaration` declares. A code made this way is in no registry, and so in no
     * index: {@link codes} makes the codes of a project.
     *
     * @throws TypeError where the declaration explains nothing.
     */
    static declared(declaration: Declaration): Code {
        const { code, status, title, docs } = declaration;
        if (!explained(code, status, title, docs)) {
            throw new TypeError(
                `${code} explains nothing: a code is letters, digits, - and _, its status is from 400 to 599, and its title and docs are not blank`,
            );
        }
        return new Code(Object.freeze({ ...declaration }));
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
    readonly docs: string;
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
 * @throws TypeError where a code explains nothing, is declared twice, or is named `CODES`.
 */
export function codes<const T extends Readonly<Record<string, Declared>>>(
    index: string,
    declared: T,
): Codes<T> {
    const made: Record<string, Code | readonly Declaration[]> = {};
    const all: Declaration[] = [];
    for (const [name, { code = name, status, title, docs, retired }] of Object.entries(declared)) {
        const one = Code.declared({ code, status, title, docs, index, retired });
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
