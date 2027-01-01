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

import { textOf } from '@nightworksio/lunarlight-shared';
import { base64 } from '@nightworksio/lunarlight-encoding';
import {
    type Author,
    Committed,
    type Flow,
    type Forge,
    ForgeError,
    type HttpRequest,
    type HttpResponse,
    type Repository,
    type Send,
    type Step,
} from '@nightworksio/lunarlight-forge';
import { checked, written } from '@nightworksio/lunarlight-forge/family/answer';
import {
    type SentMembers,
    blank,
    fullSha,
    get,
    githubAlone,
    sealed,
    segment,
    send as post,
} from '@nightworksio/lunarlight-forge/family/ask';
import {
    HEADS,
    type Signed,
    branchNamed,
    checkedPath,
    checkedSigned,
    committed,
    moveFrom,
    moveSettled,
    moveUnsaid,
    readStanding,
    signedOnto,
    standing,
    unnamed,
    utf8,
} from '@nightworksio/lunarlight-forge/family/files';
import { members, needFlag, root, text } from '@nightworksio/lunarlight-forge/family/read';
import { run } from '@nightworksio/lunarlight-http';

import { type Left, landed, writes } from './commit.ts';
import { answered } from './query.ts';

/** The mode of a plain file, which a file GitHub's Git data API writes is. */
const PLAIN = '100644';

/** What a {@link Files} holds: the commit's message, each file it names and whom it names. */
interface Held {
    readonly message: string;
    readonly files: readonly Left[];
    readonly signed: Signed;
}

/**
 * Files as a commit is to leave them, whatever each held before, with the commit's message: what
 * {@link commitAt} and {@link replaceTree} write from a head the caller knows, and
 * {@link foundBranch} makes a branch of.
 *
 * Its JSON shows each file's content by its length alone.
 */
export class Files {
    readonly #held: Held;

    private constructor(held: Held) {
        this.#held = held;
    }

    /** No files yet, to be committed with `message`. */
    static new(message: string): Files {
        return new Files({ message, files: [], signed: {} });
    }

    /** The same files, and one at `path` that holds `content`, a text as UTF-8. */
    hold(path: string, content: Uint8Array | string): Files {
        // Bytes of its own, so what a caller changes in those it handed over is not written.
        const held = typeof content === 'string' ? utf8(content) : content.slice();
        return this.#with({ files: [...this.#held.files, { path, content: held }] });
    }

    /** The same files, and none at `path`. */
    remove(path: string): Files {
        return this.#with({ files: [...this.#held.files, { path, content: undefined }] });
    }

    /**
     * The same files, their commit saying `author` wrote it, in place of the token's account, where
     * the write takes one, as `Change.by` says.
     */
    by(author: Author): Files {
        return this.#with({ signed: { ...this.#held.signed, author } });
    }

    /**
     * The same files, their commit saying `committer` committed it, where the write takes one, as
     * `Change.committedBy` says.
     */
    committedBy(committer: Author): Files {
        return this.#with({ signed: { ...this.#held.signed, committer } });
    }

    /** The same files, with what `changed` holds in place of their own. */
    #with(changed: Partial<Held>): Files {
        return new Files({ ...this.#held, ...changed });
    }

    /**
     * Whom their commit names.
     *
     * @internal
     */
    signed(): Signed {
        return this.#held.signed;
    }

    /** The commit's message. */
    message(): string {
        return this.#held.message;
    }

    /** How many files it names. */
    len(): number {
        return this.#held.files.length;
    }

    /** Whether it names no file. */
    isEmpty(): boolean {
        return this.#held.files.length === 0;
    }

    /**
     * Each file it names.
     *
     * @internal
     */
    left(): readonly Left[] {
        return this.#held.files;
    }

    /** Its message, and each file by its path and its length, or that it is removed. */
    toJSON(): { message: string; files: string[] } {
        return {
            message: this.#held.message,
            files: this.#held.files.map(({ path, content }) =>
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

/**
 * The most bytes of a text written in a tree itself: a longer one is made a blob of its own, so that
 * no one file makes a request of a tree long.
 */
export const MOST_INLINE_TEXT: number = 1 << 20;

/**
 * The most bytes of text one request of a tree writes in it: the files past it go in a tree made on
 * that one, request by request, so a tree of any size is made within what GitHub takes of one
 * request.
 */
export const MOST_TREE_TEXT: number = 4 << 20;

/** The most files one request of a tree names: those past it go in a tree made on that one. */
export const MOST_TREE_ENTRIES = 1_000;

/** A file of a tree: its path, what it holds, and that as a text where it is written as one. */
interface Entry {
    readonly path: string;
    readonly content: Uint8Array;
    readonly inline: string | undefined;
}

/**
 * `content` as a text a tree is written with, where it is one: UTF-8 with no NUL, which not every
 * reader of JSON keeps, and no longer than {@link MOST_INLINE_TEXT}.
 */
function inlined(content: Uint8Array): string | undefined {
    return content.length > MOST_INLINE_TEXT || content.includes(0) ? undefined : textOf(content);
}

/** Each of `files` that holds something, in their order. */
function entriesOf(files: Files): readonly Entry[] {
    return files
        .left()
        .flatMap(({ path, content }) =>
            content === undefined ? [] : [{ path, content, inline: inlined(content) }],
        );
}

/**
 * A file of a tree as a flow makes it: its blob, once that is made, where it is no text. Every blob
 * is made before the first part of the tree, which names it.
 */
interface Made {
    readonly entry: Entry;
    blob: string | null;
}

/** Each of `entries` with no blob made yet, as a flow that starts makes them. */
function unmade(entries: readonly Entry[]): Made[] {
    return entries.map((entry) => ({ entry, blob: null }));
}

/**
 * What is made next of a tree of files alone: the blob of the file of an index, which is no text, or
 * the tree of every file before an index, on the tree made before it where there is one.
 */
type Making =
    | { readonly at: 'blob'; readonly index: number; readonly made: Made }
    | { readonly at: 'tree'; readonly end: number };

/**
 * The request in `repository` that makes the blob of the first of `files`, from `from` on, that is
 * no text, or the first part of their tree where none is left, with each blob made: a file that is
 * text is written in the tree itself, so that text alone is one request, or one for each
 * {@link MOST_TREE_TEXT} of it.
 */
function making(
    repository: Repository,
    files: readonly Made[],
    from: number,
): [Making, HttpRequest] {
    const index = files.findIndex(({ entry }, at) => at >= from && entry.inline === undefined);
    const made = files[index];
    if (made !== undefined) {
        const blob = { content: base64(made.entry.content), encoding: 'base64' };
        return [{ at: 'blob', index, made }, sealed(repository, 'POST', '/git/blobs', blob)];
    }
    const [end, request] = tree(repository, files, 0, undefined);
    return [{ at: 'tree', end }, request];
}

/**
 * The request that makes the tree of `files` from `from` on, as many as one request takes, on the
 * tree `base` where it names one, with each blob made; and the index of the first file it leaves
 * for the next.
 */
function tree(
    repository: Repository,
    files: readonly Made[],
    from: number,
    base: string | undefined,
): [number, HttpRequest] {
    const written: SentMembers[] = [];
    let text = 0;
    let end = from;
    for (const { entry, blob } of files.slice(from)) {
        const { path, content, inline } = entry;
        const more = text + (inline === undefined ? 0 : content.length);
        // A file written in the tree holds at most MOST_INLINE_TEXT, which is less than
        // MOST_TREE_TEXT, so the first file of a part always goes in it.
        if (more > MOST_TREE_TEXT || written.length >= MOST_TREE_ENTRIES) {
            break;
        }
        const held = inline === undefined ? { sha: blob } : { content: inline };
        written.push({ path, mode: PLAIN, type: 'blob', ...held });
        text = more;
        end += 1;
    }
    const body = base === undefined ? { tree: written } : { base_tree: base, tree: written };
    return [end, sealed(repository, 'POST', '/git/trees', body)];
}

/**
 * Where a tree replaced stands: the repository read for its node id, a part of the tree made, the
 * commit made, the branch moved on to a commit, or that move not said to be made and the branch
 * read for what became of it.
 */
type Stage =
    | { readonly at: 'read' }
    | Making
    | { readonly at: 'commit' }
    | { readonly at: 'move'; readonly commit: string }
    | { readonly at: 'unsaid'; readonly commit: string; readonly unsaid: ForgeError };

/**
 * The flow that replaces the whole tree of a GitHub branch in one commit made on the head the
 * caller names: the repository read for its node id, a blob made of each file that is no text, the
 * tree of every file, those that are text written in it, each {@link MOST_TREE_TEXT} of them a
 * request of their own on the tree before, the commit on the head, and the branch moved on to it
 * from that head alone.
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
    readonly #files: Files;
    readonly #entries: readonly Entry[];
    /** Each file, with its blob once it is made where it is no text. */
    #made: readonly Made[] = [];
    /** The repository's node id, which the branch is moved by, read by the first request. */
    #id!: string;
    #stage: Stage = { at: 'read' };

    /** @internal */
    constructor(repository: Repository, branch: string, files: Files, head: string) {
        this.#repository = repository;
        this.#branch = branch;
        this.#head = head;
        this.#files = files;
        this.#entries = entriesOf(files);
    }

    start(): HttpRequest {
        this.#stage = { at: 'read' };
        this.#made = unmade(this.#entries);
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
                this.#id = standing(response).id;
                return this.#making(0);
            case 'blob':
                stage.made.blob = madeIn(response);
                return this.#making(stage.index + 1);
            case 'tree': {
                const made = madeIn(response);
                if (stage.end < this.#made.length) {
                    return this.#tree(stage.end, made);
                }
                this.#stage = { at: 'commit' };
                const body = signedOnto(this.#files.signed(), 'github', {
                    message: this.#files.message(),
                    tree: made,
                    parents: [this.#head],
                });
                return { act: 'send', request: post(this.#repository, '/git/commits', body) };
            }
            case 'commit': {
                const commit = madeIn(response);
                this.#stage = { at: 'move', commit };
                const request = moveFrom(
                    this.#repository,
                    this.#id,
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

    /** The blob of the first file from `from` on that is no text, or the tree where none is left. */
    #making(from: number): Step<Committed> {
        const [next, request] = making(this.#repository, this.#made, from);
        this.#stage = next;
        return { act: 'send', request };
    }

    /** The part of the tree from `from` on, made on the part `base` before it. */
    #tree(from: number, base: string): Step<Committed> {
        const [end, request] = tree(this.#repository, this.#made, from, base);
        this.#stage = { at: 'tree', end };
        return { act: 'send', request };
    }
}

/**
 * Where a branch made from its files stands: GitLab's or Forgejo's repository read, to know it holds
 * no commit, and the one request of the first commit; on GitHub a part of the tree made, the commit
 * made, or the branch made at a commit.
 */
type Founded =
    | { readonly at: 'read' | 'whole' | 'commit' }
    | Making
    | { readonly at: 'reference'; readonly commit: string };

/**
 * The flow that makes a branch with no history, its first commit {@link Files} alone. On GitHub: a
 * blob of each file that is no text, the tree of every file, those that are text written in it, a
 * commit with no parent, and the branch made at it. On GitLab and Forgejo, in a repository that
 * holds no commit: the repository read to know it, and the one request of the first commit, which
 * makes the branch.
 *
 * Of two flows that make one branch on GitHub, one alone makes it, and the other is refused. On
 * GitLab and Forgejo a second that read the repository before the first made its commit writes its
 * own on the branch then there, and is refused where that holds a file it makes. Its requests are
 * not said to be repeatable: sent twice, the branch is there the second time.
 */
export class Founding implements Flow<Committed> {
    readonly #repository: Repository;
    readonly #branch: string;
    readonly #files: Files;
    readonly #entries: readonly Entry[];
    /** Each file, with its blob once it is made where it is no text. */
    #made: readonly Made[] = [];
    #stage: Founded = { at: 'read' };

    /** @internal */
    constructor(repository: Repository, branch: string, files: Files) {
        this.#repository = repository;
        this.#branch = branch;
        this.#files = files;
        this.#entries = entriesOf(files);
    }

    start(): HttpRequest {
        if (this.#repository.forge() !== 'github') {
            this.#stage = { at: 'read' };
            return get(this.#repository, '');
        }
        this.#made = unmade(this.#entries);
        return this.#making(0);
    }

    /**
     * @throws {ForgeError} `conflict` where the branch is there on GitHub; `unsupported` where
     *   GitLab's or Forgejo's repository holds a commit, as neither makes a branch with no history
     *   there; `missing` where the repository is not there; and as the forge refuses a request, or
     *   answers what is not what it made. The branch is made by the last request, so no error
     *   before it made the branch. GitHub makes nothing through its Git data API in a repository
     *   that holds no commit, and refuses it there as the status it answers says
     */
    answer(response: HttpResponse): Step<Committed> {
        const forge = this.#repository.forge();
        const stage = this.#stage;
        switch (stage.at) {
            case 'read':
                if (!emptied(forge, response)) {
                    throw new ForgeError('unsupported');
                }
                this.#stage = { at: 'whole' };
                return { act: 'send', request: this.#whole() };
            case 'whole':
                return { act: 'done', found: committed(forge, written(forge, response)) };
            case 'blob':
                stage.made.blob = madeIn(response);
                return { act: 'send', request: this.#making(stage.index + 1) };
            case 'tree': {
                const made = madeIn(response);
                if (stage.end < this.#made.length) {
                    const [end, request] = tree(this.#repository, this.#made, stage.end, made);
                    this.#stage = { at: 'tree', end };
                    return { act: 'send', request };
                }
                const body = signedOnto(this.#files.signed(), 'github', {
                    message: this.#files.message(),
                    tree: made,
                    parents: [],
                });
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
        const [next, request] = making(this.#repository, this.#made, from);
        this.#stage = next;
        return request;
    }

    /**
     * GitLab's or Forgejo's one request of the first commit, which makes the branch with every
     * file.
     */
    #whole(): HttpRequest {
        const [repository, branch, message] = [
            this.#repository,
            this.#branch,
            this.#files.message(),
        ];
        const signed = this.#files.signed();
        if (repository.forge() === 'gitlab') {
            const actions = this.#entries.map(({ path, content }) => ({
                action: 'create',
                file_path: path,
                content: base64(content),
                encoding: 'base64',
            }));
            const body = signedOnto(signed, 'gitlab', { branch, commit_message: message, actions });
            return sealed(repository, 'POST', '/repository/commits', body);
        }
        const files = this.#entries.map(({ path, content }) => ({
            operation: 'create',
            path,
            content: base64(content),
        }));
        const body = signedOnto(signed, 'forgejo', { branch, message, files });
        return sealed(repository, 'POST', '/contents', body);
    }
}

/**
 * Whether `response` says GitLab's or Forgejo's repository holds no commit, as `forge` describes
 * one: GitLab's project by `empty_repo`, and Forgejo's repository by `empty`.
 *
 * @throws {ForgeError} `missing` where the repository is not there, and as the forge refuses, or
 *   answers what is not a repository
 */
function emptied(forge: Forge, response: HttpResponse): boolean {
    if (response.status === 404) {
        throw new ForgeError('missing');
    }
    const named = forge === 'gitlab' ? 'empty_repo' : 'empty';
    return needFlag(members(root(checked(forge, response))), named);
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
    checkedKnown(branch, files, head);
    githubAlone(repository.forge());
}

/**
 * That `files` can be written on `branch` of any forge, from `head` where the write names one.
 *
 * @throws {ForgeError} as {@link commitAt} says, but on any forge
 */
function checkedKnown(branch: string, files: Files, head?: string): void {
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
 *   neither of whose APIs compares a branch's head before it writes, and where the files name an
 *   author or a committer, which GitHub's GraphQL API does not take
 */
export function commitAt(
    repository: Repository,
    branch: string,
    files: Files,
    head: string,
): CommittingAt {
    checkedFiles(repository, branch, files, head);
    unnamed(files.signed());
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
 * @throws {ForgeError} as {@link commitAt} refuses, but for an author or a committer, which it
 *   names, as `Change.by` is refused; and `empty` where `files` holds none, as GitHub makes no
 *   empty tree
 */
export function replaceTree(
    repository: Repository,
    branch: string,
    files: Files,
    head: string,
): Replacing {
    checkedFiles(repository, branch, files, head);
    checkedSigned(files.signed(), 'github');
    if (files.left().every(({ content }) => content === undefined)) {
        throw new ForgeError('empty');
    }
    return new Replacing(repository, branch, files, head);
}

/**
 * The flow that makes the branch `name` of `repository` with no history, its first commit `files`
 * and nothing else, however many they are, so that the branch appears in one step: on GitHub at the
 * commit of its whole tree, and on GitLab and Forgejo, in a repository that holds no commit, with
 * the one commit of every file.
 *
 * What is published first, such as a site or a dataset, is of any number of files, and a branch
 * made of it part by part would stand half published between the parts. On GitHub the files that
 * are text go in the tree's requests, one for each {@link MOST_TREE_TEXT} of them, each tree made
 * on the one before, and each other file is a blob of its own; the branch is made at the commit of
 * the whole tree, so a first publication that stops leaves no branch behind. GitLab and Forgejo
 * make a branch with no history only as the first commit of a repository that holds none, and
 * there every file goes in the one request of that commit, as a second would publish the first
 * half alone: what one request takes is the operator's to say.
 *
 * The commit names the token's account as its author and its committer, or whom {@link Files.by} and
 * {@link Files.committedBy} name. GitHub signs it only for an app's token, and only where it names
 * neither, where it signs every commit of {@link commitAt}, which names no one but the token's
 * account. GitLab, Forgejo and Gitea sign it with their instance's key where that is set up, and
 * GitLab then refuses an author who is not the token's account.
 *
 * @throws {ForgeError} `bad_name` where `name` is no name git gives a branch; `bad_path` where a path
 *   is not a file's; `empty` where the message is blank or `files` holds none; `too_many` where one
 *   is named twice; and as `Change.by` and `Change.committedBy` are refused
 */
export function foundBranch(repository: Repository, name: string, files: Files): Founding {
    checkedKnown(name, files);
    checkedSigned(files.signed(), repository.forge());
    branchNamed(name);
    if (files.left().every(({ content }) => content === undefined)) {
        throw new ForgeError('empty');
    }
    return new Founding(repository, name, files);
}
