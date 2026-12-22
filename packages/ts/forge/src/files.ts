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
import { type Members, type Sent, bodyOf } from './body.ts';
import { ForgeError } from './error.ts';
import type { Forge } from './forge.ts';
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

/**
 * The mode of a plain file, which a file GitHub's Git data API writes is.
 *
 * @internal
 */
export const PLAIN = '100644';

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

    private constructor(message: string, files: readonly Changed[]) {
        this.#message = message;
        this.#files = files;
    }

    /** A change of no files yet, to be committed with `message`. */
    static new(message: string): Change {
        return new Change(message, []);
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
        return new Change(this.#message, [...this.#files, file]);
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
 * branch's head read, each file compared at it, each blob made, then the tree, the commit, and the
 * branch moved on to it only where it is still at that head; `whole` is the one request of a change
 * the forge takes whole.
 */
type Stage = 'whole' | 'branch' | 'compared' | 'blob' | 'tree' | 'commit' | 'moved';

/**
 * The flow that writes a {@link Change} on a branch as one commit: the forge's contents API for one
 * file on GitHub and Forgejo, GitLab's commits API, Forgejo's for several files, and GitHub's Git
 * data API for several, whose files are compared at the branch's head and whose commit moves the
 * branch on from that head alone.
 *
 * Its requests are not said to be repeatable: sent twice, a change that expects no file there is
 * refused the second time.
 */
export class Committing implements Flow<Committed> {
    readonly #repository: Repository;
    readonly #branch: string;
    readonly #change: Change;
    #stage: Stage = 'whole';
    #at = 0;
    // The branch's head, its tree and the commit made, each read from an answer before a later
    // request sends it; and the blob made of each file, which `start` sets as every run begins.
    #head!: string;
    #tree!: string;
    #commit!: string;
    #blobs!: (string | null)[];

    /** @internal */
    constructor(repository: Repository, branch: string, change: Change) {
        this.#repository = repository;
        this.#branch = branch;
        this.#change = change;
    }

    start(): HttpRequest {
        const files = this.#change.len();
        this.#stage = this.#repository.forge() === 'github' && files >= 2 ? 'branch' : 'whole';
        this.#at = 0;
        this.#blobs = Array.from({ length: files }, () => null);
        return this.#request();
    }

    /**
     * @throws {ForgeError} `conflict` where the branch holds other than the change expects, or
     *   moved on while it was written; `missing` where the repository or the branch is not there;
     *   and as the forge refuses, or answers what is not what it made
     */
    answer(response: HttpResponse): Step<Committed> {
        const forge = this.#repository.forge();
        const stage = this.#stage;
        this.#stage = 'whole';
        switch (stage) {
            case 'whole':
                return { act: 'done', found: committed(forge, written(forge, response)) };
            case 'branch': {
                const branch = members(root(written(forge, response)));
                const commit = members(needed(branch, 'commit'));
                this.#head = text(commit, 'sha');
                const tree = members(needed(commit, 'commit'));
                this.#tree = text(members(needed(tree, 'tree')), 'sha');
                return this.#go('compared', 0);
            }
            case 'compared': {
                if (!this.#holds(this.#at, response)) {
                    throw new ForgeError('conflict', { path: this.#file().path });
                }
                const next = this.#at + 1;
                return next < this.#change.len() ? this.#go('compared', next) : this.#blobFrom(0);
            }
            case 'blob':
                this.#blobs[this.#at] = shaOf(checked(forge, response));
                return this.#blobFrom(this.#at + 1);
            case 'tree':
                this.#tree = shaOf(checked(forge, response));
                return this.#go('commit', 0);
            case 'commit':
                this.#commit = shaOf(checked(forge, response));
                return this.#go('moved', 0);
            default:
                written(forge, response);
                return { act: 'done', found: new Committed(this.#commit) };
        }
    }

    /** What the flow finds, each request sent by `send`, as `run` of the http package finds it. */
    run(send: Send): Promise<Committed> {
        return run(this, send);
    }

    /** The request of `stage`, of the file of index `at`, which is where the flow stands after it. */
    #go(stage: Stage, at: number): Step<Committed> {
        this.#stage = stage;
        this.#at = at;
        return { act: 'send', request: this.#request() };
    }

    /** The stage of the first file from `at` on that writes a blob, or the tree where none is left. */
    #blobFrom(at: number): Step<Committed> {
        const files = this.#change.files();
        const next = files.findIndex((file, index) => index >= at && file.content !== undefined);
        return next === -1 ? this.#go('tree', 0) : this.#go('blob', next);
    }

    /** The request the stage the flow stands at sends. */
    #request(): HttpRequest {
        const files = this.#change.files();
        switch (this.#stage) {
            case 'whole':
                return whole(this.#repository, this.#branch, this.#change);
            case 'branch':
                return this.#get(`/branches/${percentEncode(this.#branch)}`);
            case 'compared':
                return this.#get(
                    `/contents/${pathSegments(this.#file().path)}?ref=${percentEncode(this.#head)}`,
                );
            case 'blob': {
                // A blob is written of a file with content alone.
                const { content } = this.#file() as { readonly content: Uint8Array };
                return blobRequest(this.#repository, content);
            }
            case 'tree':
                return this.#post('POST', '/git/trees', {
                    base_tree: this.#tree,
                    tree: files.map((changed, index) => ({
                        path: changed.path,
                        mode: PLAIN,
                        type: 'blob',
                        sha: this.#blobs[index] ?? null,
                    })),
                });
            case 'commit':
                return this.#post('POST', '/git/commits', {
                    message: this.#change.message(),
                    tree: this.#tree,
                    parents: [this.#head],
                });
            default:
                return this.#post('PATCH', `/git/refs/heads/${pathSegments(this.#branch)}`, {
                    sha: this.#commit,
                    force: false,
                });
        }
    }

    /**
     * The file the flow stands at, in a stage about one file: each is gone to with the index of a
     * file of the change.
     */
    #file(): Changed {
        const [file] = this.#change.files().slice(this.#at) as [Changed];
        return file;
    }

    /** A request reading `tail` below the repository. */
    #get(tail: string): HttpRequest {
        return this.#repository.api().request('GET', this.#repository.url() + tail);
    }

    /** A request sending `body` with `method` to `tail` below the repository. */
    #post(
        method: 'POST' | 'PATCH',
        tail: string,
        body: Readonly<Record<string, Sent>>,
    ): HttpRequest {
        return this.#repository.api().request(method, this.#repository.url() + tail, bodyOf(body));
    }

    /**
     * Whether `response` shows the file of index `at` as the change expects it at the branch's
     * head: there at the revision it names, or not there where it names none.
     */
    #holds(at: number, response: HttpResponse): boolean {
        const forge = this.#repository.forge();
        const expected = this.#change.files()[at]?.revision;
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

/** Whether `node` is the text `said`. */
function says(node: Node | undefined, said: string): boolean {
    return node?.kind === 'string' && textIn(node) === said;
}

/**
 * The sha of the object GitHub answered it made.
 *
 * @internal
 */
export function shaOf(body: string): string {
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
        const body = { branch, commit_message: message, actions };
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
        return sealed(repository, 'POST', '/contents', { branch, message, files: changed });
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
    return sealed(repository, method, `/contents/${pathSegments(path)}`, body);
}

/**
 * The request that makes a blob of `content` in `repository` through GitHub's Git data API, sealed,
 * as it holds what a file holds.
 *
 * @internal
 */
export function blobRequest(repository: Repository, content: Uint8Array): HttpRequest {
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
