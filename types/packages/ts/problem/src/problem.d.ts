import { type Code, type Severity } from './code.ts';
/** The media type of a problem document (RFC 9457). */
export declare const PROBLEM = "application/problem+json";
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
    /** The code's severity. */
    readonly severity: Severity;
    /** Whole seconds until asking again may succeed, where that is known. */
    readonly retry_after?: number;
    /** The problem that led to this one, as a document of its own, where there is one. */
    readonly cause?: Document;
}
/** What a problem carries beside its explanation. */
export interface Beside {
    /**
     * The wait before asking again may succeed, in milliseconds. It is kept in whole seconds, as a
     * `Retry-After` header says it, so a part of a second is rounded up.
     */
    readonly retryAfterMs?: number | undefined;
    /** The problem that led to this one. */
    readonly cause?: Problem | undefined;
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
export declare class Problem extends Error {
    #private;
    readonly name = "Problem";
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
    /** Whole seconds until asking again may succeed, where that is known. */
    readonly retryAfter: number | undefined;
    /**
     * The problem that led to this one. It is the error's `cause`, so whatever walks a chain of
     * errors walks the chain of problems.
     */
    readonly cause: Problem | undefined;
    /** @throws TypeError where the wait is not a number of milliseconds of none or more. */
    constructor(code: Code, what: string, means: string, todo: string, detail?: string, { retryAfterMs, cause }?: Beside);
    /**
     * The problem with the underlying technical detail, any credential in it withheld.
     *
     * Detail is where a service's own words are quoted, and a service that echoes its
     * configuration back in an error is ordinary. So the withholding happens here rather than at
     * each place that quotes one.
     */
    withDetail(detail: string): Problem;
    /**
     * The problem, saying that asking again may succeed once `milliseconds` have passed, and not
     * before.
     *
     * A value the problem carries and nothing more: {@link respond} says it as a `Retry-After`
     * header, and whoever tries again decides whether to. A wait is said in whole seconds, as that
     * header says it, so a part of a second is rounded up: asking a moment late costs a moment,
     * and asking a moment early costs another refusal.
     *
     * @throws TypeError where the wait is not a number of milliseconds of none or more.
     */
    withRetryAfter(milliseconds: number): Problem;
    /**
     * The problem, led to by `cause`.
     *
     * Several problems often share one root: twenty requests fail because one name does not
     * resolve. Each says what happened to it, and the cause says why, once, where every one of
     * them can point at it.
     */
    causedBy(cause: Problem): Problem;
    /** How much it matters: its code's severity. */
    get severity(): Severity;
    /** What a process that ends on it exits with: the number its code is declared with. */
    get exit(): number;
    /** The HTTP status it is said with: the one its code is declared with. */
    get status(): number;
    /** The code and what happened, on one line, for a log. */
    toString(): string;
    /**
     * The problem document, without the detail. A wait and a cause are in it only where there is
     * one: a member that is there with nothing in it reads as a wait of no time, or a cause that is
     * empty.
     */
    toJSON(): Document;
    /**
     * The problem document as the text a surface answers with: its members in their order, its
     * cause a document of its own, and the detail given with `withDetail` left out, as the Rust
     * crate's `document` writes it; `what` is the document's `detail`.
     */
    document(): string;
}
/**
 * The answer a surface that serves requests gives for `problem`: its document, with its status, and
 * the wait it carries as `Retry-After`.
 */
export declare function respond(problem: Problem, headers?: HeadersInit): Response;
/**
 * Turns a typed error into the problem its reader sees. The code is the caller's, because an
 * error arises in many projects and each has its own codes.
 */
export interface Explain {
    /** This error, explained, as the problem `code`. */
    explain(code: Code): Problem;
}
/** One problem, with how many times it happened. */
export declare class Repeated {
    /** The problem, as it was first reported. */
    readonly problem: Problem;
    /** How many times it happened. Always at least one. */
    readonly times: number;
    constructor(problem: Problem, times: number);
    /**
     * How the count is said, or nothing where there is nothing to say: once is just the problem,
     * and "1 time" reads as a mistake in whatever shows it.
     */
    said(): string | undefined;
}
/**
 * `problems` with each that is the same as one before it folded into that one, which keeps its
 * place and counts it.
 *
 * Twenty requests failing for one reason is one thing wrong, and a list that says it twenty times
 * reads as twenty. The same is the same code, all that is declared about it, and the same account
 * of what happened. The same code about two different things, two files or two services, is the
 * same kind of problem twice, and folding those would report one of them and hide the other. What
 * it means and what to do follow from what happened, and the detail is for whoever runs the
 * service, so neither makes two problems different. The first of each is the one kept.
 */
export declare function folded(problems: Iterable<Problem>): Repeated[];
