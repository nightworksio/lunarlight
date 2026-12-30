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
//
// A caller that makes its branch on its first write ensures it: the branch is read, and made where
// it is not, a make refused as another's taken for the branch there where a second read finds it.

import {
    type Branch,
    type Change,
    type Committed,
    type Flow,
    ForgeError,
    type Get,
    type HttpRequest,
    type HttpResponse,
    type Repository,
    type Send,
    type Step,
} from '@nightworksio/lunarlight-forge';
import { checked, written } from '@nightworksio/lunarlight-forge/family/answer';
import { get } from '@nightworksio/lunarlight-forge/family/ask';
import {
    Ladder,
    branchNamed,
    checkedChange,
    checkedSigned,
    committed,
    whole,
} from '@nightworksio/lunarlight-forge/family/files';
import { members, needFlag, root } from '@nightworksio/lunarlight-forge/family/read';
import { run } from '@nightworksio/lunarlight-http';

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
        checkedSigned(change.signed(), repository.forge());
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

/** What an {@link Ensuring} came to: the branch, where it was there, or the first commit it made. */
export class Ensured {
    readonly #branch: Branch | undefined;
    readonly #committed: Committed | undefined;

    private constructor(branch: Branch | undefined, committed: Committed | undefined) {
        this.#branch = branch;
        this.#committed = committed;
    }

    /**
     * The branch there: before the flow asked, or made by another between the flow's read of it and
     * its own make.
     *
     * @internal
     */
    static there(branch: Branch): Ensured {
        return new Ensured(branch, undefined);
    }

    /**
     * The branch the flow made, with its first commit.
     *
     * @internal
     */
    static made(committed: Committed): Ensured {
        return new Ensured(undefined, committed);
    }

    /** What was done, as each language writes it: `there` or `made`. */
    name(): 'there' | 'made' {
        return this.#branch === undefined ? 'made' : 'there';
    }

    /** The branch, where it was there. */
    branch(): Branch | undefined {
        return this.#branch;
    }

    /** The first commit of the branch the flow made, where it made it. */
    committed(): Committed | undefined {
        return this.#committed;
    }
}

/**
 * Where a branch ensured stands: read to know it is there, made where it was not, or read again
 * where its make was refused as one another may have made first.
 */
type Ensure = 'read' | 'make' | 'again';

/**
 * The flow that makes sure a branch with no history is there: it reads the branch, and makes it as
 * {@link Orphaning} does where it is not, for a caller that keeps what it writes on a branch of its
 * own and makes the branch on its first write.
 *
 * Of two flows that make one branch, one alone makes it, and the other is refused: GitHub refuses
 * its reference as a `conflict`, and GitLab and Forgejo, which make a branch with no history only in
 * a repository that holds no commit, refuse it as `unsupported` once the other's first commit is
 * there, or as a conflict where it writes a file the other made. Either is taken for the branch
 * there where a second read of it finds it.
 */
export class Ensuring implements Flow<Ensured> {
    readonly #read: Get<Branch>;
    readonly #make: Orphaning;
    #stage: Ensure = 'read';
    // The refusal of the make, which the flow refuses with where the second read finds no branch.
    #refused!: ForgeError;

    /**
     * @throws {ForgeError} as {@link createOrphanBranch} does
     *
     * @internal
     */
    constructor(repository: Repository, name: string, change: Change) {
        this.#make = new Orphaning(repository, name, change);
        this.#read = repository.branch(name);
    }

    start(): HttpRequest {
        this.#stage = 'read';
        return this.#read.start();
    }

    /**
     * @throws {ForgeError} as {@link Orphaning} does, but for a `conflict` or `unsupported` where a
     *   second read finds the branch there. GitHub may answer a read of a branch just made as
     *   though it were not there, so a conflict refused there may pass once the branch is read.
     */
    answer(response: HttpResponse): Step<Ensured> {
        switch (this.#stage) {
            case 'read': {
                const branch = this.#read.found(response);
                if (branch !== undefined) {
                    return { act: 'done', found: Ensured.there(branch) };
                }
                this.#stage = 'make';
                return { act: 'send', request: this.#make.start() };
            }
            case 'make':
                return this.#made(response);
            default: {
                const branch = this.#read.found(response);
                if (branch === undefined) {
                    throw this.#refused;
                }
                return { act: 'done', found: Ensured.there(branch) };
            }
        }
    }

    /** What the flow finds, each request sent by `send`, as `run` of the http package finds it. */
    run(send: Send): Promise<Ensured> {
        return run(this, send);
    }

    /** The step after `response` to a request of the make. */
    #made(response: HttpResponse): Step<Ensured> {
        let step: Step<Committed>;
        try {
            step = this.#make.answer(response);
        } catch (error) {
            if (
                error instanceof ForgeError &&
                (error.kind === 'conflict' || error.kind === 'unsupported')
            ) {
                this.#refused = error;
                this.#stage = 'again';
                return { act: 'send', request: this.#read.start() };
            }
            throw error;
        }
        return step.act === 'send' ? step : { act: 'done', found: Ensured.made(step.found) };
    }
}

/**
 * The flow that makes sure the branch `name` of `repository` is there: it reads it, and where it is
 * not, makes it with no history, its first commit `change`, as {@link createOrphanBranch} makes one.
 *
 * @throws {ForgeError} as {@link createOrphanBranch} does
 */
export function ensureOrphanBranch(repository: Repository, name: string, change: Change): Ensuring {
    return new Ensuring(repository, name, change);
}
