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

import {
    type Change,
    type Committed,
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
import { get } from '@nightworksio/lunarlight-forge/family/ask';
import {
    Ladder,
    branchNamed,
    checkedChange,
    committed,
    whole,
} from '@nightworksio/lunarlight-forge/family/files';
import { members, needFlag, root } from '@nightworksio/lunarlight-forge/family/read';

/**
 * Where a branch made with no history stands: on GitHub its commit with no parent made through the
 * Git data API, and the branch made at it; on GitLab and Forgejo the repository read, and the one
 * request that makes the branch with its first commit.
 */
type Stage = 'read' | 'whole' | 'climbing';

/**
 * The flow that makes a branch with no history, its first commit a {@link Change} of files each made
 * where none is: GitHub's Git data API in any repository that holds a commit, and GitLab's commits
 * API or Forgejo's contents API in one that holds none.
 *
 * Of two flows that make one branch, one alone makes it. GitHub refuses the reference of the other,
 * a `conflict`. On GitLab and Forgejo the other's commit is written on the branch the first made,
 * each of its files compared as `Repository.commitFiles` compares one, so it is refused as a
 * conflict where a file it makes is there.
 *
 * Its requests are not said to be repeatable: sent twice, the branch is there the second time.
 */
export class Orphaning implements Flow<Committed> {
    readonly #repository: Repository;
    readonly #branch: string;
    readonly #change: Change;
    #stage: Stage = 'read';
    // GitHub's commit with no parent, which `start` makes anew as every run begins.
    #ladder!: Ladder;

    /**
     * @throws {ForgeError} as `Repository.commitFiles` does; `bad_name` where `branch` is no name
     *   git gives a branch, as `git check-ref-format --branch` holds one, which GitHub would refuse
     *   as it refuses a branch that is there; and `conflict` where `change` replaces or removes a
     *   file, which a branch with no history holds none of
     *
     * @internal
     */
    constructor(repository: Repository, branch: string, change: Change) {
        checkedChange(branch, change);
        branchNamed(branch);
        if (change.files().some(({ word }) => word !== 'create')) {
            throw new ForgeError('conflict');
        }
        this.#repository = repository;
        this.#branch = branch;
        this.#change = change;
    }

    start(): HttpRequest {
        if (this.#repository.forge() === 'github') {
            this.#stage = 'climbing';
            this.#ladder = new Ladder(this.#repository, this.#branch, this.#change, undefined);
            return this.#ladder.first();
        }
        this.#stage = 'read';
        return get(this.#repository, '');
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
                this.#stage = 'whole';
                return {
                    act: 'send',
                    request: whole(this.#repository, this.#branch, this.#change),
                };
            case 'whole':
                return { act: 'done', found: committed(forge, written(forge, response)) };
            default:
                return this.#ladder.answer(response);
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
}

/**
 * The flow that makes the branch `name` of `repository` with no history, its first commit `change`,
 * each of whose files is made where none is: for a caller that keeps what it writes on a branch of
 * its own, apart from the repository's files and workflows.
 *
 * GitHub makes it through its Git data API: a blob of each file, a tree of them alone, a commit with
 * no parent, and the branch made at it, which GitHub refuses where it is there, so of two flows that
 * make one branch one alone makes it. GitLab and Forgejo make a branch with its first commit only in
 * a repository that holds none, through GitLab's commits API and Forgejo's contents API, and the
 * repository is read first to know it holds none; in one that holds a commit, neither API makes a
 * branch with no history.
 *
 * @throws {ForgeError} as `Repository.commitFiles` does; `bad_name` where `name` is no name git
 *   gives a branch, as `git check-ref-format --branch` holds one, which GitHub would refuse as it
 *   refuses a branch that is there; and `conflict` where the change replaces or removes a file,
 *   which a branch with no history holds none of
 */
export function createOrphanBranch(
    repository: Repository,
    name: string,
    change: Change,
): Orphaning {
    return new Orphaning(repository, name, change);
}
