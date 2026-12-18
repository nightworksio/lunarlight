// What was done to an issue or a pull request besides what it says: each label added to it or
// taken off, and each push to a pull request's head.

import {
    type Forge,
    ForgeError,
    Listing,
    type Moment,
    type On,
    type Repository,
} from '@nightworksio/lunarlight-forge';
import { numbered, queried } from '@nightworksio/lunarlight-forge/family/ask';
import { HEADS } from '@nightworksio/lunarlight-forge/family/files';
import { pageSize } from '@nightworksio/lunarlight-forge/family/listing';
import {
    type Members,
    at,
    flag,
    items,
    listed,
    malformed,
    maybe,
    maybeText,
    members,
    number,
    root,
    text,
    textIn,
} from '@nightworksio/lunarlight-forge/family/read';

import { Identified } from './account.ts';
import type { Detailed } from './detail.ts';
import type { Node } from './node.ts';

/** A label added to an issue or a pull request, or taken off it. */
export class LabelEvent {
    readonly #id: number;
    readonly #actor: Identified | undefined;
    readonly #at: Moment;
    readonly #label: string;
    readonly #added: boolean;

    /** @internal */
    constructor(
        id: number,
        actor: Identified | undefined,
        when: Moment,
        label: string,
        added: boolean,
    ) {
        this.#id = id;
        this.#actor = actor;
        this.#at = when;
        this.#label = label;
        this.#added = added;
    }

    /** The forge's number of the event. */
    id(): number {
        return this.#id;
    }

    /** Who added the label or took it off, where the forge names them. */
    actor(): Identified | undefined {
        return this.#actor;
    }

    /** When it was done. */
    at(): Moment {
        return this.#at;
    }

    /** The label's name. */
    label(): string {
        return this.#label;
    }

    /** Whether the label was added, not taken off. */
    added(): boolean {
        return this.#added;
    }
}

/** GitHub's events of a label added and taken off, in this order. */
const LABELED = ['labeled', 'unlabeled'];

/** GitLab's action of a label added. */
const ADD = 'add';

/** GitLab's action of a label taken off. */
const REMOVE = 'remove';

/** Forgejo's kind of a timeline entry of a label added or taken off. */
const LABEL = 'label';

/** What Forgejo's label entry says as its body where the label was added. */
const LABEL_ADDED = '1';

/** The name of the label the object `found` names `label`, where it names one. */
function labelOf(found: Members): string | undefined {
    const label = maybe(found, 'label');
    return label === undefined ? undefined : text(members(label), 'name');
}

/** A label event as each forge writes one, every member read, and whether it is one, and added. */
interface Said {
    readonly id: number;
    readonly actor: Identified | undefined;
    readonly created: string;
    readonly label: string | undefined;
    readonly added: boolean | undefined;
}

/** The label event `node` is, as `forge` writes one, every member it names read. */
function said(forge: Forge, node: Node): Said {
    const found = members(node);
    const id = number(found, 'id');
    switch (forge) {
        case 'github': {
            const event = text(found, 'event');
            return {
                id,
                actor: Identified.maybe(forge, maybe(found, 'actor')),
                created: text(found, 'created_at'),
                label: labelOf(found),
                added: LABELED.includes(event) ? event === LABELED[0] : undefined,
            };
        }
        case 'gitlab': {
            const action = text(found, 'action');
            return {
                id,
                actor: Identified.maybe(forge, maybe(found, 'user')),
                created: text(found, 'created_at'),
                label: labelOf(found),
                added: action === ADD || action === REMOVE ? action === ADD : undefined,
            };
        }
        default: {
            const entry = timeline(found);
            return {
                id,
                actor: entry.user,
                created: entry.created,
                label: entry.label,
                added: entry.kind === LABEL ? entry.body === LABEL_ADDED : undefined,
            };
        }
    }
}

/**
 * The label events one page of `forge`'s lists, and how many it lists: GitHub's events and
 * Forgejo's timeline list other things too, which are passed over, as is an event that names no
 * label.
 */
function labels(forge: Forge, body: string): readonly [readonly LabelEvent[], number] {
    const read = items(root(body)).map((node) => said(forge, node));
    const events = read.flatMap((event) =>
        event.added === undefined || event.label === undefined
            ? []
            : [new LabelEvent(event.id, event.actor, at(event.created), event.label, event.added)],
    );
    return [events, read.length];
}

/** An entry of Forgejo's timeline of an issue or a pull request, every member it names read. */
interface Entry {
    readonly kind: string;
    readonly user: Identified | undefined;
    readonly created: string;
    readonly body: string | undefined;
    readonly label: string | undefined;
}

/** The entry of Forgejo's timeline `found` is, but its id. */
function timeline(found: Members): Entry {
    return {
        kind: text(found, 'type'),
        user: Identified.maybe('forgejo', maybe(found, 'user')),
        created: text(found, 'created_at'),
        body: maybeText(found, 'body'),
        label: labelOf(found),
    };
}

/** A push to a pull request's head. */
export class PushRecord {
    readonly #at: Moment;
    readonly #before: string | undefined;
    readonly #after: string | undefined;
    readonly #forced: boolean | undefined;
    readonly #actor: Identified | undefined;

    /** @internal */
    constructor(
        when: Moment,
        before: string | undefined,
        after: string | undefined,
        forced: boolean | undefined,
        actor: Identified | undefined,
    ) {
        this.#at = when;
        this.#before = before;
        this.#after = after;
        this.#forced = forced;
        this.#actor = actor;
    }

    /** When it was pushed. */
    at(): Moment {
        return this.#at;
    }

    /**
     * The head it moved from, where the forge says: GitHub does, but for the push that made the
     * branch; Forgejo for a forced push alone; GitLab never.
     */
    before(): string | undefined {
        return this.#before;
    }

    /** The head it left, where the forge says. */
    after(): string | undefined {
        return this.#after;
    }

    /** Whether it was forced, where the forge says: GitHub and Forgejo do, GitLab does not. */
    forced(): boolean | undefined {
        return this.#forced;
    }

    /** Who pushed, where the forge names them: GitLab does not. */
    actor(): Identified | undefined {
        return this.#actor;
    }
}

/** What GitHub writes as `before` of a push that made the branch: no commit. */
const NO_COMMIT = '0000000000000000000000000000000000000000';

/** GitHub's kind of activity of a branch deleted, which is no push. */
const DELETION = 'branch_deletion';

/** GitHub's kind of activity of a forced push. */
const FORCE_PUSH = 'force_push';

/** Forgejo's kind of a timeline entry of a push to a pull request's head. */
const PULL_PUSH = 'pull_push';

/** The push GitHub's activity `node` is, where it is one. */
function activity(node: Node): PushRecord | undefined {
    const found = members(node);
    const before = maybeText(found, 'before');
    const after = maybeText(found, 'after');
    const timestamp = text(found, 'timestamp');
    const kind = text(found, 'activity_type');
    const actor = Identified.maybe('github', maybe(found, 'actor'));
    if (kind === DELETION) {
        return undefined;
    }
    const from = before === NO_COMMIT ? undefined : before;
    return new PushRecord(at(timestamp), from, after, kind === FORCE_PUSH, actor);
}

/** The push GitLab's version `node` of a merge request's diff is. */
function version(node: Node): PushRecord {
    const found = members(node);
    const head = maybeText(found, 'head_commit_sha');
    return new PushRecord(at(text(found, 'created_at')), undefined, head, undefined, undefined);
}

/**
 * The push Forgejo's timeline entry `node` is, where it is one. A forced push names the head it
 * moved from and the one it left; any other the commits it brought, oldest first: the last of each
 * is the head it left.
 */
function pullPush(node: Node): PushRecord | undefined {
    const found = members(node);
    number(found, 'id');
    const entry = timeline(found);
    if (entry.kind !== PULL_PUSH) {
        return undefined;
    }
    // A push names what it pushed in its body, as JSON.
    if (entry.body === undefined) {
        throw malformed();
    }
    const pushed = members(root(entry.body));
    const forced = flag(pushed, 'is_force_push');
    const commits = listed(pushed, 'commit_ids').map(textIn);
    const before = forced ? commits[0] : undefined;
    return new PushRecord(at(entry.created), before, commits.at(-1), forced, entry.user);
}

/** The pushes one page of `forge`'s lists, and how many it lists. */
function pushesOn(forge: Forge, body: string): readonly [readonly PushRecord[], number] {
    const nodes = items(root(body));
    const read = {
        github: activity,
        gitlab: version,
        forgejo: pullPush,
    }[forge];
    return [nodes.flatMap((node) => read(node) ?? []), nodes.length];
}

/**
 * The flow that lists the labels added to an issue or a pull request of `repository`, `on`, and
 * taken off it, the oldest first: GitHub's events of the issue, GitLab's resource label events,
 * and the label entries of Forgejo's timeline.
 *
 * @throws {ForgeError} `bad_name` where the number is no whole number of none or more up to
 *   `MOST_NUMBER`
 */
export function labelEvents(repository: Repository, on: On): Listing<LabelEvent> {
    const number = numbered(on.number);
    const kept = on.pull ? 'merge_requests' : 'issues';
    const size = String(pageSize(repository.api()));
    const tail = {
        github: `/issues/${number}/events?per_page=${size}`,
        gitlab: `/${kept}/${number}/resource_label_events?per_page=${size}`,
        forgejo: `/issues/${number}/timeline?limit=${size}`,
    }[repository.forge()];
    return new Listing(repository.api(), repository.url() + tail, labels);
}

/**
 * The flow that lists the pushes to `pull`'s head, a pull request of `repository` read in detail:
 * GitHub's activity of the head's branch in the repository it is in, the newest first; GitLab's
 * versions of the merge request's diff, each the head a push left, the newest first; and the push
 * entries of Forgejo's timeline, the oldest first.
 *
 * @throws {ForgeError} `missing` on GitHub where the pull request names no repository or branch of
 *   its head, as one whose fork is gone; `bad_name` where its number is no whole number of none or
 *   more up to `MOST_NUMBER`, or its branch is too long a name
 */
export function pushes(repository: Repository, pull: Detailed): Listing<PushRecord> {
    const api = repository.api();
    const size = String(pageSize(api));
    const number = numbered(pull.pull().number());
    switch (repository.forge()) {
        case 'github': {
            const path = pull.headRepository();
            const branch = pull.pull().head();
            if (path === undefined || branch === undefined) {
                throw new ForgeError('missing');
            }
            const head = api.repository(path);
            const reference = queried(HEADS.concat(branch));
            const tail = `/activity?ref=${reference}&direction=desc&per_page=${size}`;
            return new Listing(api, head.url() + tail, pushesOn);
        }
        case 'gitlab': {
            const tail = `/merge_requests/${number}/versions?per_page=${size}`;
            return new Listing(api, repository.url() + tail, pushesOn);
        }
        default: {
            const tail = `/issues/${number}/timeline?limit=${size}`;
            return new Listing(api, repository.url() + tail, pushesOn);
        }
    }
}
