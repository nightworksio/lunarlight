// A group of pull requests a merge queue asks the checks of, or is done with, as GitHub's webhook
// delivers it.

import { type Forge, type RepositoryInfo } from '@nightworksio/lunarlight-forge';
import { maybeText, members, needed, text } from '@nightworksio/lunarlight-forge/family/read';
import type { Node } from '@nightworksio/lunarlight-json';

import { type Told, HappenedIn, hubRepository, hubTold } from './delivered.ts';

/** What a reference to a branch starts with. */
const HEADS = 'refs/heads/';

/** What a merge group's event holds. */
interface GroupFields {
    readonly headSha: string;
    readonly headRef: string;
    readonly baseSha: string;
    readonly base: string;
    readonly reason: string | undefined;
}

/**
 * A merge group's event, GitHub's `merge_group`: its queue made a commit of the pull requests it
 * would merge and asks for the checks of it, `checks_requested`, or is done with that commit,
 * `destroyed`, for the {@link MergeGroupEvent.reason} it says.
 */
export class MergeGroupEvent extends HappenedIn {
    readonly #of: GroupFields;

    private constructor(source: RepositoryInfo, told: Told, fields: GroupFields) {
        super(source, told);
        this.#of = fields;
    }

    /**
     * The merge group event GitHub sent as `node`.
     *
     * @internal
     */
    static read(forge: Forge, node: Node): MergeGroupEvent {
        const found = members(node);
        const group = members(needed(found, 'merge_group'));
        const base = text(group, 'base_ref');
        return new MergeGroupEvent(hubRepository(forge, found), hubTold(forge, found), {
            headSha: text(group, 'head_sha'),
            headRef: text(group, 'head_ref'),
            baseSha: text(group, 'base_sha'),
            base: base.startsWith(HEADS) ? base.slice(HEADS.length) : base,
            reason: maybeText(found, 'reason'),
        });
    }

    /** The commit the checks are asked of. */
    headSha(): string {
        return this.#of.headSha;
    }

    /** The reference GitHub keeps that commit at while its queue holds it, in full. */
    headRef(): string {
        return this.#of.headRef;
    }

    /** The commit the group is made on. */
    baseSha(): string {
        return this.#of.baseSha;
    }

    /** The branch it is to be merged into, by its name. */
    base(): string {
        return this.#of.base;
    }

    /**
     * Why the queue is done with it, where it is: `merged`, `invalidated` or `dequeued`, as GitHub
     * writes it.
     */
    reason(): string | undefined {
        return this.#of.reason;
    }
}
