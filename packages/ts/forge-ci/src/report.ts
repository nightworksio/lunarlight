// What a check came to, written on a commit: a status on every forge, and on GitHub a check run
// with its annotations, which put what it found on the lines of the change under review.
//
// A check run is an app's: GitHub takes one only from a GitHub App's installation token that has
// the `checks: write` permission, and answers any other token with `403`. A token that may only set
// statuses reports through `setStatus`.

import {
    Check,
    type CheckState,
    type Flow,
    type Forge,
    ForgeError,
    type HttpRequest,
    type HttpResponse,
    type Kind,
    MOST_NAME,
    type Repository,
    type Send,
    type Step,
} from '@nightworksio/lunarlight-forge';
import { checked, reasonUnanswered, saidIn } from '@nightworksio/lunarlight-forge/family/answer';
import {
    type Sent,
    type SentMembers,
    blank,
    githubAlone,
    numbered,
    patch,
    segment,
    send,
} from '@nightworksio/lunarlight-forge/family/ask';
import { checkedPath, utf8 } from '@nightworksio/lunarlight-forge/family/files';
import {
    given,
    maybeText,
    members,
    number,
    root,
    text,
} from '@nightworksio/lunarlight-forge/family/read';
import { KindedError, messageOf } from '@nightworksio/lunarlight-said';
import { run } from '@nightworksio/lunarlight-http';

import * as messages from './messages.ts';
import { CommitStatus } from './runs.ts';

/**
 * The most annotations one request carries: GitHub's Checks API takes no more, and appends those of
 * each later request to the run's.
 */
export const MOST_ANNOTATIONS = 50;

/**
 * The most bytes of a check run's summary. GitHub documents 65535 characters, and a text of no more
 * bytes than that has no more characters, however GitHub counts them.
 */
export const MOST_CHECK_SUMMARY = 65_535;

/** The most bytes of a check run's text, its details, which GitHub documents as the summary's. */
export const MOST_CHECK_TEXT = 65_535;

/**
 * The most bytes of an annotation's message. GitHub documents 64 KB, which is at least this many
 * bytes whichever thousand it counts by.
 */
export const MOST_ANNOTATION_MESSAGE = 64_000;

/** The most bytes of an annotation's raw details, which GitHub documents as the message's. */
export const MOST_ANNOTATION_DETAILS = 64_000;

/** The most bytes of an annotation's title. GitHub documents 255 characters. */
export const MOST_ANNOTATION_TITLE = 255;

/**
 * The most bytes of a status's description, and of the address of its page, that GitLab takes: it
 * documents 255 characters of each, and a text of no more bytes than that has no more characters.
 */
export const MOST_GITLAB_STATUS_TEXT = 255;

/** The last line or column an annotation names: the largest the Rust crate's 32 bits hold. */
const MOST_LINE = 4_294_967_295;

/**
 * Where a check stands, as a caller reports it: one set of states for every forge, each written as
 * the forge names it. A forge that has no word for a state is not sent another in its place.
 */
export type StatusState = 'pending' | 'running' | 'passed' | 'failed' | 'errored' | 'cancelled';

/** Every state a caller reports, in the order the Rust crate's `StatusState::ALL` holds them. */
export const STATUS_STATES: readonly StatusState[] = [
    'pending',
    'running',
    'passed',
    'failed',
    'errored',
    'cancelled',
];

/** What a check run that is done came to, as GitHub names each. */
export type Conclusion =
    'success' | 'failure' | 'neutral' | 'cancelled' | 'skipped' | 'timed_out' | 'action_required';

/** Every conclusion, in the order the Rust crate's `Conclusion::ALL` holds them. */
export const CONCLUSIONS: readonly Conclusion[] = [
    'success',
    'failure',
    'neutral',
    'cancelled',
    'skipped',
    'timed_out',
    'action_required',
];

/** How loud an annotation is, as GitHub names each level. */
export type AnnotationLevel = 'notice' | 'warning' | 'failure';

/** Every level, in the order the Rust crate's `AnnotationLevel::ALL` holds them. */
export const ANNOTATION_LEVELS: readonly AnnotationLevel[] = ['notice', 'warning', 'failure'];

/**
 * How far a check run is: waiting, GitHub's `queued`; running, its `in_progress`; or done, its
 * `completed`, with what it came to, as GitHub refuses a run that is done and does not say.
 */
export type Progress = 'queued' | 'in_progress' | { readonly completed: Conclusion };

/** The words GitHub and Forgejo have for a state. */
const HUB_SAYS: Readonly<Partial<Record<StatusState, string>>> = {
    pending: 'pending',
    passed: 'success',
    failed: 'failure',
    errored: 'error',
};

/** The words GitLab has for a state. */
const LAB_SAYS: Readonly<Partial<Record<StatusState, string>>> = {
    pending: 'pending',
    running: 'running',
    passed: 'success',
    failed: 'failed',
    cancelled: 'canceled',
};

/**
 * The word `forge` has for `state`, where it has one: GitHub and Forgejo have none for a check that
 * is running or was cancelled, and GitLab none for one that could not be run to its end.
 */
export function statusSaidOn(state: StatusState, forge: Forge): string | undefined {
    return (forge === 'gitlab' ? LAB_SAYS : HUB_SAYS)[state];
}

/**
 * The most bytes of a status's description, and of the address of its page, that are sent to
 * `forge`: {@link MOST_GITLAB_STATUS_TEXT} on GitLab, which documents its limit, and `MOST_NAME` on
 * GitHub and Forgejo, which document none.
 */
export function mostStatusText(forge: Forge): number {
    return forge === 'gitlab' ? MOST_GITLAB_STATUS_TEXT : MOST_NAME;
}

/**
 * `sent`, where it is no longer than `most` bytes.
 *
 * @throws {ForgeError} `too_long` where it is longer
 */
function within(sent: string, most: number): string {
    if (utf8(sent).length > most) {
        throw new ForgeError('too_long');
    }
    return sent;
}

/**
 * `sent`, where it says something in no more than `most` bytes.
 *
 * @throws {ForgeError} `empty` where it is blank, and `too_long` where it is longer
 */
function told(sent: string, most: number): string {
    if (blank(sent)) {
        throw new ForgeError('empty');
    }
    return within(sent, most);
}

/** The schemes of a page a forge links a check to. */
const WEB: readonly string[] = ['https://', 'http://'];

/**
 * `url`, the address of a page, where a forge links to it: an `https` or an `http` URL of no more
 * than `most` bytes. No forge links a check to another scheme's, and one that is handed it refuses
 * the whole write.
 *
 * @throws {ForgeError} `bad_url` where it is of another scheme or names nothing after it, and
 *   `too_long` where it is longer
 */
function page(url: string, most: number): string {
    if (!WEB.some((scheme) => url.startsWith(scheme) && url.length > scheme.length)) {
        throw new ForgeError('bad_url');
    }
    return within(url, most);
}

/**
 * The body of `response` to a write that reports on a commit, where the forge took it. A `404` is
 * what the write names not there, the repository, the commit or the check run, or not shown to the
 * token, as each forge answers both alike.
 *
 * @throws {ForgeError} `missing` as above, with what the forge said of it, and as the core's
 *   `checked` refuses an answer otherwise
 */
function reported(forge: Forge, response: HttpResponse): string {
    if (response.status === 404) {
        throw new ForgeError('missing', {
            status: response.status,
            answered: saidIn(response),
        });
    }
    return checked(forge, response);
}

/**
 * The flow that writes what a check came to, a status or a check run, and reads what the forge made
 * of it.
 *
 * Its request is not said to be repeatable: sent twice, it sets two statuses or makes two check
 * runs.
 */
export class Reporting<T> implements Flow<T> {
    readonly #request: HttpRequest;
    readonly #read: (response: HttpResponse) => T;

    /**
     * The flow that sends `request` and reads what the forge made by `read`, which takes the whole
     * answer and refuses one the forge did not take the write with, as `reported` does.
     *
     * @internal
     */
    constructor(request: HttpRequest, read: (response: HttpResponse) => T) {
        this.#request = request;
        this.#read = read;
    }

    start(): HttpRequest {
        return this.#request;
    }

    /**
     * @throws {ForgeError} `missing` where the forge answers `404`: the repository or the commit is
     *   not there, or the token may not see it; `forbidden` where the token may not write it, as a
     *   token without the `checks: write` permission may not make a check run; `rate_limited` where
     *   the forge's rate limit was reached; `answered` for any other refusal, such as the `422` of
     *   a commit that is not in the repository, each with what the forge said; and where the answer
     *   is too long or not what was made, as every answer is refused
     */
    answer(response: HttpResponse): Step<T> {
        return { act: 'done', found: this.#read(response) };
    }

    /** What the flow finds, each request sent by `send`, as `run` of the http package finds it. */
    run(send: Send): Promise<T> {
        return run(this, send);
    }
}

/**
 * A status to set on a commit: where the check stands, and what it is of, what it says and where
 * its page is, each where the caller says.
 */
export interface NewStatus {
    /** Where the check stands. */
    readonly state: StatusState;
    /**
     * The check it is of: GitHub's and Forgejo's context, GitLab's name, each forge's own
     * `default` where it is left out. A status set again with the same name replaces the one before
     * it as the latest of that name, and a branch requires a check by it.
     */
    readonly context?: string | undefined;
    /** What it says of itself, a line a person reads beside its name. */
    readonly description?: string | undefined;
    /** The page its details are at. */
    readonly targetUrl?: string | undefined;
}

/**
 * The flow that sets `status` on the commit `sha` of `repository` and reads the status the forge
 * made of it: GitHub's and Forgejo's commit status, and on GitLab the status of an external job of
 * the commit's pipeline, which GitLab makes a pipeline for where the commit has none.
 *
 * Any token that may write to the repository sets one: on GitHub one with the `statuses: write`
 * permission or the `repo:status` scope, which a token that may not make a check run can still
 * have; on GitLab one of the `api` scope and the Developer role; on Forgejo one of the
 * `write:repository` scope. GitHub keeps at most a thousand statuses of one context on a commit,
 * and refuses the next.
 *
 * GitLab moves a status from one state to the next as its jobs move: it refuses one set back from
 * done to `pending`, and answers `409` where another write to the same commit is under way, which
 * a caller tries again.
 *
 * @throws {ForgeError} `bad_name` where `sha` is empty, `.` or `..`, or longer than is read;
 *   `unsupported` where the forge has no word for the state, as {@link statusSaidOn} says; `empty`
 *   where the context is blank; `bad_url` where the page is no `https` or `http` URL; and
 *   `too_long` where the context is longer than `MOST_NAME`, or the description or the page's
 *   address longer than {@link mostStatusText} says of the forge
 */
export function setStatus(
    repository: Repository,
    sha: string,
    status: NewStatus,
): Reporting<CommitStatus> {
    const forge = repository.forge();
    const named = segment(sha);
    const state = statusSaidOn(status.state, forge);
    if (state === undefined) {
        throw new ForgeError('unsupported');
    }
    const most = mostStatusText(forge);
    const sent: Record<string, Sent> = { state };
    if (status.context !== undefined) {
        sent[forge === 'gitlab' ? 'name' : 'context'] = told(status.context, MOST_NAME);
    }
    if (status.description !== undefined) {
        sent['description'] = within(status.description, most);
    }
    if (status.targetUrl !== undefined) {
        sent['target_url'] = page(status.targetUrl, most);
    }
    const request = send(repository, `/statuses/${named}`, sent);
    return new Reporting(request, (response) =>
        CommitStatus.read(forge, members(root(reported(forge, response)))),
    );
}

/**
 * What a check run found on some lines of a file, which GitHub shows on those lines of the change
 * under review. A caller turns a finding of its own into one by its path, its line, a level and a
 * message.
 */
export interface Annotation {
    /** The file, written from the repository's root, as GitHub places an annotation by no other. */
    readonly path: string;
    /** The line it is on, or starts on, counted from one. */
    readonly line: number;
    /** The last line it is on, where it is on more than one. */
    readonly through?: number | undefined;
    /**
     * The columns it starts and ends on, each counted from one. GitHub takes columns of an
     * annotation on one line alone.
     */
    readonly columns?: readonly [number, number] | undefined;
    /** How loud it is. */
    readonly level: AnnotationLevel;
    /** What it says. */
    readonly message: string;
    /** Its title. */
    readonly title?: string | undefined;
    /** Details beside it, shown as they are written: a tool's own output. */
    readonly rawDetails?: string | undefined;
}

/**
 * What a check run shows on its page: a title, a summary in Markdown, and any longer text below
 * it, in Markdown too.
 */
export interface CheckOutput {
    /** Its title. */
    readonly title: string;
    /** Its summary, Markdown. */
    readonly summary: string;
    /** The text below its summary, Markdown. */
    readonly text?: string | undefined;
}

/** What a check run is made with or changed to, but for its commit and its annotations. */
interface Parts {
    readonly name?: string | undefined;
    readonly progress?: Progress | undefined;
    readonly output?: CheckOutput | undefined;
    readonly detailsUrl?: string | undefined;
    readonly externalId?: string | undefined;
}

/** A check run to make on a commit. */
export interface NewCheckRun {
    /** Its name, which a branch requires a check by. */
    readonly name: string;
    /** The commit it is on. */
    readonly headSha: string;
    /** How far it is: queued where it is left out. */
    readonly progress?: Progress | undefined;
    /** What it shows on its page. */
    readonly output?: CheckOutput | undefined;
    /** The page its details are at, in place of the app's own page. */
    readonly detailsUrl?: string | undefined;
    /** What the system that reports it knows it as. */
    readonly externalId?: string | undefined;
}

/**
 * What a check run is changed to: each part the caller names, every other left as it is, and the
 * annotations added to those it has.
 */
export interface CheckRunEdit {
    /** Its name. */
    readonly name?: string | undefined;
    /** How far it is. */
    readonly progress?: Progress | undefined;
    /**
     * What it shows on its page. Annotations are part of an output, so a change that adds any names
     * one.
     */
    readonly output?: CheckOutput | undefined;
    /** The page its details are at. */
    readonly detailsUrl?: string | undefined;
    /** What the system that reports it knows it as. */
    readonly externalId?: string | undefined;
    /** The annotations it adds, in their order. */
    readonly annotations?: readonly Annotation[] | undefined;
}

/**
 * That `from` and `to`, two lines or two columns, are whole numbers counted from one, the second no
 * less than the first and no more than the Rust crate's 32 bits hold.
 *
 * @throws {ForgeError} `bad_name` where they are not
 */
function spanned(from: number, to: number): void {
    const whole = Number.isInteger(from) && Number.isInteger(to);
    if (!whole || from < 1 || to < from || to > MOST_LINE) {
        throw new ForgeError('bad_name');
    }
}

/**
 * `note` as GitHub's API takes it.
 *
 * @throws {ForgeError} as {@link updateCheckRun} says of an annotation
 */
function noteOf(note: Annotation): SentMembers {
    const path = checkedPath(note.path);
    const end = note.through ?? note.line;
    spanned(note.line, end);
    const sent: Record<string, Sent> = { path, start_line: note.line, end_line: end };
    if (note.columns !== undefined) {
        if (end !== note.line) {
            throw new ForgeError('unsupported');
        }
        const [from, to] = note.columns;
        spanned(from, to);
        sent['start_column'] = from;
        sent['end_column'] = to;
    }
    sent['annotation_level'] = note.level;
    sent['message'] = told(note.message, MOST_ANNOTATION_MESSAGE);
    if (note.title !== undefined) {
        sent['title'] = within(note.title, MOST_ANNOTATION_TITLE);
    }
    if (note.rawDetails !== undefined) {
        sent['raw_details'] = within(note.rawDetails, MOST_ANNOTATION_DETAILS);
    }
    return sent;
}

/**
 * `output` as GitHub's API takes it, with no annotation.
 *
 * @throws {ForgeError} `empty` where the title or the summary is blank, and `too_long` where the
 *   title is longer than `MOST_NAME`, the summary than {@link MOST_CHECK_SUMMARY} or the text than
 *   {@link MOST_CHECK_TEXT}
 */
function outputOf(output: CheckOutput): Record<string, Sent> {
    const sent: Record<string, Sent> = {
        title: told(output.title, MOST_NAME),
        summary: told(output.summary, MOST_CHECK_SUMMARY),
    };
    if (output.text !== undefined) {
        sent['text'] = within(output.text, MOST_CHECK_TEXT);
    }
    return sent;
}

/**
 * Every member of `parts` but the output, as GitHub's API takes them.
 *
 * @throws {ForgeError} `empty` where the name is blank, `bad_url` where the page is no `https` or
 *   `http` URL, and `too_long` where the name, the page's address or the id is longer than
 *   `MOST_NAME`
 */
function membersOf(parts: Parts): Record<string, Sent> {
    const sent: Record<string, Sent> = {};
    if (parts.name !== undefined) {
        sent['name'] = told(parts.name, MOST_NAME);
    }
    if (typeof parts.progress === 'string') {
        sent['status'] = parts.progress;
    } else if (parts.progress !== undefined) {
        sent['status'] = 'completed';
        sent['conclusion'] = parts.progress.completed;
    }
    if (parts.detailsUrl !== undefined) {
        sent['details_url'] = page(parts.detailsUrl, MOST_NAME);
    }
    if (parts.externalId !== undefined) {
        sent['external_id'] = within(parts.externalId, MOST_NAME);
    }
    return sent;
}

/** What a check run answered holds. */
interface RunFields {
    readonly id: number;
    readonly name: string;
    readonly headSha: string;
    readonly state: CheckState;
    readonly said: string;
    readonly url: string | undefined;
    readonly detailsUrl: string | undefined;
    readonly externalId: string | undefined;
}

/** A check run, as GitHub answers one made or changed. */
export class CheckRun {
    readonly #of: RunFields;

    private constructor(fields: RunFields) {
        this.#of = fields;
    }

    /**
     * The check run GitHub answered with as `body`.
     *
     * @throws {ForgeError} `malformed` where it is none
     *
     * @internal
     */
    static read(body: string): CheckRun {
        const found = members(root(body));
        const status = text(found, 'status');
        const conclusion = maybeText(found, 'conclusion');
        return new CheckRun({
            id: number(found, 'id'),
            name: text(found, 'name'),
            headSha: text(found, 'head_sha'),
            state: Check.stateOfRun(status, conclusion),
            said: conclusion ?? status,
            url: maybeText(found, 'html_url'),
            detailsUrl: given(maybeText(found, 'details_url')),
            externalId: given(maybeText(found, 'external_id')),
        });
    }

    /** Its id, which a change of it names. */
    id(): number {
        return this.#of.id;
    }

    /** Its name. */
    name(): string {
        return this.#of.name;
    }

    /** The commit it is on. */
    headSha(): string {
        return this.#of.headSha;
    }

    /** Where it stands, as a check run listed is read. */
    state(): CheckState {
        return this.#of.state;
    }

    /**
     * GitHub's own word for where it stands, which {@link CheckRun.state} reads: its conclusion, or
     * its status before it has one.
     */
    said(): string {
        return this.#of.said;
    }

    /** Its page on GitHub, where the answer names it. */
    url(): string | undefined {
        return this.#of.url;
    }

    /** The page its details are at, where it names one. */
    detailsUrl(): string | undefined {
        return this.#of.detailsUrl;
    }

    /** What the system that reports it knows it as, where it says. */
    externalId(): string | undefined {
        return this.#of.externalId;
    }
}

/**
 * The flow that makes the check run `made` on its commit in `repository` and reads it as GitHub
 * made it, with the id a change of it names.
 *
 * The token is a GitHub App's installation token with the `checks: write` permission: GitHub takes
 * a check run from no other, and answers `403` to one without it. A token that may only set
 * statuses reports through {@link setStatus}.
 *
 * @throws {ForgeError} `unsupported` on GitLab and Forgejo, which have no check runs; `bad_name`
 *   where the commit is empty, `.` or `..`, or longer than is read; `empty` where the name, or an
 *   output's title or summary, is blank; `bad_url` where the page of its details is no `https` or
 *   `http` URL; and `too_long` where the name, the page's address, the id or the output's title is
 *   longer than `MOST_NAME`, its summary than {@link MOST_CHECK_SUMMARY} or its text than
 *   {@link MOST_CHECK_TEXT}
 */
export function createCheckRun(repository: Repository, made: NewCheckRun): Reporting<CheckRun> {
    const forge = repository.forge();
    githubAlone(forge);
    segment(made.headSha);
    const sent = membersOf(made);
    sent['head_sha'] = made.headSha;
    if (made.output !== undefined) {
        sent['output'] = outputOf(made.output);
    }
    const request = send(repository, '/check-runs', sent);
    return new Reporting(request, (response) => CheckRun.read(reported(forge, response)));
}

/**
 * Why a check run was not changed, or not all of it, and how many of its annotations GitHub had
 * taken by then. Its `cause` is the refusal, a `ForgeError`.
 */
export class AnnotateError extends KindedError<Kind> {
    override readonly name = 'AnnotateError';

    /** The kind of the refusal, as a `ForgeError` names it, or `unanswered` where it is none. */
    declare readonly kind: Kind;

    /**
     * How many annotations the requests answered before it carried, the first of the change's:
     * GitHub has those, and a caller that tries again sends the ones after them.
     */
    readonly sent: number;

    /**
     * The error of a change that `cause` stopped after `sent` annotations: a caller whose client
     * failed to send a request makes one of what its client threw and {@link Annotating.sent}.
     */
    constructor(cause: unknown, sent: number) {
        const refusal = cause instanceof ForgeError ? cause : undefined;
        const why = refusal === undefined ? reasonUnanswered() : messageOf(refusal);
        super(refusal?.kind ?? 'unanswered', messages.annotatedRefused(why, sent), { cause });
        this.sent = sent;
    }
}

/**
 * The flow that changes a check run and adds its annotations, {@link MOST_ANNOTATIONS} to a
 * request, in their order, and finds the run as GitHub answers it last.
 *
 * Every request carries the output, as GitHub takes annotations as part of one. The last carries
 * every other part of the change as well, so a run is named, moved on or concluded only once every
 * annotation before the last request's is there: a change that fails part way leaves the run as far
 * as it was, with the annotations sent so far, which the {@link AnnotateError} counts.
 *
 * No request is said to be repeatable: GitHub appends the annotations of each, so one sent twice
 * adds its annotations twice.
 */
export class Annotating implements Flow<CheckRun> {
    readonly #repository: Repository;
    readonly #tail: string;
    readonly #members: SentMembers;
    readonly #output: SentMembers | undefined;
    readonly #batches: readonly (readonly SentMembers[])[];
    #at = 0;

    /**
     * The flow that patches `tail` below `repository` with `output` and each of `batches` in turn,
     * and with `members` in the last.
     *
     * @internal
     */
    constructor(
        repository: Repository,
        tail: string,
        members: SentMembers,
        output: SentMembers | undefined,
        batches: readonly (readonly SentMembers[])[],
    ) {
        this.#repository = repository;
        this.#tail = tail;
        this.#members = members;
        this.#output = output;
        this.#batches = batches;
    }

    /** How many annotations the requests answered so far carried. */
    sent(): number {
        const answered = this.#batches.slice(0, this.#at);
        return answered.reduce((count, batch) => count + batch.length, 0);
    }

    /** The request that carries the batch the flow is at. */
    #request(): HttpRequest {
        const last = this.#at + 1 >= this.#batches.length;
        const sent: Record<string, Sent> = last ? { ...this.#members } : {};
        if (this.#output !== undefined) {
            const batch = this.#batches[this.#at];
            sent['output'] =
                batch === undefined ? this.#output : { ...this.#output, annotations: batch };
        }
        return patch(this.#repository, this.#tail, sent);
    }

    start(): HttpRequest {
        this.#at = 0;
        return this.#request();
    }

    /**
     * @throws {AnnotateError} holding why and counting the annotations sent before it: `missing`
     *   where GitHub answers `404`, the repository or the run not there, or not shown to the token;
     *   `forbidden` where the token may not write checks; `rate_limited` where the rate limit was
     *   reached; `answered` for any other refusal, such as the `422` of an annotation GitHub does
     *   not take; and `too_long` or `malformed` where an answer is too long, or the last is not a
     *   check run, the annotations of its request counted, as GitHub took them
     */
    answer(response: HttpResponse): Step<CheckRun> {
        // GitHub took the annotations of a request it answered a success to, whatever became of
        // the answer's body.
        const taken = response.status >= 200 && response.status < 300;
        let body: string;
        try {
            body = reported(this.#repository.forge(), response);
        } catch (error) {
            this.#at += taken ? 1 : 0;
            throw new AnnotateError(error, this.sent());
        }
        this.#at += 1;
        if (this.#at < this.#batches.length) {
            return { act: 'send', request: this.#request() };
        }
        try {
            return { act: 'done', found: CheckRun.read(body) };
        } catch (error) {
            throw new AnnotateError(error, this.sent());
        }
    }

    /** What the flow finds, each request sent by `send`, as `run` of the http package finds it. */
    run(send: Send): Promise<CheckRun> {
        return run(this, send);
    }
}

/**
 * The flow that changes the check run `id` of `repository` as `edit` says and adds its
 * annotations, {@link MOST_ANNOTATIONS} to a request, as {@link Annotating} sends them.
 *
 * The token is the app's that made the run, with the `checks: write` permission, as
 * {@link createCheckRun} says.
 *
 * @throws {ForgeError} `unsupported` on GitLab and Forgejo, and where an annotation names columns
 *   over more than one line, which GitHub does not take; `bad_name` where `id` is no whole number
 *   of none or more up to `MOST_NUMBER`, or an annotation's line or column is none or no whole
 *   number, or ends before it starts; `bad_path` where an annotation's path is not a file's;
 *   `empty` where the change names nothing, adds annotations with no output, or a name, a title, a
 *   summary or a message is blank; `bad_url` where the page of its details is no `https` or `http`
 *   URL; and `too_long` as {@link createCheckRun} says, or where an annotation's message is longer
 *   than {@link MOST_ANNOTATION_MESSAGE}, its title than {@link MOST_ANNOTATION_TITLE} or its
 *   details than {@link MOST_ANNOTATION_DETAILS}
 */
export function updateCheckRun(repository: Repository, id: number, edit: CheckRunEdit): Annotating {
    githubAlone(repository.forge());
    const named = numbered(id);
    const sent = membersOf(edit);
    const output = edit.output === undefined ? undefined : outputOf(edit.output);
    const notes = (edit.annotations ?? []).map(noteOf);
    const bare = Object.keys(sent).length === 0 || notes.length > 0;
    if (output === undefined && bare) {
        throw new ForgeError('empty');
    }
    const batches: SentMembers[][] = [];
    for (let at = 0; at < notes.length; at += MOST_ANNOTATIONS) {
        batches.push(notes.slice(at, at + MOST_ANNOTATIONS));
    }
    return new Annotating(repository, `/check-runs/${named}`, sent, output, batches);
}
