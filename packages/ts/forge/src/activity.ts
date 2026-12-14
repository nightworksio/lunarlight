// What happened in an owner's repositories, as its forge lists it: an organization's or a user's
// events on GitHub, an owner's activity feed on Forgejo, and a user's contribution events on
// GitLab.

import { Stamped } from '@nightworksio/lunarlight-http';
import type { Node } from '@nightworksio/lunarlight-json';

import { Account, type Weighed } from './account.ts';
import { ForgeError } from './error.ts';
import type { Forge } from './forge.ts';
import { Listing } from './listing.ts';
import type { Moment } from './moment.ts';
import type { Owner } from './owner.ts';
import {
    atAny,
    digits,
    given,
    items,
    maybe,
    maybeNumber,
    maybeText,
    members,
    number,
    root,
    text,
} from './read.ts';

/** What an activity holds. */
interface ActivityFields {
    readonly id: number;
    readonly said: string;
    readonly action: string | undefined;
    readonly actor: Account | undefined;
    readonly repository: string | undefined;
    readonly repositoryId: number | undefined;
    readonly reference: string | undefined;
    readonly referenceKind: string | undefined;
    readonly created: Moment | undefined;
}

/** One thing that happened, as an owner's listing names it. */
export class Activity {
    readonly #of: ActivityFields;

    private constructor(fields: ActivityFields) {
        this.#of = fields;
    }

    /**
     * What `node` describes, as `forge` writes it.
     *
     * @internal
     */
    static read(forge: Forge, node: Node): Activity {
        const read = { github: hubEvent, gitlab: labEvent, forgejo: joActivity }[forge];
        return new Activity(read(node));
    }

    /** Its id, which grows with each that happens: a listing reads back to one it read before. */
    id(): number {
        return this.#of.id;
    }

    /**
     * The forge's own word for what happened: GitHub's event type, such as `PushEvent` or
     * `ReleaseEvent`; Forgejo's `op_type`, such as `commit_repo` or `publish_release`; GitLab's
     * `action_name`, such as `pushed to` or `opened`.
     */
    said(): string {
        return this.#of.said;
    }

    /**
     * What the event did, where GitHub's payload says, such as a release `published`, or GitLab's
     * push says, such as `pushed`.
     */
    action(): string | undefined {
        return this.#of.action;
    }

    /** Who did it, where the forge names them. */
    actor(): Account | undefined {
        return this.#of.actor;
    }

    /**
     * The full path of the repository it happened in, where the forge names it: GitHub and Forgejo
     * do, and GitLab names a project by its number alone.
     */
    repository(): string | undefined {
        return this.#of.repository;
    }

    /**
     * The forge's id of the repository it happened in, or GitLab's project's number, which
     * `Api.project` asks it by.
     */
    repositoryId(): number | undefined {
        return this.#of.repositoryId;
    }

    /** The branch or the tag it was of, as the forge writes it, where it names one. */
    reference(): string | undefined {
        return this.#of.reference;
    }

    /**
     * Whether {@link Activity.reference} is a `branch` or a `tag`, where GitHub's payload or
     * GitLab's push says.
     */
    referenceKind(): string | undefined {
        return this.#of.referenceKind;
    }

    /** When it happened. */
    created(): Moment | undefined {
        return this.#of.created;
    }
}

/** What GitHub's payload or GitLab's push says it did: its `action`, `ref` and `ref_type`. */
function done(
    node: Node | undefined,
): readonly [string | undefined, string | undefined, string | undefined] {
    if (node === undefined) {
        return [undefined, undefined, undefined];
    }
    const found = members(node, ['action', 'ref', 'ref_type']);
    return [maybeText(found, 'action'), maybeText(found, 'ref'), maybeText(found, 'ref_type')];
}

/** An event, as GitHub lists it: its id is written as a text of digits. */
function hubEvent(node: Node): ActivityFields {
    const found = members(node, ['id', 'type', 'actor', 'repo', 'payload', 'created_at']);
    const repo = maybe(found, 'repo');
    const named = repo === undefined ? undefined : members(repo, ['id', 'name']);
    const read = {
        id: text(found, 'id'),
        said: text(found, 'type'),
        actor: Account.maybe('github', maybe(found, 'actor')),
        repositoryId: named === undefined ? undefined : number(named, 'id'),
        repository: named === undefined ? undefined : text(named, 'name'),
        payload: done(maybe(found, 'payload')),
        created: maybeText(found, 'created_at'),
    };
    const [action, reference, referenceKind] = read.payload;
    return {
        id: digits(read.id),
        said: read.said,
        action,
        actor: read.actor,
        repository: read.repository,
        repositoryId: read.repositoryId,
        reference,
        referenceKind,
        created: atAny(read.created),
    };
}

/** An activity, as Forgejo's feed lists it. */
function joActivity(node: Node): ActivityFields {
    const found = members(node, [
        'id',
        'op_type',
        'act_user',
        'repo',
        'repo_id',
        'ref_name',
        'created',
    ]);
    const repo = maybe(found, 'repo');
    const named = repo === undefined ? undefined : members(repo, ['full_name']);
    const read = {
        id: number(found, 'id'),
        said: text(found, 'op_type'),
        actor: Account.maybe('forgejo', maybe(found, 'act_user')),
        repository: named === undefined ? undefined : text(named, 'full_name'),
        repositoryId: maybeNumber(found, 'repo_id'),
        reference: maybeText(found, 'ref_name'),
        created: maybeText(found, 'created'),
    };
    return {
        ...read,
        action: undefined,
        reference: given(read.reference),
        referenceKind: undefined,
        created: atAny(read.created),
    };
}

/** An event, as GitLab lists a user's. */
function labEvent(node: Node): ActivityFields {
    const found = members(node, [
        'id',
        'action_name',
        'author',
        'project_id',
        'push_data',
        'created_at',
    ]);
    const read = {
        id: number(found, 'id'),
        said: text(found, 'action_name'),
        actor: Account.maybe('gitlab', maybe(found, 'author')),
        repositoryId: maybeNumber(found, 'project_id'),
        push: done(maybe(found, 'push_data')),
        created: maybeText(found, 'created_at'),
    };
    const [action, reference, referenceKind] = read.push;
    return {
        id: read.id,
        said: read.said,
        action,
        actor: read.actor,
        repository: undefined,
        repositoryId: read.repositoryId,
        reference,
        referenceKind,
        created: atAny(read.created),
    };
}

/**
 * What one page of `forge`'s lists, each weighed as a poll does: by its id alone, as a thing that
 * happened never changes, and GitHub lists one up to hours after it happened, with a time before
 * what a poll read since.
 */
function page(forge: Forge, body: string): readonly Weighed<Activity>[] {
    return items(root(body)).map((node): Weighed<Activity> => {
        const read = Activity.read(forge, node);
        return [new Stamped(String(read.id()), undefined), read];
    });
}

/**
 * The flow that lists what happened in `owner`'s repositories.
 *
 * @internal
 */
export function activity(owner: Owner): Listing<Activity> {
    const forge = owner.forge();
    const size = String(owner.api().readWithin().pageOn(forge));
    let first = `${owner.url()}/events?per_page=${size}`;
    if (forge === 'forgejo') {
        first = `${owner.url()}/activities/feeds?limit=${size}`;
    } else if (forge === 'gitlab' && owner.kind() !== 'user') {
        throw new ForgeError('unsupported');
    }
    return Listing.weighing(owner.api(), first, page);
}
