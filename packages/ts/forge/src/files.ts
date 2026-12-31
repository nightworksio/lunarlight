// Files on a branch: one read with what a write names to replace it and the `ETag` it was answered
// with, and a change of one file or several written as one commit, each file compared with what it
// expects.

import { longerThan, utf8 } from '@nightworksio/lunarlight-bytes';
import { base64, fromBase64 } from '@nightworksio/lunarlight-encoding';
import type { Node } from '@nightworksio/lunarlight-json';
import {
    type Flow,
    type HttpRequest,
    type HttpResponse,
    type Send,
    type Step,
    Validators,
    isSegmentValue,
    percentEncode,
    replacing,
    run,
} from '@nightworksio/lunarlight-http';
import { Secret, SecretText } from '@nightworksio/lunarlight-secret';

import type { Repository } from './repository.ts';
import { checked, checkedBody, written } from './answer.ts';
import { get as getOf, send as posted } from './below.ts';
import { type Members, type Sent, bodyOf } from './body.ts';
import { type Author, type Signed, signedOnto } from './author.ts';
import { HEADS } from './branch.ts';
import { ForgeError } from './error.ts';
import type { Forge } from './forge.ts';
import { moveFrom, moveSettled, moveUnsaid, readStanding, standing } from './moving.ts';
import { MOST_NAME, blank, escaped, queried, segment } from './names.ts';
import {
    lastIn,
    malformed,
    maybeText,
    members,
    needed,
    number,
    root,
    text,
    textIn,
} from './read.ts';

/** The most bytes of a file's path read: as long a path as git and the file systems it checks out to take. */
export const MOST_FILE_PATH = 4096;

/**
 * The most files one change writes. Each is a request of its own on GitHub, which takes several
 * only through its Git data API, so a change stays one a person would review.
 */
export const MOST_CHANGED = 100;

/**
 * GitHub's media type of a blob's bytes as they are, which it answers where its JSON answer holds
 * none of them.
 *
 * @internal
 */
export const GITHUB_RAW = 'application/vnd.github.raw+json';

/**
 * What GitLab names the default branch by, where a read must name a reference and the caller names
 * none.
 *
 * @internal
 */
export const HEAD = 'HEAD';

/** The mode of a plain file, which a file GitHub's Git data API writes is. */
const PLAIN = '100644';

/**
 * What a write names to replace or remove a file, as its forge compares it: the file's blob sha on
 * GitHub and Forgejo; on GitLab the last commit that changed it, which GitLab's writes compare in
 * place of a blob sha.
 */
export class Revision {
    readonly #text: string;

    /** The revision `text`, as a {@link File} read gave it or a caller kept it. */
    constructor(text: string) {
        this.#text = text;
    }

    /** Its text. */
    asStr(): string {
        return this.#text;
    }
}

/**
 * A file on a branch, as the forge holds it.
 *
 * Its JSON shows its content by its length alone: a file may hold anything, a credential among it.
 */
export class File {
    readonly #path: string;
    readonly #sha: string;
    readonly #revision: Revision;
    readonly #content: Uint8Array;
    readonly #etag: string | undefined;

    /** @internal */
    constructor(path: string, sha: string, revision: Revision, content: Uint8Array, etag?: string) {
        this.#path = path;
        this.#sha = sha;
        this.#revision = revision;
        this.#content = content;
        this.#etag = etag;
    }

    /** Its path, from the repository's root. */
    path(): string {
        return this.#path;
    }

    /** The sha of its blob, the hash of its content. */
    sha(): string {
        return this.#sha;
    }

    /** What a write names to replace or remove it. */
    revision(): Revision {
        return this.#revision;
    }

    /** Its bytes, a copy: what a caller changes in it is not the file's. */
    content(): Uint8Array {
        return this.#content.slice();
    }

    /**
     * The `ETag` the forge answered it with, where it answered one a request can carry back: a caller
     * that reads the file again by its bytes alone asks a read of them conditional on it.
     */
    etag(): string | undefined {
        return this.#etag;
    }

    /** Its path, its sha, its revision, its content by its length alone, and its `ETag`. */
    toJSON(): {
        path: string;
        sha: string;
        revision: string;
        content: string;
        etag: string | undefined;
    } {
        return {
            path: this.#path,
            sha: this.#sha,
            revision: this.#revision.asStr(),
            content: `${String(this.#content.length)} bytes`,
            etag: this.#etag,
        };
    }
}

/** The forges' word for what a change does to a file. */
type Word = 'create' | 'update' | 'delete';

/**
 * One file a change writes: what is done to it, its path, its content and the revision it expects.
 *
 * @internal
 */
export interface Changed {
    readonly word: Word;
    readonly path: string;
    readonly content: Uint8Array | undefined;
    readonly revision: Revision | undefined;
}

/**
 * Files written on a branch as one commit, with its message: each made, replaced or removed only
 * where the branch holds what it expects.
 *
 * Its JSON shows each file's content by its length alone.
 */
export class Change {
    readonly #message: string;
    readonly #files: readonly Changed[];
    readonly #signed: Signed;

    private constructor(message: string, files: readonly Changed[], signed: Signed) {
        this.#message = message;
        this.#files = files;
        this.#signed = signed;
    }

    /** A change of no files yet, to be committed with `message`. */
    static new(message: string): Change {
        return new Change(message, [], {});
    }

    /**
     * The same change, its commit saying `author` wrote it, in place of the token's account: on
     * GitHub's REST API, GitLab's and Forgejo's.
     */
    by(author: Author): Change {
        return new Change(this.#message, this.#files, { ...this.#signed, author });
    }

    /**
     * The same change, its commit saying `committer` committed it, in place of the token's account:
     * on GitHub's REST API and Forgejo's.
     */
    committedBy(committer: Author): Change {
        return new Change(this.#message, this.#files, { ...this.#signed, committer });
    }

    /** Who its commit says wrote it, where it names anyone. */
    author(): Author | undefined {
        return this.#signed.author;
    }

    /** Who its commit says committed it, where it names anyone. */
    committer(): Author | undefined {
        return this.#signed.committer;
    }

    /**
     * Whom its commit names.
     *
     * @internal
     */
    signed(): Signed {
        return this.#signed;
    }

    /** The same change, making a file at `path` that holds `content`, where no file is. */
    create(path: string, content: Uint8Array | string): Change {
        return this.#with({ word: 'create', path, content: bytesOf(content), revision: undefined });
    }

    /** The same change, replacing the file at `path` with `content`, where it is still at `revision`. */
    update(path: string, content: Uint8Array | string, revision: Revision): Change {
        return this.#with({ word: 'update', path, content: bytesOf(content), revision });
    }

    /** The same change, removing the file at `path`, where it is still at `revision`. */
    delete(path: string, revision: Revision): Change {
        return this.#with({ word: 'delete', path, content: undefined, revision });
    }

    /** Its message. */
    message(): string {
        return this.#message;
    }

    /** How many files it writes. */
    len(): number {
        return this.#files.length;
    }

    /** Whether it writes no file. */
    isEmpty(): boolean {
        return this.#files.length === 0;
    }

    /**
     * Each file it writes.
     *
     * @internal
     */
    files(): readonly Changed[] {
        return this.#files;
    }

    /** Its message, and each file by what is done to it, its path, its length and its revision. */
    toJSON(): { message: string; files: string[] } {
        return {
            message: this.#message,
            files: this.#files.map(
                ({ word, path, content, revision }) =>
                    `${word} ${path}` +
                    (content === undefined ? '' : `, ${String(content.length)} bytes`) +
                    (revision === undefined ? '' : `, at ${revision.asStr()}`),
            ),
        };
    }

    #with(file: Changed): Change {
        return new Change(this.#message, [...this.#files, file], this.#signed);
    }
}

/** What a change came to: the commit it made on the branch. */
export class Committed {
    readonly #commit: string;

    /** @internal */
    constructor(commit: string) {
        this.#commit = commit;
    }

    /** The sha of the commit it made. */
    commit(): string {
        return this.#commit;
    }
}

/**
 * `content` as bytes of its own, a text as UTF-8: what a caller changes in the bytes it handed over
 * is not what the change writes.
 */
function bytesOf(content: Uint8Array | string): Uint8Array {
    return typeof content === 'string' ? utf8(content) : content.slice();
}

/**
 * `change`, where a forge is asked to write it on `branch`.
 *
 * @throws {ForgeError} `bad_name` where `branch` names nothing or a revision is empty or longer
 *   than is read; `bad_path` where a path is not a file's; `empty` where the message is blank or
 *   the change writes no file; and `too_many` where it writes more than {@link MOST_CHANGED} files
 *   or one twice
 *
 * @internal
 */
export function checkedChange(branch: string, change: Change): Change {
    segment(branch);
    if (change.isEmpty() || blank(change.message())) {
        throw new ForgeError('empty');
    }
    if (change.len() > MOST_CHANGED) {
        throw new ForgeError('too_many');
    }
    const paths = new Set<string>();
    for (const { path, revision } of change.files()) {
        if (paths.has(checkedPath(path))) {
            throw new ForgeError('too_many');
        }
        paths.add(path);
        const named = revision?.asStr();
        if (named !== undefined && (named === '' || longerThan(named, MOST_NAME))) {
            throw new ForgeError('bad_name');
        }
    }
    return change;
}

/**
 * `path`, where it is a file's: names joined by `/`.
 *
 * @throws {ForgeError} `bad_path` where it is empty, longer than {@link MOST_FILE_PATH}, starts or
 *   ends with `/`, or holds an empty, `.` or `..` name, or a NUL
 *
 * @internal
 */
export function checkedPath(path: string): string {
    const named = path.split('/').every((name) => isSegmentValue(name) && !name.includes('\0'));
    if (longerThan(path, MOST_FILE_PATH) || !named) {
        throw new ForgeError('bad_path');
    }
    return path;
}

/**
 * `path` as the path of a URL, each of its names one segment.
 *
 * @internal
 */
export function pathSegments(path: string): string {
    return path
        .split('/')
        .map((name) => percentEncode(name))
        .join('/');
}

/**
 * The bytes `text` holds as base64, which GitHub breaks into lines, and the forge said are `size`
 * long: only base64 as an encoder writes it, as the Rust crate reads it.
 *
 * @throws {ForgeError} `malformed` where it is not base64, or holds another length
 */
function decoded(text: string, size: number): Uint8Array {
    const bytes = fromBase64(text.replaceAll(/[\n\r]/gu, ''));
    if (bytes === undefined) {
        throw malformed();
    }
    return sized(bytes, size);
}

/**
 * `bytes`, whose length the forge said was `size`.
 *
 * @throws {ForgeError} `malformed` where it is another length
 */
function sized(bytes: Uint8Array, size: number): Uint8Array {
    if (bytes.length !== size) {
        throw malformed();
    }
    return bytes;
}

/**
 * The flow that reads a file on a branch: it, or nothing where there is no such file, branch or
 * repository, or none the token is shown.
 *
 * Where GitHub's answer holds none of the file's bytes, as it holds none of a file past 1 MB, they
 * are asked of its blob, by the sha that answer gave, so they are the bytes of that sha and of no
 * later write, and the file carries the `ETag` of the answer that gave it.
 */
export class ReadFile implements Flow<File | undefined> {
    readonly #repository: Repository;
    readonly #path: string;
    readonly #request: HttpRequest;
    #blob: readonly [string, number, string | undefined] | undefined;

    /** @internal */
    constructor(repository: Repository, path: string, request: HttpRequest) {
        this.#repository = repository;
        this.#path = path;
        this.#request = request;
    }

    /**
     * The flow that reads the file at `path` of `repository` at `reference`, a branch, a tag or a
     * commit, or on the default branch where it names none, with what a write names to replace it:
     * GitHub and Forgejo are asked with no reference, and GitLab, which must be asked one, for its
     * `HEAD`.
     *
     * @internal
     * @throws {ForgeError} `bad_path` where `path` is not a file's path, and `bad_name` where
     *   `reference` is empty or longer than is read
     */
    static at(repository: Repository, path: string, reference?: string): ReadFile {
        const checked = checkedPath(path);
        const named = reference === undefined ? undefined : queried(reference);
        let tail: string;
        if (repository.forge() === 'gitlab') {
            tail = `/repository/files/${escaped(checked)}?ref=${named ?? HEAD}`;
        } else {
            const at = named === undefined ? '' : `?ref=${named}`;
            tail = `/contents/${pathSegments(checked)}${at}`;
        }
        const request = repository.api().request('GET', repository.url() + tail);
        return new ReadFile(repository, checked, request);
    }

    start(): HttpRequest {
        this.#blob = undefined;
        return this.#request;
    }

    /**
     * @throws {ForgeError} where the forge refuses, answers what is too long or not a file's
     *   contents, or holds other than a file at the path: `not_a_file`. Forgejo answers none of the
     *   bytes of a file past its operator's `[api] DEFAULT_MAX_BLOB_SIZE`, which is `too_long`.
     */
    answer(response: HttpResponse): Step<File | undefined> {
        const forge = this.#repository.forge();
        const blob = this.#blob;
        if (blob !== undefined) {
            this.#blob = undefined;
            const [sha, size, etag] = blob;
            const content = sized(bytesOf(checkedBody(forge, response)), size);
            const file = new File(this.#path, sha, new Revision(sha), content, etag);
            return { act: 'done', found: file };
        }
        if (response.status === 404) {
            return { act: 'done', found: undefined };
        }
        const etag = Validators.of(response).etag;
        const body = checked(forge, response);
        if (forge === 'gitlab') {
            return { act: 'done', found: this.#lab(body, etag) };
        }
        const read = this.#hub(body, etag);
        if (read instanceof File) {
            return { act: 'done', found: read };
        }
        const [sha, size] = read;
        // Forgejo leaves out what its operator's limit holds back, and no limit of ours held;
        // GitHub's blob is past the most this reads, which held.
        if (forge !== 'github') {
            throw new ForgeError('too_long');
        }
        const most = this.#repository.api().readWithin().mostAnswer();
        if (size > most) {
            throw new ForgeError('too_long', { mostBytes: most });
        }
        this.#blob = [sha, size, etag];
        const asked = this.#repository
            .api()
            .request('GET', `${this.#repository.url()}/git/blobs/${percentEncode(sha)}`);
        return { act: 'send', request: replacing(asked, 'Accept', SecretText.of(GITHUB_RAW)) };
    }

    /** What the flow finds, each request sent by `send`, as `run` of the http package finds it. */
    run(send: Send): Promise<File | undefined> {
        return run(this, send);
    }

    /**
     * The file GitHub's or Forgejo's contents API answered with, or the sha and the size of one it
     * answered without its bytes.
     */
    #hub(body: string, etag: string | undefined): File | readonly [string, number] {
        const node = root(body);
        if (node.kind === 'array') {
            throw new ForgeError('not_a_file');
        }
        const found = members(node);
        const type = text(found, 'type');
        const sha = text(found, 'sha');
        const size = number(found, 'size');
        const content = maybeText(found, 'content') ?? '';
        if (type !== 'file') {
            throw new ForgeError('not_a_file');
        }
        if (content === '' && size > 0) {
            return [sha, size];
        }
        return new File(this.#path, sha, new Revision(sha), decoded(content, size), etag);
    }

    /** The file GitLab's repository files API answered with. */
    #lab(body: string, etag: string | undefined): File {
        const found = members(root(body));
        const sha = text(found, 'blob_id');
        const revision = text(found, 'last_commit_id');
        const size = number(found, 'size');
        const encoding = text(found, 'encoding');
        const content = text(found, 'content');
        if (encoding !== 'base64') {
            throw malformed();
        }
        return new File(this.#path, sha, new Revision(revision), decoded(content, size), etag);
    }
}

/**
 * Where a change written through GitHub's Git data API stands: each stage is one request, the
 * head read, the first file's blob made, each file compared at the head, and then the commit made on
 * it through the Git data API, which moves the branch on to it only where it is still at that head;
 * `whole` is the one request of a change the forge takes whole.
 */
type Stage = 'whole' | 'head' | 'tried' | 'compared' | 'climbing';

/**
 * The flow that writes a {@link Change} on a branch as one commit: the forge's contents API for one
 * file on GitHub and Forgejo, GitLab's commits API, Forgejo's for several files, and GitHub's Git
 * data API for several, whose files are compared at the branch's head and whose commit moves the
 * branch on from that head alone.
 *
 * Each file is compared in a request of its own there. So where the change writes content, the blob
 * of its first file is made before they are: a token that may read and not write is refused at once,
 * and not after as many requests as the change has files.
 *
 * GitHub's Git data API compares no head: it moves a branch to any commit that follows on from
 * where it is, one set back to an older commit since it was read among them. So GitHub's GraphQL
 * API is asked to move it. Where that API refuses the token, or is not there, the Git data API
 * moves it after all, and a branch set back while the change was made is moved forward again, over
 * the commit it was set back to.
 *
 * Its requests are not said to be repeatable: sent twice, a change that expects no file there is
 * refused the second time.
 */
export class Committing implements Flow<Committed> {
    readonly #repository: Repository;
    readonly #branch: string;
    readonly #change: Change;
    // The commit the caller read the branch at, where it names one.
    readonly #pinned: string | undefined;
    #stage: Stage = 'whole';
    #at = 0;
    // The branch's head, read before its files are compared at it, and the commit made on it.
    #head!: Head;
    #ladder!: Ladder;
    // What the commit asks next, once each file is compared.
    #next!: Step<Committed>;

    /** @internal */
    constructor(repository: Repository, branch: string, change: Change, pinned?: string) {
        this.#repository = repository;
        this.#branch = branch;
        this.#change = change;
        this.#pinned = pinned;
    }

    start(): HttpRequest {
        if (this.#repository.forge() === 'github' && this.#change.len() >= 2) {
            const pinned = this.#pinned;
            this.#stage = 'head';
            // A commit never changes, so the tree of the one the caller names is read as it is
            // whatever GitHub answers of the branch meanwhile.
            const tail =
                pinned === undefined
                    ? `/branches/${percentEncode(this.#branch)}`
                    : `/git/commits/${percentEncode(pinned)}`;
            return getOf(this.#repository, tail);
        }
        this.#stage = 'whole';
        return whole(this.#repository, this.#branch, this.#change);
    }

    /**
     * @throws {ForgeError} `conflict` where the branch holds other than the change expects, naming
     *   the file that differs where the files are compared one by one, or moved on while it was
     *   written; `missing` where the repository or the branch is not there; and as the forge
     *   refuses, or answers what is not what it made.
     *
     *   An answer that is no refusal of the last request that writes, such as a gateway's `502`,
     *   may come after the branch moved. GitHub's branch is read after it where its GraphQL API was
     *   asked to move it, and the error stands where that finds the head, or finds nothing. The
     *   caller reads the branch to know, as after a request nothing answers
     */
    answer(response: HttpResponse): Step<Committed> {
        const forge = this.#repository.forge();
        switch (this.#stage) {
            case 'whole':
                return { act: 'done', found: committed(forge, written(forge, response)) };
            case 'head': {
                const read = members(root(written(forge, response)));
                const pinned = this.#pinned;
                if (pinned === undefined) {
                    // The branch holds its head, and the head the tree.
                    const commit = members(needed(read, 'commit'));
                    const tree = members(needed(commit, 'commit'));
                    this.#head = {
                        commit: text(commit, 'sha'),
                        tree: text(members(needed(tree, 'tree')), 'sha'),
                    };
                } else {
                    // The commit the caller names is the head, and holds the tree.
                    this.#head = {
                        commit: pinned,
                        tree: text(members(needed(read, 'tree')), 'sha'),
                    };
                }
                return this.#begin();
            }
            case 'tried':
                this.#next = this.#ladder.answer(response);
                return this.#compare(0);
            case 'compared': {
                const file = this.#file();
                if (!this.#holds(file, response)) {
                    throw new ForgeError('conflict', { path: file.path });
                }
                const next = this.#at + 1;
                if (next < this.#change.len()) {
                    return this.#compare(next);
                }
                this.#stage = 'climbing';
                return this.#next;
            }
            default:
                return this.#ladder.answer(response);
        }
    }

    /** What the flow finds, each request sent by `send`, as `run` of the http package finds it. */
    run(send: Send): Promise<Committed> {
        return run(this, send);
    }

    /**
     * The request after the head is known: the blob of the first file with content, or where the
     * change writes none, the compare of its first file.
     */
    #begin(): Step<Committed> {
        this.#ladder = new Ladder(this.#repository, this.#branch, this.#change, this.#head);
        this.#next = { act: 'send', request: this.#ladder.first() };
        if (this.#change.files().every((file) => file.content === undefined)) {
            return this.#compare(0);
        }
        this.#stage = 'tried';
        return this.#next;
    }

    /** The request that compares the file of index `at` at the head, where the flow stands after it. */
    #compare(at: number): Step<Committed> {
        this.#stage = 'compared';
        this.#at = at;
        const path = pathSegments(this.#file().path);
        const request = getOf(
            this.#repository,
            `/contents/${path}?ref=${percentEncode(this.#head.commit)}`,
        );
        return { act: 'send', request };
    }

    /** The file the flow compares: it is gone to with the index of a file of the change. */
    #file(): Changed {
        const [file] = this.#change.files().slice(this.#at) as [Changed];
        return file;
    }

    /**
     * Whether `response` shows `file` as the change expects it at the branch's head: there at the
     * revision it names, or not there where it names none.
     */
    #holds(file: Changed, response: HttpResponse): boolean {
        const forge = this.#repository.forge();
        const expected = file.revision;
        if (response.status === 404) {
            return expected === undefined;
        }
        const body = checked(forge, response);
        if (expected === undefined) {
            return false;
        }
        // The file is read as any JSON is, each member the last it writes.
        const node = root(body);
        return says(lastIn(node, 'type'), 'file') && says(lastIn(node, 'sha'), expected.asStr());
    }
}

/**
 * The head a change is written on: its commit, the parent of the one made, and its tree, the base
 * of the one made.
 *
 * @internal
 */
export interface Head {
    readonly commit: string;
    readonly tree: string;
}

/**
 * Where a commit through the Git data API stands: a blob, the tree or the commit made; the
 * repository read for its node id, which the branch is moved by where its head is compared; the
 * branch moved so; the branch read for what became of a move not said to be made; or the branch's
 * reference put at the commit by the Git data API.
 */
type Rung = 'blob' | 'tree' | 'commit' | 'identified' | 'compared' | 'unsaid' | 'reference';

/**
 * A commit of files written through GitHub's Git data API, one rung a request: a blob of each file
 * with content, a tree of them, a commit of the tree, and the branch's reference at the commit.
 *
 * A change on a branch climbs it from the branch's head: its tree is made on the head's, its commit
 * has the head as its parent, and the branch is moved on to it only where it is still at that head.
 * A branch with no history climbs it from nothing: its tree holds its files alone, its commit has
 * no parent, and its reference is made, which GitHub refuses where it is there.
 *
 * The Git data API moves a reference to any commit that follows on from where it is, so by itself it
 * would undo a branch set back to an older commit while the change was made. So the branch is moved
 * through GitHub's GraphQL API, which compares it with the head. A token may be let in to the REST
 * API alone, or a proxy pass no other. The read of the repository's node id, which the move names it
 * by, tells: where it is refused, the reference is moved through the Git data API, which refuses a
 * branch that moved on and not one that was set back.
 *
 * @internal
 */
export class Ladder {
    readonly #repository: Repository;
    readonly #branch: string;
    readonly #change: Change;
    readonly #head: Head | undefined;
    // The blob made of each file with content, by its index; and the rung the ladder stands at, of
    // the file of index `at`, with the tree and the commit, each read from an answer before a later
    // request sends it.
    readonly #blobs = new Map<number, string>();
    #rung!: Rung;
    #at = 0;
    #tree!: string;
    #commit!: string;
    // The commit the branch is moved from, and why that was not said to be made, where it was not.
    #from!: string;
    #unsaid!: ForgeError;

    constructor(repository: Repository, branch: string, change: Change, head: Head | undefined) {
        this.#repository = repository;
        this.#branch = branch;
        this.#change = change;
        this.#head = head;
    }

    /** The request of the first rung: the blob of the first file with content, or the tree. */
    first(): HttpRequest {
        return this.#blobFrom(0);
    }

    /**
     * The step after `response` answered the rung the ladder stands at: the next rung's request, or
     * the commit, once the branch names it.
     *
     * @throws {ForgeError} as the forge refuses, or answers what is not what it made: a reference
     *   that is not at the head, or made where it is there, as a `conflict`
     */
    answer(response: HttpResponse): Step<Committed> {
        const forge = this.#repository.forge();
        switch (this.#rung) {
            case 'blob':
                this.#blobs.set(this.#at, shaOf(checked(forge, response)));
                return { act: 'send', request: this.#blobFrom(this.#at + 1) };
            case 'tree':
                this.#tree = shaOf(checked(forge, response));
                return { act: 'send', request: this.#go('commit') };
            case 'commit': {
                this.#commit = shaOf(checked(forge, response));
                if (this.#head === undefined) {
                    return { act: 'send', request: this.#go('reference') };
                }
                this.#from = this.#head.commit;
                return { act: 'send', request: this.#read('identified') };
            }
            case 'identified':
                return { act: 'send', request: this.#moving(response) };
            case 'compared': {
                const unsaid = moveUnsaid(response);
                if (unsaid === undefined) {
                    return { act: 'done', found: new Committed(this.#commit) };
                }
                this.#unsaid = unsaid;
                return { act: 'send', request: this.#read('unsaid') };
            }
            case 'unsaid':
                return { act: 'done', found: this.#settled(response) };
            default:
                written(forge, response);
                return { act: 'done', found: new Committed(this.#commit) };
        }
    }

    /** The read of the repository's node id and of the branch, where the ladder stands at `rung`. */
    #read(rung: 'identified' | 'unsaid'): HttpRequest {
        this.#rung = rung;
        return readStanding(this.#repository, this.#branch);
    }

    /**
     * The request that moves the branch to the commit, as `response` says of the repository: from
     * the head alone where it names it by its node id, and else through the Git data API.
     *
     * @throws {ForgeError} as the GraphQL API refuses the read where it may answer later: nothing is
     *   moved meanwhile, and only an API that will not answer is done without
     */
    #moving(response: HttpResponse): HttpRequest {
        let id: string;
        try {
            ({ id } = standing(response));
        } catch (error) {
            // All that reading an answer throws.
            if ((error as ForgeError).transient()) {
                throw error;
            }
            return this.#go('reference');
        }
        this.#rung = 'compared';
        return moveFrom(this.#repository, id, this.#branch, this.#from, this.#commit);
    }

    /**
     * The commit, where `response` says the branch is at it.
     *
     * A move GitHub refused is a `conflict`, as the Git data API's own refusal of one is: GitHub may
     * answer the read after it as the branch was before another's write, so a branch read at the
     * head is no proof that it was not the head that differed.
     */
    #settled(response: HttpResponse): Committed {
        const { kind, status, said } = this.#unsaid;
        const unsaid =
            kind === 'declined' ? new ForgeError('conflict', { status, said }) : this.#unsaid;
        return new Committed(moveSettled(this.#from, this.#commit, unsaid, response));
    }

    /**
     * The request of the first file from `at` on that writes a blob, which is where the ladder
     * stands after it, or the tree where none is left. A blob is written of a file with content
     * alone.
     */
    #blobFrom(at: number): HttpRequest {
        for (const [next, file] of this.#change.files().entries()) {
            if (next >= at && file.content !== undefined) {
                this.#at = next;
                this.#rung = 'blob';
                return blobRequest(this.#repository, file.content);
            }
        }
        return this.#go('tree');
    }

    /** The request of `rung`, a rung past the blobs, which is where the ladder stands after it. */
    #go(rung: 'tree' | 'commit' | 'reference'): HttpRequest {
        this.#rung = rung;
        const repository = this.#repository;
        const head = this.#head;
        switch (rung) {
            case 'tree': {
                // A file with no blob is one the change removes.
                const tree = this.#change.files().map((changed, index) => ({
                    path: changed.path,
                    mode: PLAIN,
                    type: 'blob',
                    sha: this.#blobs.get(index) ?? null,
                }));
                return posted(
                    repository,
                    '/git/trees',
                    head === undefined ? { tree } : { base_tree: head.tree, tree },
                );
            }
            case 'commit':
                return posted(
                    repository,
                    '/git/commits',
                    signedOnto(this.#change.signed(), 'github', {
                        message: this.#change.message(),
                        tree: this.#tree,
                        parents: head === undefined ? [] : [head.commit],
                    }),
                );
            default:
                return head === undefined
                    ? posted(repository, '/git/refs', {
                          ref: HEADS + this.#branch,
                          sha: this.#commit,
                      })
                    : movedReference(repository, this.#branch, this.#commit, false);
        }
    }
}

/**
 * The request that moves `branch` on to `commit` through the Git data API: only from a commit
 * `commit` follows on from, unless `force` says to move it wherever it is.
 *
 * @internal
 */
export function movedReference(
    repository: Repository,
    branch: string,
    commit: string,
    force: boolean,
): HttpRequest {
    const url = `${repository.url()}/git/refs/heads/${pathSegments(branch)}`;
    return repository.api().request('PATCH', url, bodyOf({ sha: commit, force }));
}

/** Whether `node` is the text `said`. */
function says(node: Node | undefined, said: string): boolean {
    return node?.kind === 'string' && textIn(node) === said;
}

/** The sha of the object GitHub answered it made. */
function shaOf(body: string): string {
    return text(members(root(body)), 'sha');
}

/**
 * The commit `forge` answered it made.
 *
 * @internal
 */
export function committed(forge: Forge, body: string): Committed {
    if (forge === 'gitlab') {
        return new Committed(text(members(root(body)), 'id'));
    }
    const commit = needed(members(root(body)), 'commit');
    return new Committed(text(members(commit), 'sha'));
}

/**
 * The one request that writes `change` on `branch`, where the forge takes it whole: GitLab's, a
 * change of several files Forgejo's, and one of a single file GitHub's and Forgejo's. GitHub writes
 * several through its Git data API, and is never asked this of them.
 *
 * @internal
 */
export function whole(repository: Repository, branch: string, change: Change): HttpRequest {
    const message = change.message();
    const files = change.files();
    const forge = repository.forge();
    if (forge === 'gitlab') {
        const actions = files.map(({ word, path, content, revision }) => {
            const action: Record<string, Sent> = { action: word, file_path: path };
            if (content !== undefined) {
                action['content'] = base64(content);
                action['encoding'] = 'base64';
            }
            if (revision !== undefined) {
                action['last_commit_id'] = revision.asStr();
            }
            return action;
        });
        const body = signedOnto(change.signed(), forge, {
            branch,
            commit_message: message,
            actions,
        });
        return sealed(repository, 'POST', '/repository/commits', body);
    }
    if (files.length > 1) {
        const changed = files.map(({ word, path, content, revision }) => {
            const written: Record<string, Sent> = { operation: word, path };
            if (content !== undefined) {
                written['content'] = base64(content);
            }
            if (revision !== undefined) {
                written['sha'] = revision.asStr();
            }
            return written;
        });
        const body = signedOnto(change.signed(), forge, { branch, message, files: changed });
        return sealed(repository, 'POST', '/contents', body);
    }
    // A change writes a file, which `commitFiles` has made sure of.
    const [{ word, path, content, revision }] = files as [(typeof files)[number]];
    let method: 'DELETE' | 'POST' | 'PUT' = 'PUT';
    if (word === 'delete') {
        method = 'DELETE';
    } else if (forge === 'forgejo' && word === 'create') {
        method = 'POST';
    }
    const body: Record<string, Sent> = { message, branch };
    if (content !== undefined) {
        body['content'] = base64(content);
    }
    if (revision !== undefined) {
        body['sha'] = revision.asStr();
    }
    return sealed(
        repository,
        method,
        `/contents/${pathSegments(path)}`,
        signedOnto(change.signed(), forge, body),
    );
}

/**
 * The request that makes a blob of `content` in `repository` through GitHub's Git data API, sealed,
 * as it holds what a file holds.
 */
function blobRequest(repository: Repository, content: Uint8Array): HttpRequest {
    return sealed(repository, 'POST', '/git/blobs', {
        content: base64(content),
        encoding: 'base64',
    });
}

/**
 * A request sending `body` as JSON with `method` to `tail` below `repository`, sealed: shown by its
 * length alone where bodies are shown, since it holds what a file or a secret holds.
 *
 * @internal
 */
export function sealed(
    repository: Repository,
    method: 'POST' | 'PUT' | 'PATCH' | 'DELETE',
    tail: string,
    body: Members,
): HttpRequest {
    return repository.api().request(method, repository.url() + tail, Secret.of(bodyOf(body)));
}
