// A pull request merged by the method a caller names, at the head it saw, and its branch brought up
// to date with its base.

import { lower } from '@nightworksio/lunarlight-shared';
import {
    type Flow,
    type Forge,
    ForgeError,
    type HttpRequest,
    type HttpResponse,
    type Kind,
    type MergeMethod,
    type Repository,
    type Send,
    type Step,
} from '@nightworksio/lunarlight-forge';
import { checked, checkedBody, refused } from '@nightworksio/lunarlight-forge/family/answer';
import { type Sent, fullSha, numbered, put, send } from '@nightworksio/lunarlight-forge/family/ask';
import { maybeText, members, root } from '@nightworksio/lunarlight-forge/family/read';
import { run } from '@nightworksio/lunarlight-http';

/** Every method a pull request is merged by, in the order Rust lists them. */
export const MERGE_METHODS: readonly MergeMethod[] = ['merge', 'squash', 'rebase', 'fast_forward'];

/**
 * The method as GitHub's `merge_method` and, where `forgejo`, Forgejo's `Do` name it, where the
 * forge's merge takes it by name: GitLab's takes none.
 */
function methodNamed(method: MergeMethod, forgejo: boolean): string | undefined {
    if (method === 'fast_forward') {
        return forgejo ? 'fast-forward-only' : undefined;
    }
    return method;
}

/** What a merge holds. */
interface MergeFields {
    readonly method: MergeMethod;
    readonly head: string;
    readonly title: string | undefined;
    readonly message: string | undefined;
}

/**
 * A merge a caller asks for: by which method, at which head, and with the title and message of the
 * commit it makes, where it gives them.
 */
export class Merge {
    #of: MergeFields;

    /**
     * The merge by `method` of a pull request whose head is `head`, the full sha the caller saw:
     * the forge refuses it where the branch has moved on since.
     */
    constructor(method: MergeMethod, head: string) {
        this.#of = { method, head, title: undefined, message: undefined };
    }

    /** The same merge, its commit titled `title`. */
    title(title: string): Merge {
        return this.#with({ title });
    }

    /** The same merge, its commit's message below its title `message`. */
    message(message: string): Merge {
        return this.#with({ message });
    }

    /** @internal */
    get asked(): MergeFields {
        return this.#of;
    }

    /** The same merge, with `changed` in place of what it held. */
    #with(changed: Partial<MergeFields>): Merge {
        const merge = new Merge(this.#of.method, this.#of.head);
        merge.#of = { ...this.#of, ...changed };
        return merge;
    }
}

/**
 * The commit's message as GitLab takes it, its title and its message in one, parted by a blank
 * line, where either is given.
 */
function wholeMessage(merge: MergeFields): string | undefined {
    const { title, message } = merge;
    if (title !== undefined && message !== undefined) {
        return `${title}\n\n${message}`;
    }
    return title ?? message;
}

/** What a merge came to: the commit it made, where the forge says. */
export class Merged {
    readonly #sha: string | undefined;

    /** @internal */
    constructor(sha: string | undefined) {
        this.#sha = sha;
    }

    /**
     * The commit the merge left the base at: GitHub's `sha`, and GitLab's merge commit, or else its
     * squashed commit. Forgejo answers nothing of it, and GitLab none where it moved the base on to
     * the head.
     */
    sha(): string | undefined {
        return this.#sha;
    }
}

/** An error of `kind`, of the status `response` answered, with what the forge said of it. */
function reasoned(kind: Kind, forge: Forge, response: HttpResponse): ForgeError {
    return new ForgeError(kind, {
        status: response.status,
        answered: refused(forge, response).answered,
    });
}

/** The status each forge answers where the head has moved on from the one named. */
const CONFLICT = 409;

/** The status each forge answers a merge it cannot make as the pull request stands. */
const METHOD_NOT_ALLOWED = 405;

/** The status GitLab answers a merge it cannot make as the merge request stands, as a conflict. */
const NOT_ACCEPTABLE = 406;

/** The status of a pull request that is not there, or that the token may not see. */
const NOT_FOUND = 404;

/** The status GitHub refuses an update with, where it conflicts and where the head moved on. */
const UNPROCESSABLE = 422;

/** What GitHub says of an update it refused where the branch conflicts with its base. */
const CONFLICTING = 'conflict';

/** Whether GitHub said, in `said`, that the branch conflicts with its base. */
function conflicting(said: string | undefined): boolean {
    return said !== undefined && lower(said).includes(CONFLICTING);
}

/**
 * The flow that merges a pull request, and reads what the merge came to.
 *
 * Its request is not said to be repeatable: a merge sent twice may be refused the second time as
 * merged already.
 */
export class Merging implements Flow<Merged> {
    readonly #forge: Forge;
    readonly #request: HttpRequest;

    /** @internal */
    constructor(forge: Forge, request: HttpRequest) {
        this.#forge = forge;
        this.#request = request;
    }

    start(): HttpRequest {
        return this.#request;
    }

    /**
     * @throws {ForgeError} `conflict` where the head has moved on from the one named, as each forge
     *   answers with `409`; `declined` where the forge cannot merge the pull request as it stands,
     *   a draft, closed, conflicting or held by its branch's rules, as each answers with `405`, and
     *   GitLab too with `406`, each with what the forge said of why; `missing` where there is no
     *   such pull request, or the token may not see it; and as the forge refuses otherwise
     */
    answer(response: HttpResponse): Step<Merged> {
        const forge = this.#forge;
        const { status } = response;
        if (status === CONFLICT) {
            throw reasoned('conflict', forge, response);
        }
        if (status === METHOD_NOT_ALLOWED || (forge === 'gitlab' && status === NOT_ACCEPTABLE)) {
            throw reasoned('declined', forge, response);
        }
        if (status === NOT_FOUND) {
            throw reasoned('missing', forge, response);
        }
        // Forgejo answers a merge with no body.
        if (forge === 'forgejo') {
            checkedBody(forge, response);
            return { act: 'done', found: new Merged(undefined) };
        }
        const found = members(root(checked(forge, response)));
        if (forge === 'github') {
            return { act: 'done', found: new Merged(maybeText(found, 'sha')) };
        }
        const merge = maybeText(found, 'merge_commit_sha');
        const squash = maybeText(found, 'squash_commit_sha');
        return { act: 'done', found: new Merged(merge ?? squash) };
    }

    /** What the flow finds, each request sent by `send`, as `run` of the http package finds it. */
    run(send: Send): Promise<Merged> {
        return run(this, send);
    }
}

/**
 * How a pull request's branch is brought up to date with its base: `merge`, the base merged into
 * it, GitHub's and Forgejo's; and `rebase`, it rebased onto the base, GitLab's and Forgejo's.
 */
export type Update = 'merge' | 'rebase';

/** Every way, in the order Rust lists them. */
export const UPDATES: readonly Update[] = ['merge', 'rebase'];

/**
 * The flow that brings a pull request's branch up to date with its base, and reads only whether the
 * forge took it: GitHub and GitLab do it after they answer, so a caller reads the pull request
 * again to see it done.
 *
 * Its request is not said to be repeatable: an update sent twice may merge or rebase twice.
 */
export class Updating implements Flow<undefined> {
    readonly #forge: Forge;
    readonly #request: HttpRequest;

    /** @internal */
    constructor(forge: Forge, request: HttpRequest) {
        this.#forge = forge;
        this.#request = request;
    }

    start(): HttpRequest {
        return this.#request;
    }

    /**
     * @throws {ForgeError} `conflict` where the branch conflicts with its base: GitHub's `422` that
     *   says so, and Forgejo's `409`; `missing` where there is no such pull request, or the token
     *   may not see it; and as the forge refuses otherwise, GitHub's `422` too where the head has
     *   moved on from the one named
     */
    answer(response: HttpResponse): Step<undefined> {
        const forge = this.#forge;
        const { status } = response;
        const conflict =
            (forge === 'forgejo' && status === CONFLICT) ||
            (forge === 'github' &&
                status === UNPROCESSABLE &&
                conflicting(refused(forge, response).answered));
        if (conflict) {
            throw reasoned('conflict', forge, response);
        }
        if (status === NOT_FOUND) {
            throw reasoned('missing', forge, response);
        }
        checkedBody(forge, response);
        return { act: 'done', found: undefined };
    }

    /** What the flow finds, each request sent by `send`, as `run` of the http package finds it. */
    run(send: Send): Promise<undefined> {
        return run(this, send);
    }
}

/**
 * The flow that merges `repository`'s pull request `number` as `merge` asks, on the condition that
 * its head is the one `merge` names: GitHub's and Forgejo's merge by the method's name, and
 * GitLab's, which merges by the method its project is set to, squashed where it is asked to squash.
 * Where the merge names a title or a message, GitLab takes them as one message, parted by a blank
 * line.
 *
 * @throws {ForgeError} `unsupported` where the forge has no merge by the method: `fast_forward` but
 *   on Forgejo, and `rebase` on GitLab, whose project's setting decides it; and `bad_name` where
 *   `number` is no whole number of none or more up to `MOST_NUMBER`, or the head is not a full sha
 *   in lower case
 */
export function merge(repository: Repository, number: number, asking: Merge): Merging {
    const named = numbered(number);
    const asked = asking.asked;
    if (!fullSha(asked.head)) {
        throw new ForgeError('bad_name');
    }
    const forge = repository.forge();
    if (forge === 'gitlab') {
        return new Merging(
            forge,
            put(repository, `/merge_requests/${named}/merge`, labMerge(asked)),
        );
    }
    const github = forge === 'github';
    const body = hubMerge(asked, github);
    const tail = `/pulls/${named}/merge`;
    return new Merging(forge, github ? put(repository, tail, body) : send(repository, tail, body));
}

/**
 * The body of GitLab's merge of `asked`, which merges by the method its project is set to, squashed
 * where it is asked to squash.
 *
 * @throws {ForgeError} `unsupported` where `asked` merges by another method than a merge or a
 *   squash
 */
function labMerge(asked: MergeFields): Record<string, Sent> {
    if (asked.method !== 'merge' && asked.method !== 'squash') {
        throw new ForgeError('unsupported');
    }
    const squash = asked.method === 'squash';
    const body: Record<string, Sent> = { sha: asked.head, squash };
    const message = wholeMessage(asked);
    if (message !== undefined) {
        body[squash ? 'squash_commit_message' : 'merge_commit_message'] = message;
    }
    return body;
}

/**
 * The body of GitHub's merge of `asked` where `github`, and of Forgejo's where not, each with its
 * own names for the head, the method, the title and the message.
 *
 * @throws {ForgeError} `unsupported` where the forge has no merge by the method `asked` names
 */
function hubMerge(asked: MergeFields, github: boolean): Record<string, Sent> {
    const method = methodNamed(asked.method, !github);
    if (method === undefined) {
        throw new ForgeError('unsupported');
    }
    const body: Record<string, Sent> = {
        [github ? 'sha' : 'head_commit_id']: asked.head,
        [github ? 'merge_method' : 'Do']: method,
    };
    if (asked.title !== undefined) {
        body[github ? 'commit_title' : 'MergeTitleField'] = asked.title;
    }
    if (asked.message !== undefined) {
        body[github ? 'commit_message' : 'MergeMessageField'] = asked.message;
    }
    return body;
}

/**
 * The flow that brings the branch of `repository`'s pull request `number` up to date with its base
 * as `update` says, where its head is `head`, the full sha the caller saw: GitHub's update of the
 * branch, which merges the base into it and is refused where the head has moved on; GitLab's
 * rebase; and Forgejo's update, by merge or by rebase. GitLab and Forgejo name no head to hold it
 * to, so `head` is held to alone on GitHub.
 *
 * @throws {ForgeError} `unsupported` where the forge has no update of the kind: `rebase` on GitHub
 *   and `merge` on GitLab; and `bad_name` where `number` is no whole number of none or more up to
 *   `MOST_NUMBER`, or `head` is not a full sha in lower case
 */
export function updateBranch(
    repository: Repository,
    number: number,
    update: Update,
    head: string,
): Updating {
    const named = numbered(number);
    if (!fullSha(head)) {
        throw new ForgeError('bad_name');
    }
    const forge = repository.forge();
    const api = repository.api();
    const below = repository.url();
    if (forge === 'forgejo') {
        const url = `${below}/pulls/${named}/update?style=${update}`;
        return new Updating(forge, api.request('POST', url));
    }
    if (forge === 'github' && update === 'merge') {
        const tail = `/pulls/${named}/update-branch`;
        return new Updating(forge, put(repository, tail, { expected_head_sha: head }));
    }
    if (forge === 'gitlab' && update === 'rebase') {
        const url = `${below}/merge_requests/${named}/rebase`;
        return new Updating(forge, api.request('PUT', url));
    }
    throw new ForgeError('unsupported');
}
