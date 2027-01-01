import {
    type Beyond,
    NOTHING_MORE,
    Remedy,
    type RemedyDocument,
    type Say,
    type State,
    type Step,
    type StepDocument,
    beyondTranslated,
    keptOf,
    quoted,
    stateOf,
} from './beside.ts';
import { type Code, type Severity, uri } from './code.ts';
import { type Member, withMember } from './member.ts';
import * as messages from './messages.ts';
import { Said, type Message, type Sentence } from '@nightworksio/lunarlight-said';
import { withheldSaid, withheldText, withheldTold } from '@nightworksio/lunarlight-secret';

/** The media type of a problem document (RFC 9457). */
export const PROBLEM = 'application/problem+json';

/** A problem as a document says it (RFC 9457), with the rest of its explanation beside it. */
export interface Document {
    /** The code's place in the error index. */
    readonly type: string;
    /** The code's title, the same every time but for the language. */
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
    /** Where it stands, where the reader cannot simply act on it. */
    readonly state?: State;
    /** Whole seconds until asking again may succeed, where that is known. */
    readonly retry_after?: number;
    /**
     * Each thing to do, the most likely first and `todo` that one, where there are more or one names
     * its place.
     */
    readonly remedies?: readonly RemedyDocument[];
    /** Each step of the work it ended part-way, with what it came to. */
    readonly steps?: readonly StepDocument[];
    /** That it has a detail, which is not in the document, where the problem marks one. */
    readonly detail_withheld?: true;
    /**
     * What `detail`, `means` and `todo` say in no language, each by that name, where they are
     * messages.
     */
    readonly message?: Readonly<Record<'detail' | 'means' | 'todo', ReturnType<Said['toJSON']>>> & {
        /** What `title` says, where the code names its id. */
        readonly title?: ReturnType<Said['toJSON']>;
    };
    /** The problem that led to this one, as a document of its own, where there is one. */
    readonly cause?: Document;
    /** Each extension member, by its name: the value its JSON reads as. */
    readonly [member: string]: unknown;
}

/** What a problem's three sentences say, each the id of a message with its arguments. */
export interface Sentences {
    /** What happened. */
    readonly what: Said;
    /** What it means for the reader. */
    readonly means: Said;
    /** What to do about it. */
    readonly todo: Said;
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
 *
 * An extension member is no property of it: what an inspector lists and what `toString` writes
 * hold none. A member's value is whatever the caller wrote into it, and leaves in the document and
 * through {@link Problem.members}, which are asked for by name.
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
    /** Whole seconds until asking again may succeed, where that is known. */
    readonly retryAfter: number | undefined;
    /**
     * The problem that led to this one. It is the error's `cause`, so whatever walks a chain of
     * errors walks the chain of problems.
     */
    declare readonly cause: Problem | undefined;
    /** Its extension members, in the order they were given. */
    #members: readonly Member[] = [];
    /** What its sentences say in no language, where they are messages. */
    #said: Sentences | undefined;
    /** What its technical detail says in no language, where it is a message. */
    #detailSaid: Said | undefined;
    /** Its code's title in the language it is told in. */
    #title: string | undefined;
    /** What it says beyond its explanation. */
    #beyond: Beyond = NOTHING_MORE;

    /**
     * Any credential in `what`, `means` and `todo` is withheld, as a step's name is: `what` is the
     * message of the error and the document's `detail`, and a caller may have made it of what
     * another system said.
     *
     * @throws TypeError where the wait is not a number of milliseconds of none or more.
     */
    constructor(
        code: Code,
        what: string,
        means: string,
        todo: string,
        detail?: string,
        { retryAfterMs, cause }: Beside = {},
    ) {
        const said = withheldText(what);
        super(`${code.toString()}: ${said}`, cause === undefined ? undefined : { cause });
        this.code = code;
        this.what = said;
        this.means = withheldText(means);
        this.todo = withheldText(todo);
        this.detail = quoted(detail);
        if (retryAfterMs !== undefined && !(Number.isFinite(retryAfterMs) && retryAfterMs >= 0)) {
            throw new TypeError(`a wait of ${String(retryAfterMs)} ms is no wait`);
        }
        this.retryAfter = retryAfterMs === undefined ? undefined : Math.ceil(retryAfterMs / 1000);
    }

    /**
     * The problem `code` whose three texts are sentences: what happened, what it means and what
     * to do, each in English as the constructor takes it, with its id and its arguments kept beside
     * it. The document holds those in its member `message`, for whoever shows it in another
     * language. What reads as a credential in an argument is withheld from both.
     *
     * The document writes the English whole, so each is a sentence, which has no private argument. A
     * path, or a text a stranger sent, belongs in the detail, which no document holds.
     *
     * @throws TypeError where one is a message and no sentence, as a caller no checker reads may
     * hand over
     */
    static saying(code: Code, what: Sentence, means: Sentence, todo: Sentence): Problem {
        const kept = { what: keptOf(what), means: keptOf(means), todo: keptOf(todo) };
        const made = new Problem(code, kept.what.english, kept.means.english, kept.todo.english);
        made.#said = { what: kept.what.said, means: kept.means.said, todo: kept.todo.said };
        return made;
    }

    /** What its three sentences say in no language, where {@link Problem.saying} made it. */
    get said(): Sentences | undefined {
        return this.#said;
    }

    /**
     * The problem with its three sentences in other words, as `say` puts each into the language of
     * whoever reads the document, or `undefined` where it was not made of messages or `say` has none
     * for one of them: a problem is told in one language, its other remedies and the names of its
     * steps too. A remedy that is no message leaves the whole as it was; a step that is none is
     * called by an id, which stands.
     *
     * Its title is told too, where its code names the id of one, and so is each problem that led to
     * it: where one of those is not, the whole stays as it was. {@link Problem.isToldWhole} says
     * whether every title was. All else is as it was, so the log of a problem is written from the
     * one this was made of.
     */
    translated(say: Say): Problem | undefined {
        const said = this.#said;
        if (said === undefined) {
            return undefined;
        }
        const [what, means, todo] = [said.what, said.means, said.todo].map((one) =>
            withheldTold(one, say),
        );
        const beyond = beyondTranslated(this.#beyond, say);
        if (
            what === undefined ||
            means === undefined ||
            todo === undefined ||
            beyond === undefined
        ) {
            return undefined;
        }
        const { titleId } = this.code.declaration;
        const title = titleId === undefined ? undefined : say(new Said(titleId));
        const led = this.cause?.translated(say);
        if (
            (titleId !== undefined && title === undefined) ||
            (this.cause !== undefined && led === undefined)
        ) {
            return undefined;
        }
        const beside = { ...this.#beside(), cause: led };
        const made = new Problem(this.code, what, means, todo, undefined, beside);
        made.#keeping(this).#beyond = beyond;
        made.#title = title;
        return made;
    }

    /**
     * Whether each part of its document a person reads is a message, its title and those of the
     * problems that led to it among them, so that all of it is in the language it is
     * {@link Problem.translated} into, and `Content-Language` may say so.
     */
    get isToldWhole(): boolean {
        const { titleId } = this.code.declaration;
        const led = this.cause === undefined || this.cause.isToldWhole;
        return this.#said !== undefined && titleId !== undefined && led;
    }

    /** Its title: its code's, in the language the problem is told in. */
    get title(): string {
        return this.#title ?? this.code.declaration.title;
    }

    /**
     * What its technical detail says in no language, where {@link Problem.withDetail} was given a
     * message. As the detail itself, it is in no document.
     */
    get detailSaid(): Said | undefined {
        return this.#detailSaid;
    }

    /** What it carries beside its explanation, to make another like it. */
    #beside(): Beside {
        const { retryAfter, cause } = this;
        return { retryAfterMs: retryAfter === undefined ? undefined : retryAfter * 1000, cause };
    }

    /**
     * The problem with the underlying technical detail, any credential in it withheld.
     *
     * Detail is where a service's own words are quoted, and a service that echoes its
     * configuration back in an error is ordinary. So the withholding happens here rather than at
     * each place that quotes one.
     *
     * A message is its English, and what it says in no language is kept beside it, for a log or a
     * terminal in another language.
     */
    withDetail(detail: string | Message): Problem {
        const kept =
            typeof detail === 'string'
                ? { english: detail, said: undefined }
                : withheldSaid(detail);
        const made = new Problem(
            this.code,
            this.what,
            this.means,
            this.todo,
            kept.english,
            this.#beside(),
        );
        made.#members = this.#members;
        made.#said = this.#said;
        made.#beyond = this.#beyond;
        made.#title = this.#title;
        made.#detailSaid = kept.said;
        return made;
    }

    /**
     * The problem, its document holding the member `name` of `value` beside its own: an extension
     * member, as RFC 9457 names one, which says of this one problem what its code does not, such as
     * each field of a form that was refused.
     *
     * `value` is one JSON value, as text, and is written into the document as it is given, without
     * the whitespace around it, after the document's own members and the extension members given
     * before. It is the caller's to build, and nothing is withheld from it: it is for whoever is
     * answered with the document, and is in no log line.
     *
     * @throws {MemberError} where the name is none every language writes, is one the document
     * writes itself or one given before, where the problem holds `MOST_MEMBERS` already, and where
     * the value is longer than `MOST_MEMBER_BYTES`, nests deeper than `MOST_MEMBER_DEPTH` or is not
     * JSON
     */
    withMember(name: string, value: string): Problem {
        const members = withMember(this.#members, name, value);
        const made = this.#again(this.#beside());
        made.#members = members;
        return made;
    }

    /** Its extension members, each its name and the JSON text of its value, in the order given. */
    get members(): readonly Member[] {
        return this.#members;
    }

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
    withRetryAfter(milliseconds: number): Problem {
        return this.#again({ ...this.#beside(), retryAfterMs: milliseconds });
    }

    /**
     * The problem, led to by `cause`.
     *
     * Several problems often share one root: twenty requests fail because one name does not
     * resolve. Each says what happened to it, and the cause says why, once, where every one of
     * them can point at it.
     */
    causedBy(cause: Problem): Problem {
        return this.#again({ ...this.#beside(), cause });
    }

    /**
     * The problem, standing where `state` says.
     *
     * @throws TypeError where it is no state there is, as a caller no checker reads may hand over
     */
    inState(state: State): Problem {
        return this.#saying({ state: stateOf(state) });
    }

    /** The problem, naming where what to do is done, as a {@link Remedy} names it of another. */
    todoAt(place: string): Problem {
        return this.#saying({ place: quoted(place) });
    }

    /** The problem, with `remedy` to try where those before it did not help. */
    orTry(remedy: Remedy): Problem {
        return this.#saying({ others: [...this.#beyond.others, remedy] });
    }

    /**
     * The problem, with what each step of the work it ended came to, in the order of the work and
     * in place of any it was given before.
     */
    withSteps(steps: Iterable<Step>): Problem {
        return this.#saying({ steps: Array.from(steps) });
    }

    /**
     * The problem, its document saying in `detail_withheld` that there is a detail which is not in
     * it: for a caller who may ask whoever runs the service for the rest. A problem with no detail
     * says nothing of one.
     *
     * Nothing says it unasked, as that there is more to know is itself something a stranger learns. A
     * problem that led to this one is not marked in this one's document.
     */
    markingDetail(): Problem {
        return this.#saying({ marking: true });
    }

    /** Where it stands: what the reader can do about it, unless it was said to stand elsewhere. */
    get state(): State {
        return this.#beyond.state;
    }

    /** Each thing to do about it, the most likely first: `todo`, and each given with `orTry`. */
    get remedies(): readonly Remedy[] {
        const { place, others } = this.#beyond;
        const first = Object.assign(new Remedy(this.todo), { place, said: this.#said?.todo });
        return [first, ...others];
    }

    /** What each step of the work it ended came to, or none where it ended no work of steps. */
    get steps(): readonly Step[] {
        return this.#beyond.steps;
    }

    /** Whether its document says that it has a detail which is not in it. */
    get marksDetail(): boolean {
        return this.#beyond.marking && this.detail !== undefined;
    }

    /** The problem, saying what `more` does beyond its explanation. */
    #saying(more: Partial<Beyond>): Problem {
        const made = this.#again(this.#beside());
        made.#beyond = { ...this.#beyond, ...more };
        return made;
    }

    /** The problem, carrying `beside`. Its detail is withheld already, and is not again. */
    #again(beside: Beside): Problem {
        const made = new Problem(this.code, this.what, this.means, this.todo, undefined, beside);
        return made.#keeping(this);
    }

    /** This problem, new made, with what `other` holds that no constructor takes. */
    #keeping(other: Problem): this {
        this.#members = other.#members;
        this.#said = other.#said;
        this.#detailSaid = other.#detailSaid;
        this.#beyond = other.#beyond;
        this.#title = other.#title;
        Object.assign(this, { detail: other.detail });
        return this;
    }

    /** How much it matters: its code's severity. */
    get severity(): Severity {
        return this.code.severity;
    }

    /** What a process that ends on it exits with: the number its code is declared with. */
    get exit(): number {
        return this.code.exit;
    }

    /** The HTTP status it is said with: the one its code is declared with. */
    get status(): number {
        return this.code.declaration.status;
    }

    /** The code and what happened, on one line, for a log. */
    override toString(): string {
        return this.message;
    }

    /**
     * The members every document has, those that are there where there is something to say, and what
     * its sentences say; that it has a detail where it is `marked`.
     */
    #own(marked: boolean): Document {
        const { declaration } = this.code;
        const { titleId } = declaration;
        const { state, place, others, steps } = this.#beyond;
        const said = this.#said;
        return {
            type: uri(declaration),
            title: this.title,
            status: declaration.status,
            detail: this.what,
            code: declaration.code,
            means: this.means,
            todo: this.todo,
            severity: this.severity,
            ...(state === 'actionable' ? {} : { state }),
            ...(this.retryAfter === undefined ? {} : { retry_after: this.retryAfter }),
            ...(place === undefined && others.length === 0
                ? {}
                : { remedies: this.remedies.map((remedy) => remedy.toJSON()) }),
            ...(steps.length === 0 ? {} : { steps: steps.map((step) => step.toJSON()) }),
            ...(marked ? { detail_withheld: true } : {}),
            ...(said === undefined
                ? {}
                : {
                      message: {
                          ...(titleId === undefined ? {} : { title: new Said(titleId).toJSON() }),
                          detail: said.what.toJSON(),
                          means: said.means.toJSON(),
                          todo: said.todo.toJSON(),
                      },
                  }),
        };
    }

    /**
     * The problem document, without the detail. A wait and a cause are in it only where there is
     * one: a member that is there with nothing in it reads as a wait of no time, or a cause that is
     * empty. An extension member is in it as the value its JSON reads as.
     */
    toJSON(): Document {
        return this.#document(this.marksDetail);
    }

    #document(marked: boolean): Document {
        return {
            ...this.#own(marked),
            ...(this.cause === undefined ? {} : { cause: this.cause.#document(false) }),
            ...Object.fromEntries(
                this.#members.map(([name, value]) => [name, JSON.parse(value) as unknown]),
            ),
        };
    }

    /**
     * The problem document as the text a surface answers with: its members in their order, its
     * cause a document of its own, each extension member after them as the text it was given as,
     * and the detail given with `withDetail` left out, as the Rust crate's `document` writes it;
     * `what` is the document's `detail`.
     *
     * An extension member's text is written as it is, and not as `JSON.stringify` writes the value
     * it reads as, which would write its numbers anew.
     */
    document(): string {
        return this.#text(this.marksDetail);
    }

    #text(marked: boolean): string {
        const own = JSON.stringify(this.#own(marked)).slice(0, -1);
        const cause = this.cause === undefined ? '' : `,"cause":${this.cause.#text(false)}`;
        const members = this.#members.map(([name, value]) => `,"${name}":${value}`);
        return `${own}${cause}${members.join('')}}`;
    }
}

/**
 * How an application writes a problem for whoever called it.
 *
 * A problem document (RFC 9457) is the form every client knows, and {@link RFC_9457} is it. An
 * application whose clients read another writes its own from what a {@link Problem} says of itself,
 * and hands it to {@link respond}. What it writes is read by whoever called, so it leaves out the
 * technical {@link Problem.detail}.
 */
export interface Wire {
    /** The media type of what it writes, as `Content-Type` names one. */
    readonly media: string;
    /** `problem` as a whole, its cause with it where the form has one. */
    document(problem: Problem): string;
}

/** The form of {@link Problem.document}: a problem document, as `application/problem+json`. */
export const RFC_9457: Wire = {
    media: PROBLEM,
    document: (problem: Problem): string => problem.document(),
};

/**
 * The answer a surface that serves requests gives for `problem`: its document in the form `wire`,
 * with its status, and the wait it carries as `Retry-After`.
 */
export function respond(problem: Problem, headers?: HeadersInit, wire: Wire = RFC_9457): Response {
    const answer = new Headers(headers);
    answer.set('content-type', wire.media);
    if (problem.retryAfter !== undefined) {
        answer.set('retry-after', String(problem.retryAfter));
    }
    return new Response(wire.document(problem), { status: problem.status, headers: answer });
}

/**
 * Turns a typed error into the problem its reader sees. The code is the caller's, because an
 * error arises in many projects and each has its own codes.
 */
export interface Explain {
    /** This error, explained, as the problem `code`. */
    explain(code: Code): Problem;
}

/** One problem, with how many times it happened. */
export class Repeated {
    /** The problem, as it was first reported. */
    readonly problem: Problem;
    /** How many times it happened. Always at least one. */
    readonly times: number;

    constructor(problem: Problem, times: number) {
        this.problem = problem;
        this.times = times;
    }

    /**
     * How the count is said, a message, so that it is put into the language the problem beside it is
     * read in; or nothing where there is nothing to say: once is just the problem, and "1 time"
     * reads as a mistake in whatever shows it.
     */
    timesSaid(): Message | undefined {
        return this.times > 1 ? messages.foldedTimes(this.times) : undefined;
    }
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
export function folded(problems: Iterable<Problem>): Repeated[] {
    const kept = new Map<string, { readonly problem: Problem; times: number }>();
    for (const problem of problems) {
        const {
            code,
            status,
            severity,
            exit,
            title,
            titleId,
            docs,
            docsId,
            means,
            index,
            retired,
        } = problem.code.declaration;
        const key = JSON.stringify([
            code,
            status,
            severity,
            exit,
            title,
            titleId,
            docs,
            docsId,
            means,
            index,
            retired,
            problem.what,
        ]);
        const already = kept.get(key);
        if (already === undefined) {
            kept.set(key, { problem, times: 1 });
        } else {
            already.times++;
        }
    }
    return Array.from(kept.values(), ({ problem, times }) => new Repeated(problem, times));
}
