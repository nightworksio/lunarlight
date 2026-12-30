// A pull request, or a GitLab merge request, read from the JSON the forge writes it in.

import { upper } from '@nightworksio/lunarlight-shared';
import type { Stamped } from '@nightworksio/lunarlight-http';
import type { Node } from '@nightworksio/lunarlight-json';

import { Account, type Weighed, changed, weighed } from './account.ts';
import type { Forge, State } from './forge.ts';
import type { Moment } from './moment.ts';
import {
    at,
    atAny,
    flag,
    labels,
    malformed,
    maybe,
    maybeText,
    members,
    number,
    root,
    text,
    texts,
    type Members,
} from './read.ts';

/** What a pull request holds. */
interface PullFields {
    readonly number: number;
    readonly title: string;
    readonly body: string | undefined;
    readonly state: State;
    readonly draft: boolean;
    readonly author: Account | undefined;
    readonly base: string | undefined;
    readonly head: string | undefined;
    readonly headSha: string | undefined;
    readonly mergedBy: Account | undefined;
    readonly labels: readonly string[];
    readonly url: string;
    readonly created: Moment;
    readonly updated: Moment | undefined;
    readonly merged: Moment | undefined;
    readonly closed: Moment | undefined;
}

/** What Forgejo's and Gitea's title of a work in progress starts with, in any case, which is how they mark a draft. */
const FORGEJO_DRAFTS = ['WIP:', '[WIP]'];

/** A pull request, or a GitLab merge request, as any of the forges describes it. */
export class PullRequest {
    readonly #of: PullFields;

    private constructor(fields: PullFields) {
        this.#of = fields;
    }

    /**
     * The pull request `node` describes, as `forge` writes one.
     *
     * @internal
     */
    static read(forge: Forge, node: Node): PullRequest {
        return PullRequest.weigh(forge, node)[1];
    }

    /**
     * The pull request `node` describes, as `forge` writes one, as a poll weighs it.
     *
     * @internal
     */
    static weigh(forge: Forge, node: Node): readonly [Stamped, PullRequest] {
        return forge === 'gitlab' ? lab(node) : hub(forge, node);
    }

    /**
     * Each pull request one page of `forge`'s lists, as a poll weighs it.
     *
     * @internal
     */
    static weighed(forge: Forge, body: string): readonly Weighed<PullRequest>[] {
        return weighed(forge, body, (on, node) => PullRequest.weigh(on, node));
    }

    /**
     * The pull request `forge` answered with.
     *
     * @internal
     */
    static one(forge: Forge, body: string): PullRequest {
        return PullRequest.read(forge, root(body));
    }

    /** @internal */
    static of(fields: PullFields): PullRequest {
        return new PullRequest(fields);
    }

    /** Its number in the repository: GitHub's and Forgejo's `number`, GitLab's `iid`. */
    number(): number {
        return this.#of.number;
    }

    /** Its title. */
    title(): string {
        return this.#of.title;
    }

    /** Its text, where it has one. */
    body(): string | undefined {
        return this.#of.body;
    }

    /** Whether it is open, closed, or merged. */
    state(): State {
        return this.#of.state;
    }

    /** Whether it is a draft: as GitHub and GitLab say, and on Forgejo also where its title marks it a work in progress. */
    draft(): boolean {
        return this.#of.draft;
    }

    /** Who opened it, where the forge names them. */
    author(): Account | undefined {
        return this.#of.author;
    }

    /** The branch it is to be merged into. */
    base(): string | undefined {
        return this.#of.base;
    }

    /** The branch it brings. */
    head(): string | undefined {
        return this.#of.head;
    }

    /** The commit at the tip of the branch it brings. */
    headSha(): string | undefined {
        return this.#of.headSha;
    }

    /** Who merged it, where the forge names them. */
    mergedBy(): Account | undefined {
        return this.#of.mergedBy;
    }

    /** The names of its labels. */
    labels(): readonly string[] {
        return this.#of.labels;
    }

    /** Its web page. */
    url(): string {
        return this.#of.url;
    }

    /** When it was opened. */
    created(): Moment {
        return this.#of.created;
    }

    /** When it last changed, where the forge says. */
    updated(): Moment | undefined {
        return this.#of.updated;
    }

    /** When it was merged, where it was. */
    merged(): Moment | undefined {
        return this.#of.merged;
    }

    /** When it was closed, where it was; a merged one too, on the forges that say. */
    closed(): Moment | undefined {
        return this.#of.closed;
    }
}

/**
 * A pull request as GitHub and Forgejo write one, each member read as what it is and nothing of
 * what it says held to more: the shape the crate reads a search's item in before it asks whether it
 * is a pull request.
 */
export interface HubRead {
    readonly number: number;
    readonly title: string;
    readonly body: string | undefined;
    readonly url: string;
    readonly state: string;
    readonly author: Account | undefined;
    readonly draft: boolean;
    readonly merged: boolean;
    readonly mergedAt: string | undefined;
    readonly mergedBy: Account | undefined;
    readonly closed: string | undefined;
    readonly created: string;
    readonly updated: string | undefined;
    readonly labels: string[];
    readonly base: readonly [string, string | undefined] | undefined;
    readonly head: readonly [string, string | undefined] | undefined;
}

/**
 * The pull request `found` describes, as GitHub and Forgejo write one, each member read as what it
 * is.
 *
 * @internal
 */
export function hubRead(forge: Forge, found: Members): HubRead {
    return {
        number: number(found, 'number'),
        title: text(found, 'title'),
        body: maybeText(found, 'body'),
        url: text(found, 'html_url'),
        state: text(found, 'state'),
        author: Account.maybe(forge, maybe(found, 'user')),
        draft: flag(found, 'draft'),
        merged: flag(found, 'merged'),
        mergedAt: maybeText(found, 'merged_at'),
        mergedBy: Account.maybe(forge, maybe(found, 'merged_by')),
        closed: maybeText(found, 'closed_at'),
        created: text(found, 'created_at'),
        updated: maybeText(found, 'updated_at'),
        labels: labels(found),
        base: branch(maybe(found, 'base')),
        head: branch(maybe(found, 'head')),
    };
}

/** A pull request as GitHub and Forgejo write one, as a poll weighs it. */
function hub(forge: Forge, node: Node): readonly [Stamped, PullRequest] {
    const read = hubRead(forge, members(node));
    const { base, head } = read;
    // GitHub's listing says no `merged`, only when it was merged.
    const merged = read.merged || read.mergedAt !== undefined;
    let state: State;
    if (read.state === 'open') {
        state = 'open';
    } else if (read.state === 'closed') {
        state = merged ? 'merged' : 'closed';
    } else {
        throw malformed();
    }
    const title = upper(read.title);
    const marked = forge === 'forgejo' && FORGEJO_DRAFTS.some((mark) => title.startsWith(mark));
    const stamp = changed(read.number, read.created, read.updated);
    const pull = PullRequest.of({
        number: read.number,
        title: read.title,
        body: read.body,
        state,
        draft: read.draft || marked,
        author: read.author,
        base: base?.[0],
        head: head?.[0],
        headSha: head?.[1],
        mergedBy: read.mergedBy,
        labels: read.labels,
        url: read.url,
        created: at(read.created),
        updated: atAny(read.updated),
        merged: atAny(read.mergedAt),
        closed: atAny(read.closed),
    });
    return [stamp, pull];
}

/** A merge request as GitLab writes one, as a poll weighs it. */
function lab(node: Node): readonly [Stamped, PullRequest] {
    const found = members(node);
    const mergeUser = Account.maybe('gitlab', maybe(found, 'merge_user'));
    const mergedBy = Account.maybe('gitlab', maybe(found, 'merged_by'));
    const read = {
        number: number(found, 'iid'),
        title: text(found, 'title'),
        body: maybeText(found, 'description'),
        url: text(found, 'web_url'),
        state: text(found, 'state'),
        author: Account.maybe('gitlab', maybe(found, 'author')),
        draft: flag(found, 'draft'),
        wip: flag(found, 'work_in_progress'),
        mergedAt: maybeText(found, 'merged_at'),
        closed: maybeText(found, 'closed_at'),
        created: text(found, 'created_at'),
        updated: maybeText(found, 'updated_at'),
        head: maybeText(found, 'source_branch'),
        base: maybeText(found, 'target_branch'),
        sha: maybeText(found, 'sha'),
        labels: texts(found, 'labels'),
    };
    let state: State;
    switch (read.state) {
        // Locked is the moment it is merged: it is open until it is.
        case 'opened':
        case 'locked':
            state = 'open';
            break;
        case 'merged':
            state = 'merged';
            break;
        case 'closed':
            state = 'closed';
            break;
        default:
            throw malformed();
    }
    // `work_in_progress` is the name GitLab gave a draft before `draft`; `merge_user` is the name
    // it gives who merged, `merged_by` the one it gave before and still sends.
    const stamp = changed(read.number, read.created, read.updated);
    const pull = PullRequest.of({
        number: read.number,
        title: read.title,
        body: read.body,
        state,
        draft: read.draft || read.wip,
        author: read.author,
        base: read.base,
        head: read.head,
        headSha: read.sha,
        mergedBy: mergeUser ?? mergedBy,
        labels: read.labels,
        url: read.url,
        created: at(read.created),
        updated: atAny(read.updated),
        merged: atAny(read.mergedAt),
        closed: atAny(read.closed),
    });
    return [stamp, pull];
}

/** The branch `node` names, and the commit at its tip, where it names one. */
function branch(node: Node | undefined): readonly [string, string | undefined] | undefined {
    if (node === undefined) {
        return undefined;
    }
    const found = members(node);
    return [text(found, 'ref'), maybeText(found, 'sha')];
}
