// A set of files written onto a branch: each read, handed to the caller to say what it should hold,
// and those that change committed, each only where it is still as it was read.
//
// Each file is read through the REST API, one request a file, which answers its bytes whatever
// they are, with the revision a write names. The GraphQL query that reads many files at once
// answers text alone, and cuts a long one short, so what it answers cannot be compared with the
// bytes wanted.
//
// A file that changes is written at the revision it was read at, and one that was not there is made
// only where none is. So a file another wrote between the read and the commit is refused as a
// conflict, and never written over.

import {
    Change,
    type Committing,
    type File,
    type Flow,
    ForgeError,
    type HttpRequest,
    type HttpResponse,
    MOST_CHANGED,
    type ReadFile,
    type Repository,
    type Send,
    type Step,
} from '@nightworksio/lunarlight-forge';
import { reasonUnanswered } from '@nightworksio/lunarlight-forge/family/answer';
import { blank, segment } from '@nightworksio/lunarlight-forge/family/ask';
import { same } from '@nightworksio/lunarlight-forge/family/files';
import { KindedError, type Message, messageOf } from '@nightworksio/lunarlight-said';

import * as messages from './messages.ts';
import { run } from '@nightworksio/lunarlight-http';

/**
 * The most paths one set names: each is one request to read, and the most that change are this
 * many over {@link MOST_CHANGED} commits.
 */
export const MOST_WRITTEN = 1000;

/**
 * What the caller wants a file to hold: what it holds now, which leaves it be; these bytes, which
 * makes or replaces it, and leaves it be where it holds them already; or nothing, which removes
 * it, and leaves it be where it is not there.
 */
export type Wanted =
    | { readonly want: 'leave' }
    | { readonly want: 'hold'; readonly bytes: Uint8Array }
    | { readonly want: 'remove' };

/**
 * What a file should hold, told of its path and the bytes it holds, or nothing where it is not
 * there. What it throws stops the set before anything is written.
 */
export type Asked = (path: string, held: Uint8Array | undefined) => Wanted;

/**
 * Why a set of files was not written, or not all of it.
 *
 * Its `kind` is `wanted` where the caller's function threw for the file at `path`: every file is
 * read and asked of before any is written, so nothing was committed. Else it is the kind of the
 * `ForgeError` a read or a commit was refused with, and `commits` names the commits made before
 * it, which stay on the branch. A conflict names the file that differs where the forge says which,
 * as GitHub's compare of several files does, or the commit wrote one file alone. GitLab and
 * Forgejo refuse a commit of several files without saying which differed, and the conflict then
 * names none. What it came from is its `cause`.
 */
export class WriteError extends KindedError<string> {
    override readonly name = 'WriteError';

    /** `wanted`, or the kind of the refusal. */
    declare readonly kind: string;

    /** The file the error is of, where it is of one. */
    readonly path: string | undefined;

    /** The sha of each commit made before the error, in order. */
    readonly commits: readonly string[];

    /** @internal */
    constructor(
        kind: string,
        path: string | undefined,
        commits: readonly string[],
        cause: unknown,
    ) {
        const wanted = kind === 'wanted';
        const what = wanted ? messages.writeUntold(path ?? '') : refused(cause, commits);
        super(kind, what, { cause });
        this.path = path;
        this.commits = commits;
    }
}

/**
 * Why a write was refused, as the forge's refusal says it, and how many commits were made before
 * it. What is no `ForgeError` is what a caller's own client threw, so nothing answered.
 */
function refused(cause: unknown, commits: readonly string[]): Message {
    const why = cause instanceof ForgeError ? messageOf(cause) : reasonUnanswered();
    return messages.writeRefused(why, commits.length);
}

/** One file that changes: its path, and a change with its write added. */
interface Kept {
    readonly path: string;
    readonly onto: (change: Change) => Change;
}

/**
 * What the file read as `held` changes to where `wanted` is wanted of it, or nothing where it is
 * left be: made where it was not there, or replaced or removed at the revision it was read at.
 */
function changed(path: string, held: File | undefined, wanted: Wanted): Kept | undefined {
    if (wanted.want === 'leave') {
        return undefined;
    }
    if (held === undefined) {
        if (wanted.want === 'remove') {
            return undefined;
        }
        const { bytes } = wanted;
        return { path, onto: (change) => change.create(path, bytes) };
    }
    const revision = held.revision();
    if (wanted.want === 'remove') {
        return { path, onto: (change) => change.delete(path, revision) };
    }
    const { bytes } = wanted;
    return same(held.content(), bytes)
        ? undefined
        : { path, onto: (change) => change.update(path, bytes, revision) };
}

/**
 * The message of the commit of index `at` of `of` in all: the caller's alone where one commit
 * writes every file, and where several do, the caller's with which of them it is, counted from one.
 */
function numbered(message: string, at: number, of: number): string {
    return of <= 1 ? message : `${message} (${at + 1}/${of})`;
}

/** One file to read: its path, and the flow that reads it. */
interface Read {
    readonly path: string;
    readonly flow: ReadFile;
}

/**
 * The flow that writes a set of files onto a branch, committing only what changes and writing over
 * nothing.
 *
 * Each path is read, in the order given, and the caller's function is handed the path and the
 * bytes the file holds, or nothing where it is not there. It answers what is {@link Wanted} of it.
 * Every file is read and asked of before any is written.
 *
 * The files that change are committed {@link MOST_CHANGED} at a time, in the order given, and the
 * flow finds the sha of each commit, in order: none where nothing changed, and then nothing was
 * asked of the forge but the reads.
 *
 * Each is written at the revision it was read at, or made only where none is, as
 * `Repository.commitFiles` compares them: a file another changed meanwhile is refused as a
 * `conflict`. GitLab compares a revision apart from the commit it then makes.
 *
 * Where several commits are made they are not one step: those made before a refusal stay, and the
 * {@link WriteError} names them. A caller that calls again writes the rest, as what was written
 * reads as wanted already.
 */
export class Writing implements Flow<string[]> {
    readonly #repository: Repository;
    readonly #branch: string;
    readonly #message: string;
    readonly #reads: readonly Read[];
    readonly #first: Read;
    readonly #wanted: Asked;
    // The files that change and the commits made, each a list of its own from every start, so
    // what a flow found or failed with is not changed by its next run.
    #kept!: Kept[];
    #commits!: string[];
    // The file read and its index, while the files are read.
    #reading = 0;
    #read: Read;
    // The commit written and its index, once they are.
    #committing: readonly [number, Committing] | undefined;

    /**
     * @throws {ForgeError} as {@link writeFiles} does
     *
     * @internal
     */
    constructor(
        repository: Repository,
        branch: string,
        paths: readonly string[],
        message: string,
        wanted: Asked,
    ) {
        // A blank message is refused as a commit's is, before anything else is looked at.
        if (blank(message)) {
            throw new ForgeError('empty');
        }
        // A read takes any name a query holds, and a commit only one that is a segment of a
        // path: the branch is held to that before a file is read, so no set is read that could
        // not be written.
        segment(branch);
        if (paths.length > MOST_WRITTEN) {
            throw new ForgeError('too_many');
        }
        const named = new Set<string>();
        const reads: Read[] = [];
        for (const path of paths) {
            reads.push({ path, flow: repository.file(branch, path) });
            if (named.has(path)) {
                throw new ForgeError('too_many');
            }
            named.add(path);
        }
        const [first] = reads;
        if (first === undefined) {
            throw new ForgeError('empty');
        }
        this.#repository = repository;
        this.#branch = branch;
        this.#message = message;
        this.#reads = reads;
        this.#first = first;
        this.#read = first;
        this.#wanted = wanted;
    }

    start(): HttpRequest {
        this.#kept = [];
        this.#commits = [];
        this.#reading = 0;
        this.#read = this.#first;
        this.#committing = undefined;
        return this.#first.flow.start();
    }

    /**
     * @throws {WriteError} `wanted` where the caller's function throws, and as a read or a commit is
     *   refused, with the commits made before it
     */
    answer(response: HttpResponse): Step<string[]> {
        const committing = this.#committing;
        if (committing !== undefined) {
            return this.#committed(committing, response);
        }
        const at = this.#reading;
        const { path, flow } = this.#read;
        let step: Step<File | undefined>;
        try {
            step = flow.answer(response);
        } catch (error) {
            throw this.#refused(error);
        }
        if (step.act === 'send') {
            return step;
        }
        const held = step.found;
        let wanted: Wanted;
        try {
            wanted = this.#wanted(path, held?.content());
        } catch (error) {
            throw new WriteError('wanted', path, [], error);
        }
        const kept = changed(path, held, wanted);
        if (kept !== undefined) {
            this.#kept.push(kept);
        }
        const next = this.#reads[at + 1];
        if (next !== undefined) {
            this.#reading = at + 1;
            this.#read = next;
            return { act: 'send', request: next.flow.start() };
        }
        return this.#commit(0);
    }

    /**
     * What the flow finds, each request sent by `send`, as `run` of the http package finds it.
     * Where nothing answers a request, the {@link WriteError} names the commits made before it.
     */
    async run(send: Send): Promise<string[]> {
        try {
            return await run(this, send);
        } catch (error) {
            throw error instanceof WriteError ? error : this.#refused(error);
        }
    }

    /** A refusal, with the commits made before it. */
    #refused(error: unknown): WriteError {
        const [kind, path] =
            error instanceof ForgeError ? [error.kind, error.path] : ['unanswered', undefined];
        return new WriteError(kind, path, this.#commits, error);
    }

    /** The files of the commit of index `at`. */
    #chunk(at: number): readonly Kept[] {
        return this.#kept.slice(at * MOST_CHANGED, (at + 1) * MOST_CHANGED);
    }

    /** The step that writes the commit of index `at`, or the end, with every commit made, where none is left to write. */
    #commit(at: number): Step<string[]> {
        const of = Math.ceil(this.#kept.length / MOST_CHANGED);
        const change = this.#chunk(at).reduce(
            (written, kept) => kept.onto(written),
            Change.new(numbered(this.#message, at, of)),
        );
        if (change.isEmpty()) {
            return { act: 'done', found: this.#commits };
        }
        let flow: Committing;
        try {
            flow = this.#repository.commitFiles(this.#branch, change);
        } catch (error) {
            throw this.#refused(error);
        }
        this.#committing = [at, flow];
        return { act: 'send', request: flow.start() };
    }

    /** The step after `response` to a request of the commit `committing`. */
    #committed([at, flow]: readonly [number, Committing], response: HttpResponse): Step<string[]> {
        let step: ReturnType<Committing['answer']>;
        try {
            step = flow.answer(response);
        } catch (error) {
            throw this.#refused(this.#named(at, error));
        }
        if (step.act === 'send') {
            return step;
        }
        this.#commits.push(step.found.commit());
        return this.#commit(at + 1);
    }

    /**
     * `error`, a commit's, naming the file it wrote where it is a conflict of the commit of index
     * `at` and the commit wrote one file alone: the file the forge names of such a commit, where
     * it names one.
     */
    #named(at: number, error: unknown): unknown {
        const [only, more] = this.#chunk(at);
        if (
            error instanceof ForgeError &&
            error.kind === 'conflict' &&
            only !== undefined &&
            more === undefined
        ) {
            return new ForgeError('conflict', {
                status: error.status,
                answered: error.answered,
                path: only.path,
            });
        }
        return error;
    }
}

/**
 * The flow that writes the files at `paths` onto `branch` of `repository`: each is read, `wanted`
 * is asked what it should hold, and those that change are committed with `message`, each only
 * where it is still as it was read. It finds the sha of each commit made, in order.
 *
 * Where the files that change are more than {@link MOST_CHANGED}, each commit's message is
 * `message` with which of them it is after it, as `(2/3)`.
 *
 * @throws {ForgeError} `empty` where `paths` is empty or `message` is blank; `too_many` where
 *   `paths` holds more than {@link MOST_WRITTEN} or one twice; `bad_name` where `branch` is empty,
 *   `.` or `..`, or longer than is read; and `bad_path` where a path is not a file's
 */
export function writeFiles(
    repository: Repository,
    branch: string,
    paths: readonly string[],
    message: string,
    wanted: Asked,
): Writing {
    return new Writing(repository, branch, paths, message, wanted);
}
