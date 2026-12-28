// Files written on a GitHub branch from what the caller knows of its head: some of them, or its
// whole tree.
//
// A caller that has read a branch at a commit knows every file there, so comparing each again by its
// revision asks what is known. It names the commit instead, and the branch moves from that commit
// alone: what stood at the head is what the caller knew, and a write made in between is refused
// rather than lost.
//
// Both writes end in a mutation of GitHub's GraphQL API, which compares the head itself:
// `createCommitOnBranch` by its `expectedHeadOid`, and `updateRefs` by a reference's `beforeOid`,
// which the REST API's move of a reference does not.

import { textOf } from '@nightworksio/lunarlight-bytes';
import { base64 } from '@nightworksio/lunarlight-encoding';
import {
    Committed,
    type Flow,
    ForgeError,
    type HttpRequest,
    type HttpResponse,
    type Repository,
    type Send,
    type Step,
    run,
} from '@nightworksio/lunarlight-forge';
import { checked, written } from '@nightworksio/lunarlight-forge/family/answer';
import {
    type SentMembers,
    blank,
    fullSha,
    githubAlone,
    sealed,
    segment,
    send as post,
} from '@nightworksio/lunarlight-forge/family/ask';
import {
    HEADS,
    branchNamed,
    checkedPath,
    moveFrom,
    moveSettled,
    moveUnsaid,
    readStanding,
    standing,
    utf8,
} from '@nightworksio/lunarlight-forge/family/files';
import { members, root, text } from '@nightworksio/lunarlight-forge/family/read';

import { type Left, landed, writes } from './commit.ts';
import { answered } from './query.ts';

/** The mode of a plain file, which a file GitHub's Git data API writes is. */
const PLAIN = '100644';

/**
 * Files as a commit is to leave them, whatever each held before, with the commit's message: what
 * {@link commitAt} and {@link replaceTree} write from a head the caller knows, and
 * {@link foundBranch} makes a branch of.
 *
 * Its JSON shows each file's content by its length alone.
 */
export class Files {
    readonly #message: string;
    readonly #files: readonly Left[];

    private constructor(message: string, files: readonly Left[]) {
        this.#message = message;
        this.#files = files;
    }

    /** No files yet, to be committed with `message`. */
    static new(message: string): Files {
        return new Files(message, []);
    }

    /** The same files, and one at `path` that holds `content`, a text as UTF-8. */
    hold(path: string, content: Uint8Array | string): Files {
        // Bytes of its own, so what a caller changes in those it handed over is not written.
        const held = typeof content === 'string' ? utf8(content) : content.slice();
        return new Files(this.#message, [...this.#files, { path, content: held }]);
    }

    /** The same files, and none at `path`. */
    remove(path: string): Files {
        return new Files(this.#message, [...this.#files, { path, content: undefined }]);
    }

    /** The commit's message. */
    message(): string {
        return this.#message;
    }

    /** How many files it names. */
    len(): number {
        return this.#files.length;
    }

    /** Whether it names no file. */
    isEmpty(): boolean {
        return this.#files.length === 0;
    }

    /**
     * Each file it names.
     *
     * @internal
     */
    left(): readonly Left[] {
        return this.#files;
    }

    /** Its message, and each file by its path and its length, or that it is removed. */
    toJSON(): { message: string; files: string[] } {
        return {
            message: this.#message,
            files: this.#files.map(({ path, content }) =>
                content === undefined
                    ? `remove ${path}`
                    : `hold ${path}, ${String(content.length)} bytes`,
            ),
        };
    }
}

/**
 * The flow that writes {@link Files} on a GitHub branch as one commit made on the head the caller
 * names, in one request.
 *
 * It is not said to be repeatable: sent twice, it is refused the second time, as the branch is at
 * the commit the first made.
 */
export class CommittingAt implements Flow<Committed> {
    readonly #request: HttpRequest;

    /** @internal */
    constructor(request: HttpRequest) {
        this.#request = request;
    }

    start(): HttpRequest {
        return this.#request;
    }

    /**
     * @throws {ForgeError} `conflict` where the branch is not at the head named, and `missing` where
     *   the repository or the branch is not there; `declined` where GitHub refuses the commit for
     *   another reason, such as a rule of the branch or a file to remove that is not there, saying
     *   what GitHub said; `malformed` where it answers no commit and says nothing; and as a query of
     *   the GraphQL API is refused. GitHub made no commit where it is one of the first three. Any
     *   other answer, such as a gateway's `502`, may come after it made the commit and moved the
     *   branch, as may none at all: the caller reads the branch to know
     */
    answer(response: HttpResponse): Step<Committed> {
        return { act: 'done', found: landed(response.status, answered('github', response)) };
    }

    /** What the flow finds, its request sent by `send`, as `run` of the http package finds it. */
    run(send: Send): Promise<Committed> {
        return run(this, send);
    }
}

/** A file of a tree: its path, what it holds, and that as a text where it is written as one. */
interface Entry {
    readonly path: string;
    readonly content: Uint8Array;
    readonly inline: string | undefined;
}

/**
 * `content` as a text a tree is written with, where it is one: UTF-8 with no NUL, which not every
 * reader of JSON keeps.
 */
function inlined(content: Uint8Array): string | undefined {
    return content.includes(0) ? undefined : textOf(content);
}

/** Each of `files` that holds something, in their order. */
function entriesOf(files: Files): readonly Entry[] {
    return files
        .left()
        .flatMap(({ path, content }) =>
            content === undefined ? [] : [{ path, content, inline: inlined(content) }],
        );
}

/** What is made next of a tree of files alone: a blob of the file of an index, or the tree. */
interface Making {
    readonly request: HttpRequest;
    readonly blob: { readonly index: number; readonly path: string } | undefined;
}

/**
 * The request in `repository` that makes the blob of the first of `entries`, from `from` on, that is
 * no text, or the tree where none is left, each text passed over an entry of `tree`: text alone is
 * one request whatever the files.
 */
function making(
    repository: Repository,
    entries: readonly Entry[],
    tree: SentMembers[],
    from: number,
): Making {
    for (const [past, { path, content, inline }] of entries.slice(from).entries()) {
        if (inline === undefined) {
            const blob = { content: base64(content), encoding: 'base64' };
            const request = sealed(repository, 'POST', '/git/blobs', blob);
            return { request, blob: { index: from + past, path } };
        }
        tree.push(entry(path, { content: inline }));
    }
    return { request: sealed(repository, 'POST', '/git/trees', { tree }), blob: undefined };
}

/**
 * Where a tree replaced stands: the repository read for its node id, the blob of the file of an
 * index made, the tree made, the commit made, the branch moved on to a commit, or that move not said
 * to be made and the branch read for what became of it. The node id goes along from the read to the
 * move that names it.
 */
type Stage =
    | { readonly at: 'read' }
    | { readonly at: 'tree' | 'commit'; readonly id: string }
    | {
          readonly at: 'blob';
          readonly id: string;
          readonly index: number;
          readonly path: string;
      }
    | { readonly at: 'move'; readonly commit: string }
    | { readonly at: 'unsaid'; readonly commit: string; readonly unsaid: ForgeError };

/**
 * The flow that replaces the whole tree of a GitHub branch in one commit made on the head the
 * caller names: the repository read for its node id, a blob made of each file that is no text, the
 * tree of every file, those that are text written in it, the commit on the head, and the branch
 * moved on to it from that head alone.
 *
 * GitHub does not say by what error it refuses a move from a head the branch is not at, and an
 * answer that is no refusal may come after the branch moved. So any answer that does not say the
 * branch moved is followed by a read of the branch: at the commit it is moved, elsewhere another
 * moved it, and at the head the answer's own error stands.
 *
 * Its requests that write are not said to be repeatable.
 */
export class Replacing implements Flow<Committed> {
    readonly #repository: Repository;
    readonly #branch: string;
    readonly #head: string;
    readonly #message: string;
    readonly #entries: readonly Entry[];
    /** The tree's entries as far as they are known, in the order of the files. */
    #tree: SentMembers[] = [];
    #stage: Stage = { at: 'read' };

    /** @internal */
    constructor(repository: Repository, branch: string, files: Files, head: string) {
        this.#repository = repository;
        this.#branch = branch;
        this.#head = head;
        this.#message = files.message();
        this.#entries = entriesOf(files);
    }

    start(): HttpRequest {
        this.#stage = { at: 'read' };
        this.#tree = [];
        return readStanding(this.#repository, this.#branch);
    }

    /**
     * @throws {ForgeError} `conflict` where the branch is not at the head named, and `missing` where
     *   the repository or the branch is not there; `declined` where GitHub refuses to move the
     *   branch for another reason, such as a rule of it, saying what GitHub said; and as the forge
     *   refuses a request, or answers what is not what it made.
     *
     *   The branch is moved by the last request that writes, so no error before it moved the
     *   branch, and none that is `declined` did. Two things stay unknown after it. Another error
     *   stands where the branch was read at the head, or was not read either: GitHub may answer
     *   that read as the branch was before a move it has just made, so the caller reads the branch
     *   again to know. And a `conflict` may be of a branch that was moved to the commit and then on
     *   from it, where the commit is in the branch's history. Where nothing answers the request
     *   that moves the branch, the flow is not asked to go on, and the caller reads the branch as
     *   well
     */
    answer(response: HttpResponse): Step<Committed> {
        const stage = this.#stage;
        this.#stage = { at: 'read' };
        switch (stage.at) {
            case 'read':
                return this.#making(standing(response).id, 0);
            case 'blob':
                this.#tree.push(entry(stage.path, { sha: madeIn(response) }));
                return this.#making(stage.id, stage.index + 1);
            case 'tree': {
                this.#stage = { at: 'commit', id: stage.id };
                const tree = madeIn(response);
                const body = { message: this.#message, tree, parents: [this.#head] };
                return { act: 'send', request: post(this.#repository, '/git/commits', body) };
            }
            case 'commit': {
                const commit = madeIn(response);
                this.#stage = { at: 'move', commit };
                const request = moveFrom(
                    this.#repository,
                    stage.id,
                    this.#branch,
                    this.#head,
                    commit,
                );
                return { act: 'send', request };
            }
            case 'move': {
                const { commit } = stage;
                const unsaid = moveUnsaid(response);
                if (unsaid === undefined) {
                    return { act: 'done', found: new Committed(commit) };
                }
                this.#stage = { at: 'unsaid', commit, unsaid };
                return { act: 'send', request: readStanding(this.#repository, this.#branch) };
            }
            case 'unsaid': {
                const commit = moveSettled(this.#head, stage.commit, stage.unsaid, response);
                return { act: 'done', found: new Committed(commit) };
            }
        }
    }

    /** What the flow finds, its requests sent by `send`, as `run` of the http package finds it. */
    run(send: Send): Promise<Committed> {
        return run(this, send);
    }

    /**
     * The blob of the first file from `from` on that is no text, or the tree where none is left,
     * each text passed over an entry of it. `id` is the repository's node id, kept for the move.
     */
    #making(id: string, from: number): Step<Committed> {
        const { request, blob } = making(this.#repository, this.#entries, this.#tree, from);
        this.#stage = blob === undefined ? { at: 'tree', id } : { at: 'blob', id, ...blob };
        return { act: 'send', request };
    }
}

/**
 * Where a branch made from its files stands: the blob of the file of an index made, the tree made,
 * the commit made, or the branch made at a commit.
 */
type Founded =
    | { readonly at: 'blob'; readonly index: number; readonly path: string }
    | { readonly at: 'tree' | 'commit' }
    | { readonly at: 'reference'; readonly commit: string };

/**
 * The flow that makes a GitHub branch with no history, its first commit {@link Files} alone: a blob
 * of each file that is no text, the tree of every file, those that are text written in it, a commit
 * with no parent, and the branch made at it.
 *
 * Of two flows that make one branch, one alone makes it. Its requests are not said to be repeatable:
 * sent twice, the branch is there the second time.
 */
export class Founding implements Flow<Committed> {
    readonly #repository: Repository;
    readonly #branch: string;
    readonly #message: string;
    readonly #entries: readonly Entry[];
    /** The tree's entries as far as they are known, in the order of the files. */
    #tree: SentMembers[] = [];
    #stage: Founded = { at: 'tree' };

    /** @internal */
    constructor(repository: Repository, branch: string, files: Files) {
        this.#repository = repository;
        this.#branch = branch;
        this.#message = files.message();
        this.#entries = entriesOf(files);
    }

    start(): HttpRequest {
        this.#tree = [];
        return this.#making(0);
    }

    /**
     * @throws {ForgeError} `conflict` where the branch is there; and as the forge refuses a request,
     *   or answers what is not what it made. The branch is made by the last request, so no error
     *   before it made the branch. GitHub makes nothing through its Git data API in a repository
     *   that holds no commit, and refuses it there as the status it answers says
     */
    answer(response: HttpResponse): Step<Committed> {
        const stage = this.#stage;
        switch (stage.at) {
            case 'blob':
                this.#tree.push(entry(stage.path, { sha: madeIn(response) }));
                return { act: 'send', request: this.#making(stage.index + 1) };
            case 'tree': {
                const body = { message: this.#message, tree: madeIn(response), parents: [] };
                this.#stage = { at: 'commit' };
                return { act: 'send', request: post(this.#repository, '/git/commits', body) };
            }
            case 'commit': {
                const commit = madeIn(response);
                this.#stage = { at: 'reference', commit };
                const body = { ref: HEADS + this.#branch, sha: commit };
                return { act: 'send', request: post(this.#repository, '/git/refs', body) };
            }
            case 'reference':
                written('github', response);
                return { act: 'done', found: new Committed(stage.commit) };
        }
    }

    /** What the flow finds, its requests sent by `send`, as `run` of the http package finds it. */
    run(send: Send): Promise<Committed> {
        return run(this, send);
    }

    /** The request of the first file from `from` on that is no text, or of the tree. */
    #making(from: number): HttpRequest {
        const { request, blob } = making(this.#repository, this.#entries, this.#tree, from);
        this.#stage = blob === undefined ? { at: 'tree' } : { at: 'blob', ...blob };
        return request;
    }
}

/** The entry of a tree at `path`, a plain file that holds what `held` says. */
function entry(path: string, held: SentMembers): SentMembers {
    return { path, mode: PLAIN, type: 'blob', ...held };
}

/** The sha of what `response` says GitHub's Git data API made. */
function madeIn(response: HttpResponse): string {
    return text(members(root(checked('github', response))), 'sha');
}

/**
 * That `files` can be written on `branch` of `repository`, from `head` where the write names one.
 *
 * @throws {ForgeError} as {@link commitAt} says
 */
function checkedFiles(repository: Repository, branch: string, files: Files, head?: string): void {
    segment(branch);
    if (head !== undefined && !fullSha(head)) {
        throw new ForgeError('bad_name');
    }
    if (files.isEmpty() || blank(files.message())) {
        throw new ForgeError('empty');
    }
    const paths = new Set<string>();
    for (const { path } of files.left()) {
        if (paths.has(checkedPath(path))) {
            throw new ForgeError('too_many');
        }
        paths.add(path);
    }
    githubAlone(repository.forge());
}

/**
 * The flow that writes `files` on the GitHub branch `branch` as one commit made on `head`, the
 * commit the caller read the branch at, in one request whatever the files: each file it holds is
 * made or replaced, each it removes is gone, and every other stays as it is.
 *
 * No file is compared, as the caller knows what each held at `head`: the branch is moved from `head`
 * alone, so a write made since is a `conflict` and not written over. A caller that does not know the
 * head writes a `Change`, which names what it expects of each file.
 *
 * @throws {ForgeError} `bad_name` where `branch` names nothing, or `head` is not a commit's full sha
 *   in lower case; `bad_path` where a path is not a file's; `empty` where the message is blank or no
 *   file is named; `too_many` where one is named twice; and `unsupported` on GitLab and Forgejo,
 *   neither of whose APIs compares a branch's head before it writes
 */
export function commitAt(
    repository: Repository,
    branch: string,
    files: Files,
    head: string,
): CommittingAt {
    checkedFiles(repository, branch, files, head);
    return new CommittingAt(writes(repository, branch, files.message(), head, files.left()));
}

/**
 * The flow that replaces the whole tree of the GitHub branch `branch` with `files` in one commit
 * made on `head`, the commit the caller read the branch at: every file the branch held that `files`
 * does not hold is gone, and each it holds is a plain file.
 *
 * The files that are text go in one request together, and each other is a request of its own. As
 * {@link commitAt}, it compares no file and moves the branch from `head` alone, so a write made
 * since is a `conflict` and not written over. The commit is made where the tree is the one the head
 * holds too.
 *
 * @throws {ForgeError} as {@link commitAt} refuses, and `empty` where `files` holds none, as GitHub
 *   makes no empty tree
 */
export function replaceTree(
    repository: Repository,
    branch: string,
    files: Files,
    head: string,
): Replacing {
    checkedFiles(repository, branch, files, head);
    if (files.left().every(({ content }) => content === undefined)) {
        throw new ForgeError('empty');
    }
    return new Replacing(repository, branch, files, head);
}

/**
 * The flow that makes the GitHub branch `name` of `repository` with no history, its first commit
 * `files` and nothing else, however many they are.
 *
 * What is published first, such as a site, is of any number of files: those that are text go in one
 * request together, and the branch is made at the commit once it is whole, so a first publication
 * that stops leaves no branch behind. GitLab and Forgejo make a branch with no history only as the
 * first commit of a repository that holds none.
 *
 * @throws {ForgeError} `bad_name` where `name` is no name git gives a branch; `bad_path` where a path
 *   is not a file's; `empty` where the message is blank or `files` holds none; `too_many` where one
 *   is named twice; and `unsupported` on GitLab and Forgejo
 */
export function foundBranch(repository: Repository, name: string, files: Files): Founding {
    checkedFiles(repository, name, files);
    branchNamed(name);
    if (files.left().every(({ content }) => content === undefined)) {
        throw new ForgeError('empty');
    }
    return new Founding(repository, name, files);
}
