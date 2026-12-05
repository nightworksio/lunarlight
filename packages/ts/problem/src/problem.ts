import { type Code, uri } from './code.ts';
import { withheldText } from './withheld.ts';

/** The media type of a problem document (RFC 9457). */
export const PROBLEM = 'application/problem+json';

/** A problem as a document says it (RFC 9457), with the rest of its explanation beside it. */
export interface Document {
    /** The code's place in the error index. */
    readonly type: string;
    /** The code's title, the same every time. */
    readonly title: string;
    /** The code's status. */
    readonly status: number;
    /** What happened. */
    readonly detail: string;
    readonly code: string;
    readonly means: string;
    readonly todo: string;
}

/**
 * Something that went wrong, in the form its reader can act on.
 *
 * What happened, what it means and what to do are required rather than a convention, so a problem
 * that explains nothing cannot be made. An error without a remedy is a dead end, and "the remedy
 * comes later" is how an error model erodes, one message at a time.
 *
 * As JSON it is a problem document, to be answered with its {@link Problem.status} as
 * `application/problem+json`; {@link respond} does both. The technical {@link Problem.detail} is
 * not in the document: it is for whoever runs the service, and a document is read by whoever
 * called it.
 */
export class Problem extends Error {
    override readonly name = 'Problem';
    /** The kind of problem it is. */
    readonly code: Code;
    /** What happened, in one plain sentence. */
    readonly what: string;
    /** What it means for the reader. */
    readonly means: string;
    /** What to do about it, phrased as something to do rather than something to know. */
    readonly todo: string;
    /** The underlying technical detail, any credential in it withheld. */
    readonly detail: string | undefined;

    constructor(code: Code, what: string, means: string, todo: string, detail?: string) {
        super(`${code.toString()}: ${what}`);
        this.code = code;
        this.what = what;
        this.means = means;
        this.todo = todo;
        this.detail = detail === undefined ? undefined : withheldText(detail);
    }

    /**
     * The problem with the underlying technical detail, any credential in it withheld.
     *
     * Detail is where a service's own words are quoted, and a service that echoes its
     * configuration back in an error is ordinary. So the withholding happens here rather than at
     * each place that quotes one.
     */
    withDetail(detail: string): Problem {
        return new Problem(this.code, this.what, this.means, this.todo, detail);
    }

    /** The HTTP status it is said with: the one its code is declared with. */
    get status(): number {
        return this.code.declaration.status;
    }

    /** The code and what happened, on one line, for a log. */
    override toString(): string {
        return this.message;
    }

    /** The problem document, without the detail. */
    toJSON(): Document {
        const { declaration } = this.code;
        return {
            type: uri(declaration),
            title: declaration.title,
            status: declaration.status,
            detail: this.what,
            code: declaration.code,
            means: this.means,
            todo: this.todo,
        };
    }
}

/** The answer a surface that serves requests gives for `problem`. */
export function respond(problem: Problem, headers?: HeadersInit): Response {
    const answer = new Headers(headers);
    answer.set('content-type', PROBLEM);
    return new Response(JSON.stringify(problem), { status: problem.status, headers: answer });
}

/**
 * Turns a typed error into the problem its reader sees. The code is the caller's, because an
 * error arises in many projects and each has its own codes.
 */
export interface Explain {
    /** This error, explained, as the problem `code`. */
    explain(code: Code): Problem;
}
