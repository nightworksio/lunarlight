// A GitHub branch moved to any commit, but only from the commit its caller names: the
// compare-and-swap of a branch a caller keeps of its own.
//
// `moveBranch` with `force` moves a branch wherever it is, over whatever another writer moved it to
// since the caller read it. Its REST request has no member a branch is compared by. GitHub's GraphQL
// `updateRefs` has one, `beforeOid`
// (<https://docs.github.com/en/graphql/reference/mutations#updaterefs>), and GitHub compares it as
// it moves the branch, so nothing written in between is lost. GitLab and Forgejo move no branch at
// all.

import {
    type Flow,
    type HttpRequest,
    type HttpResponse,
    type Send,
    type Step,
    run,
} from '@nightworksio/lunarlight-http';

import { ForgeError } from './error.ts';
import { Committed } from './files.ts';
import { moveFrom, moveSettled, moveUnsaid, readStanding, standing } from './moving.ts';
import type { Repository } from './repository.ts';

/**
 * The request a move is at: the read of the branch it moves from, or the move. A name, not a
 * flag, so a stage is one of these two and none other.
 */
type Stage = 'read' | 'move';

/**
 * The flow that moves a GitHub branch from the commit its caller names, to any commit, in two
 * requests of the GraphQL API: one that reads the repository's node id and where the branch is, and
 * one that moves it from that commit alone.
 *
 * Its read may be sent again; its move is not said to be repeatable.
 */
export class MovingFrom implements Flow<Committed> {
    readonly #repository: Repository;
    readonly #branch: string;
    readonly #from: string;
    readonly #to: string;
    /** The answer to the move that did not say it was made, once the branch is read after it. */
    #unsaid: ForgeError | undefined;
    #stage: Stage = 'read';

    /** @internal */
    constructor(repository: Repository, branch: string, from: string, to: string) {
        this.#repository = repository;
        this.#branch = branch;
        this.#from = from;
        this.#to = to;
    }

    start(): HttpRequest {
        this.#stage = 'read';
        this.#unsaid = undefined;
        return readStanding(this.#repository, this.#branch);
    }

    /**
     * An answer to the move that says neither is no proof that the branch did not move, so the
     * branch is read after it: at the commit it was moved to, the move is done; at the commit it
     * was moved from, the answer stands as its error, and the caller reads the branch again to
     * know, as GitHub may answer a read as the branch was before a move it has just made.
     *
     * @throws {ForgeError} `conflict` where the branch is not at the commit named, as it is read or
     *   as GitHub compares it, and `missing` where the repository or the branch is not there;
     *   `declined` where GitHub refuses to move the branch for another reason, such as a rule of
     *   it, saying what GitHub said; and as the forge refuses a request
     */
    answer(response: HttpResponse): Step<Committed> {
        const unsaid = this.#unsaid;
        if (unsaid !== undefined) {
            this.#unsaid = undefined;
            return {
                act: 'done',
                found: new Committed(moveSettled(this.#from, this.#to, unsaid, response)),
            };
        }
        if (this.#stage === 'move') {
            this.#stage = 'read';
            const said = moveUnsaid(response);
            if (said === undefined) {
                return { act: 'done', found: new Committed(this.#to) };
            }
            this.#unsaid = said;
            return { act: 'send', request: readStanding(this.#repository, this.#branch) };
        }
        const { id, at } = standing(response);
        if (at === undefined) {
            throw new ForgeError('missing');
        }
        if (at !== this.#from) {
            throw new ForgeError('conflict');
        }
        this.#stage = 'move';
        const request = moveFrom(this.#repository, id, this.#branch, this.#from, this.#to, true);
        return { act: 'send', request };
    }

    /** What the flow finds, each request sent by `send`, as `run` of the http package finds it. */
    run(send: Send): Promise<Committed> {
        return run(this, send);
    }
}
