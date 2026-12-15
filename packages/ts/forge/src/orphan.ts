// A branch made with no history: its first commit, of files each made where none is, with no
// parent, so none of the repository's other files or workflows ride on it.
//
// GitHub makes one through its Git data API: a commit with no parents is a root commit ("If omitted
// or empty, the commit will be written as a root commit",
// https://docs.github.com/en/rest/git/commits#create-a-commit), and the branch is a reference made
// at it (https://docs.github.com/en/rest/git/refs#create-a-reference), which GitHub refuses where
// it is there. GitLab and Forgejo make a new branch only from a commit: GitLab's commits API takes
// "either `start_branch` or `start_sha`" to make one
// (https://docs.gitlab.com/api/commits/#create-a-commit-with-multiple-files-and-actions), and
// Forgejo's `new_branch` "will make a new branch from `branch`" (`ChangeFilesOptions` and
// `CreateFileOptions` of https://codeberg.org/api/swagger). Each makes the branch with its first
// commit only in a repository that has none, which its repository says it is: GitLab's project by
// `empty_repo` (https://docs.gitlab.com/api/projects/) and Forgejo's repository by `empty`.

import { base64 } from '@nightworksio/lunarlight-bytes';
import {
    type Flow,
    type HttpRequest,
    type HttpResponse,
    type Send,
    type Step,
    run,
} from '@nightworksio/lunarlight-http';
import { Secret } from '@nightworksio/lunarlight-secret';

import { checked, written } from './answer.ts';
import { type Members, bodyOf } from './body.ts';
import { HEADS } from './branch.ts';
import { ForgeError } from './error.ts';
import { type Change, Committed, PLAIN, committed, shaOf, whole } from './files.ts';
import { members, needFlag, root } from './read.ts';
import type { Repository } from './repository.ts';

/**
 * Where a branch made with no history stands: on GitHub each blob made, the tree, the commit with
 * no parent, and the branch made at it; on GitLab and Forgejo the repository read, and the one
 * request that makes the branch with its first commit.
 */
type Stage = 'read' | 'whole' | 'blob' | 'tree' | 'commit' | 'made';

/**
 * The flow that makes a branch with no history, its first commit a {@link Change} of files each made
 * where none is: GitHub's Git data API in any repository that holds a commit, and GitLab's commits
 * API or Forgejo's contents API in one that holds none.
 *
 * Of two flows that make one branch, one alone makes it. GitHub refuses the reference of the other,
 * a `conflict`. On GitLab and Forgejo the other's commit is written on the branch the first made,
 * each of its files compared as {@link Repository.commitFiles} compares one, so it is refused as a
 * conflict where a file it makes is there.
 *
 * Its requests are not said to be repeatable: sent twice, the branch is there the second time.
 */
export class Orphaning implements Flow<Committed> {
    readonly #repository: Repository;
    readonly #branch: string;
    readonly #change: Change;
    #stage: Stage = 'read';
    #at = 0;
    // The tree and the commit made, each read from an answer before a later request sends it; and
    // the entry of the tree of each file, with the blob made of it, which `start` empties as every
    // run begins.
    #tree!: string;
    #commit!: string;
    #entries: Members[] = [];

    /** @internal */
    constructor(repository: Repository, branch: string, change: Change) {
        this.#repository = repository;
        this.#branch = branch;
        this.#change = change;
    }

    start(): HttpRequest {
        this.#stage = this.#repository.forge() === 'github' ? 'blob' : 'read';
        this.#at = 0;
        this.#entries = [];
        return this.#request();
    }

    /**
     * @throws {ForgeError} `conflict` where the branch is there on GitHub, or on GitLab and Forgejo
     *   holds a file the change makes; `unsupported` where GitLab's or Forgejo's repository holds a
     *   commit, as neither makes a branch with no history there; `missing` where the repository is
     *   not there; and as the forge refuses, or answers what is not what it made. GitHub makes no
     *   reference in a repository that holds no commit ("You are unable to create new references
     *   for empty repositories"), and refuses its Git data API there as the status it answers says.
     */
    answer(response: HttpResponse): Step<Committed> {
        const forge = this.#repository.forge();
        switch (this.#stage) {
            case 'read':
                if (response.status === 404) {
                    throw new ForgeError('missing');
                }
                if (!needFlag(members(root(checked(forge, response))), this.#emptyNamed())) {
                    throw new ForgeError('unsupported');
                }
                return this.#go('whole', 0);
            case 'whole':
                return { act: 'done', found: committed(forge, written(forge, response)) };
            case 'blob': {
                // Every file a branch with no history is made of has a blob.
                const { path } = this.#change.files()[this.#at] as { readonly path: string };
                const sha = shaOf(checked(forge, response));
                this.#entries.push({ path, mode: PLAIN, type: 'blob', sha });
                const next = this.#at + 1;
                return next < this.#change.len() ? this.#go('blob', next) : this.#go('tree', 0);
            }
            case 'tree':
                this.#tree = shaOf(checked(forge, response));
                return this.#go('commit', 0);
            case 'commit':
                this.#commit = shaOf(checked(forge, response));
                return this.#go('made', 0);
            default:
                written(forge, response);
                return { act: 'done', found: new Committed(this.#commit) };
        }
    }

    /** What the flow finds, each request sent by `send`, as `run` of the http package finds it. */
    run(send: Send): Promise<Committed> {
        return run(this, send);
    }

    /** What the forge's repository names whether it holds no commit by: GitLab's and Forgejo's. */
    #emptyNamed(): string {
        return this.#repository.forge() === 'gitlab' ? 'empty_repo' : 'empty';
    }

    /** The request of `stage`, of the file of index `at`, which is where the flow stands after it. */
    #go(stage: Stage, at: number): Step<Committed> {
        this.#stage = stage;
        this.#at = at;
        return { act: 'send', request: this.#request() };
    }

    /** The request the stage the flow stands at sends. */
    #request(): HttpRequest {
        const files = this.#change.files();
        switch (this.#stage) {
            case 'read':
                return this.#repository.api().request('GET', this.#repository.url());
            case 'whole':
                return whole(this.#repository, this.#branch, this.#change);
            case 'blob': {
                // Every file a branch with no history is made of is made, with its content.
                const { content } = files[this.#at] as { readonly content: Uint8Array };
                const body = { content: base64(content), encoding: 'base64' };
                return this.#post('/git/blobs', Secret.of(bodyOf(body)));
            }
            case 'tree':
                return this.#post('/git/trees', bodyOf({ tree: this.#entries }));
            case 'commit':
                return this.#post(
                    '/git/commits',
                    bodyOf({ message: this.#change.message(), tree: this.#tree, parents: [] }),
                );
            default:
                return this.#post(
                    '/git/refs',
                    bodyOf({ ref: HEADS + this.#branch, sha: this.#commit }),
                );
        }
    }

    /** A request sending `body` to `tail` below the repository. */
    #post(tail: string, body: string | Secret): HttpRequest {
        return this.#repository.api().request('POST', this.#repository.url() + tail, body);
    }
}
