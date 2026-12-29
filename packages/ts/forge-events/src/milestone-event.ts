// A milestone opened, edited, closed, reopened or deleted, as a webhook delivers it.

import { type Forge, Milestone, type RepositoryInfo } from '@nightworksio/lunarlight-forge';
import {
    labInfo,
    maybe,
    maybeText,
    members,
    needed,
} from '@nightworksio/lunarlight-forge/family/read';
import type { Node } from '@nightworksio/lunarlight-json';

import { Happened, type Told, hubRepository, hubTold } from './delivered.ts';

/**
 * What a milestone event did, as each forge's actions are read into one: opened it (`opened`:
 * GitHub's `created`, GitLab's `create`); edited it (`edited`, GitHub's, as GitLab sends no such
 * event); closed it (`closed`: `closed`, GitLab's `close`); reopened it (`reopened`: GitHub's
 * `opened` of one that was closed, GitLab's `reopen`); deleted it (`deleted`: `deleted`, GitLab's
 * `delete`); or anything else (`other`), which the event's {@link MilestoneEvent.said} names.
 */
export type MilestoneAction = 'opened' | 'edited' | 'closed' | 'reopened' | 'deleted' | 'other';

/** Every milestone action, in the order Rust lists them. */
export const MILESTONE_ACTIONS: readonly MilestoneAction[] = [
    'opened',
    'edited',
    'closed',
    'reopened',
    'deleted',
    'other',
];

/** GitHub's words for the actions, each with the action it names. */
const GITHUB_ACTIONS: ReadonlyMap<string, MilestoneAction> = new Map<string, MilestoneAction>([
    ['created', 'opened'],
    ['edited', 'edited'],
    ['closed', 'closed'],
    ['opened', 'reopened'],
    ['deleted', 'deleted'],
]);

/** GitLab's words for the actions, each with the action it names. */
const GITLAB_ACTIONS: ReadonlyMap<string, MilestoneAction> = new Map<string, MilestoneAction>([
    ['create', 'opened'],
    ['close', 'closed'],
    ['reopen', 'reopened'],
    ['delete', 'deleted'],
]);

/** A milestone event, as GitHub or GitLab describes it. Forgejo sends none. */
export class MilestoneEvent extends Happened {
    readonly #source: RepositoryInfo | undefined;
    readonly #action: MilestoneAction;
    readonly #milestone: Milestone;

    private constructor(
        source: RepositoryInfo | undefined,
        told: Told,
        action: MilestoneAction | undefined,
        milestone: Milestone,
    ) {
        super(told);
        this.#source = source;
        this.#action = action ?? 'other';
        this.#milestone = milestone;
    }

    /**
     * The milestone event `forge` sent as `node`.
     *
     * @internal
     */
    static read(forge: Forge, node: Node): MilestoneEvent {
        const found = members(node);
        if (forge === 'gitlab') {
            const said = maybeText(found, 'action') ?? '';
            const project = maybe(found, 'project');
            return new MilestoneEvent(
                project === undefined ? undefined : labInfo(project),
                { said, actor: undefined },
                GITLAB_ACTIONS.get(said),
                Milestone.read(forge, needed(found, 'object_attributes')),
            );
        }
        const told = hubTold(forge, found);
        return new MilestoneEvent(
            hubRepository(forge, found),
            told,
            GITHUB_ACTIONS.get(told.said),
            Milestone.read(forge, needed(found, 'milestone')),
        );
    }

    /**
     * The repository the milestone is of, as the delivery describes it: none where it is a GitLab
     * group's, whose id the milestone's {@link Milestone.group} is.
     */
    source(): RepositoryInfo | undefined {
        return this.#source;
    }

    /** What it did to the milestone. */
    action(): MilestoneAction {
        return this.#action;
    }

    /** The milestone, as it is after the event. GitLab's hook names no page of it. */
    milestone(): Milestone {
        return this.#milestone;
    }
}
