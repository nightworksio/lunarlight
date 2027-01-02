// A change written on a GitHub branch through its GraphQL API, in two requests whatever the files
// it writes.
//
// The Git data API writes several files in a request for each blob, then the tree, the commit and
// the move of the branch, after one compare of each file at the head: twice the files and five
// more. The GraphQL API reads the head and every file at it in one query, and
// `createCommitOnBranch` writes them in one mutation that moves the branch from that head alone,
// so a branch that moved on in between is not written over.

import { base64 } from '@nightworksio/lunarlight-encoding';
import {
    type Change,
    Committed,
    type Flow,
    ForgeError,
    type HttpRequest,
    type HttpResponse,
    type Repository,
    type Send,
    type Step,
} from '@nightworksio/lunarlight-forge';
import { declined } from '@nightworksio/lunarlight-forge/family/answer';
import { type SentMembers } from '@nightworksio/lunarlight-forge/family/ask';
import { checkedChange, unnamed } from '@nightworksio/lunarlight-forge/family/files';
import {
    graphqlRequest,
    sealedGraphqlRequest,
} from '@nightworksio/lunarlight-forge/family/graphql';
import { malformed } from '@nightworksio/lunarlight-forge/family/read';
import { run } from '@nightworksio/lunarlight-http';
import { type Json, JsonNumber } from '@nightworksio/lunarlight-json';

import { memberOf } from './member.ts';
import { type Answered, answered, saidBy } from './query.ts';

/** The type of the error GitHub lists where the branch is no longer at the head a commit expects. */
const STALE = 'STALE_DATA';

/** The type of the error GitHub lists where the repository or the branch is not there. */
const NOT_FOUND = 'NOT_FOUND';

/** The mode git gives a symbolic link, 0o120000, written: a blob, but no plain file. */
export const LINK = '40960';

/** The mutation that writes a commit on a branch from the head it expects. */
const MUTATION =
    'mutation($input: CreateCommitOnBranchInput!) { ' +
    'createCommitOnBranch(input: $input) { commit { oid } } }';

/**
 * The flow that writes a `Change` on a GitHub branch as one commit through its GraphQL API: one
 * query reads the branch's head and each file at it, which is compared with what the change
 * expects, and one mutation writes the commit from that head alone.
 *
 * The commit's message is written as GitHub's GraphQL API takes one: its first line as the
 * headline, and what follows the blank line after it, or the line end where there is none, as the
 * body. Each file it makes or replaces is a plain file.
 *
 * Its query may be sent again; its mutation is not said to be repeatable, as one sent twice is
 * refused the second time.
 */
export class CommittingGraphed implements Flow<Committed> {
    readonly #repository: Repository;
    readonly #branch: string;
    readonly #change: Change;
    /** Whether the head was read and the mutation sent, which `start` reads again from. */
    #written: boolean | undefined;

    /** @internal */
    constructor(repository: Repository, branch: string, change: Change) {
        this.#repository = repository;
        this.#branch = branch;
        this.#change = change;
    }

    start(): HttpRequest {
        this.#written = false;
        const path = this.#repository.path();
        let declared = '$owner: String!, $name: String!, $ref: String!';
        let fields = '';
        const variables: Record<string, string> = {
            owner: path.slice(0, path.indexOf('/')),
            name: path.slice(path.indexOf('/') + 1),
            ref: `refs/heads/${this.#branch}`,
        };
        this.#change.files().forEach((file, at) => {
            const alias = String(at);
            declared += `, $p${alias}: String!`;
            fields += ` f${alias}: file(path: $p${alias}) { type mode oid }`;
            variables[`p${alias}`] = file.path;
        });
        const query =
            `query(${declared}) { repository(owner: $owner, name: $name) { ` +
            `ref(qualifiedName: $ref) { target { ... on Commit { oid${fields} } } } } }`;
        return graphqlRequest(this.#repository.api(), query, variables).with({
            repeatable: true,
        });
    }

    /**
     * @throws {ForgeError} `missing` where the repository or the branch is not there; `conflict`
     *   where the branch holds other than the change expects, naming the file that differs, or
     *   moved on from the head read before the commit was written; as a query of the GraphQL API
     *   is refused; `declined` where GitHub shows the token none of the repository or of a file, or
     *   refuses the mutation for any other reason, saying what GitHub said; and `malformed` where it answers no commit and says nothing
     */
    answer(response: HttpResponse): Step<Committed> {
        const given = answered('github', response);
        const data = given.data();
        if (this.#written) {
            return { act: 'done', found: landed(response.status, given) };
        }
        // What GitHub shows the token none of is `null`, as what is not there is, and is not to be
        // taken for it, or a file there would be written over as one made.
        const errors = given.errors();
        if (errors.some((error) => error.kind() !== NOT_FOUND)) {
            throw declined(response.status, saidBy(errors));
        }
        const head = memberOf(memberOf(memberOf(data, 'repository'), 'ref'), 'target');
        const oid = memberOf(head, 'oid');
        if (typeof oid !== 'string') {
            throw new ForgeError('missing');
        }
        this.#change.files().forEach((file, at) => {
            if (!holds(file.revision?.asStr(), memberOf(head, `f${String(at)}`))) {
                throw new ForgeError('conflict', { path: file.path });
            }
        });
        this.#written = true;
        return { act: 'send', request: this.#write(oid) };
    }

    /** What the flow finds, its requests sent by `send`, as `run` of the http package finds it. */
    run(send: Send): Promise<Committed> {
        return run(this, send);
    }

    /** The mutation that writes the change on the branch from `head`. */
    #write(head: string): HttpRequest {
        const change = this.#change;
        return writes(this.#repository, this.#branch, change.message(), head, change.files());
    }
}

/** A file a commit leaves: its path, and what it is to hold, or nothing where it is removed. */
export interface Left {
    readonly path: string;
    readonly content: Uint8Array | undefined;
}

/**
 * The mutation that writes a commit of the message `whole` on `branch` from `head` alone, which
 * leaves `files`.
 *
 * @internal
 */
export function writes(
    repository: Repository,
    branch: string,
    whole: string,
    head: string,
    files: readonly Left[],
): HttpRequest {
    const line = whole.indexOf('\n');
    const message: SentMembers =
        line === -1
            ? { headline: whole }
            : { headline: whole.slice(0, line), body: bodyOf(whole.slice(line + 1)) };
    const additions = files.flatMap(({ path, content }) =>
        content === undefined ? [] : [{ path, contents: base64(content) }],
    );
    const deletions = files.flatMap(({ path, content }) =>
        content === undefined ? [{ path }] : [],
    );
    const input = {
        branch: { repositoryNameWithOwner: repository.path(), branchName: branch },
        message,
        expectedHeadOid: head,
        fileChanges: { additions, deletions },
    };
    return sealedGraphqlRequest(repository.api(), MUTATION, { input });
}

/**
 * The commit GitHub answered `given`, with `status`, that the mutation of {@link writes} made.
 *
 * @internal
 * @throws {ForgeError} `conflict` where the branch is not at the head the mutation expects;
 *   `missing` where the repository or the branch is not there; `declined` where it is refused for
 *   any other reason, saying what GitHub said; and `malformed` where it answers no commit and says
 *   nothing
 */
export function landed(status: number, given: Answered): Committed {
    const made = memberOf(memberOf(given.data(), 'createCommitOnBranch'), 'commit');
    const commit = memberOf(made, 'oid');
    if (typeof commit === 'string') {
        return new Committed(commit);
    }
    const errors = given.errors();
    if (errors.length === 0) {
        throw malformed();
    }
    if (errors.some((error) => error.kind() === STALE)) {
        throw new ForgeError('conflict');
    }
    if (errors.some((error) => error.kind() === NOT_FOUND)) {
        throw new ForgeError('missing');
    }
    throw declined(status, saidBy(errors));
}

/** The body of a message, what follows its first line: the blank line before it left out. */
function bodyOf(rest: string): string {
    return rest.startsWith('\n') ? rest.slice(1) : rest;
}

/**
 * Whether `entry`, what the head holds at a file's path, is what a change that expects `revision`
 * there expects: no file where it expects none, and else a plain file at it.
 */
function holds(revision: string | undefined, entry: Json | undefined): boolean {
    if (revision === undefined) {
        return entry === undefined;
    }
    const mode = memberOf(entry, 'mode');
    return (
        memberOf(entry, 'type') === 'blob' &&
        !(mode instanceof JsonNumber && mode.written === LINK) &&
        memberOf(entry, 'oid') === revision
    );
}

/**
 * The flow that writes `change` on the GitHub branch `branch` as one commit through GitHub's
 * GraphQL API, in two requests whatever the files it writes, each of its files compared with what
 * it expects at the head the commit is written from.
 *
 * @throws {ForgeError} as `Repository.commitFiles` refuses a change, and `unsupported` on GitLab
 *   and Forgejo, whose commits APIs take a change whole, and where the change names an author or a
 *   committer, which GitHub's GraphQL API does not take
 */
export function commitFilesGraphed(
    repository: Repository,
    branch: string,
    change: Change,
): CommittingGraphed {
    checkedChange(branch, change);
    if (repository.forge() !== 'github') {
        throw new ForgeError('unsupported');
    }
    unnamed(change.signed());
    return new CommittingGraphed(repository, branch, change);
}
