// An issue opened, edited, closed, reopened or deleted, as a webhook delivers it.

import type { Node } from '@nightworksio/lunarlight-json';

import type { Forge, State } from './forge.ts';
import { Issue } from './items.ts';
import {
    flag,
    hookAt,
    hookAtAny,
    hubRepository,
    labProject,
    listed,
    malformed,
    maybeText,
    members,
    needed,
    number,
    text,
} from './read.ts';

/**
 * What an issue event did, as every forge's actions are read into one: opened it (`opened`:
 * `opened`, GitLab's `open`); edited it (`edited`: `edited`, and GitLab's `update`, which GitLab
 * sends for any change but its state, its labels and its assignees among them); closed it
 * (`closed`: `closed`, GitLab's `close`); reopened it (`reopened`: `reopened`, GitLab's `reopen`);
 * deleted it (`deleted`, on GitHub and Forgejo); or anything else (`other`), such as GitHub's
 * `labeled` or `assigned` and Forgejo's `label_updated`, which the event's
 * {@link IssueEvent.said} names.
 */
export type IssueAction = 'opened' | 'edited' | 'closed' | 'reopened' | 'deleted' | 'other';

/** Every issue action, in the order Rust lists them. */
export const ISSUE_ACTIONS: readonly IssueAction[] = [
    'opened',
    'edited',
    'closed',
    'reopened',
    'deleted',
    'other',
];

/** GitLab's words for the actions, each with the action it names. */
const GITLAB_ACTIONS: ReadonlyMap<string, IssueAction> = new Map<string, IssueAction>([
    ['open', 'opened'],
    ['update', 'edited'],
    ['close', 'closed'],
    ['reopen', 'reopened'],
]);

/** The words GitHub, Forgejo and Gitea name the actions by, each the action's name. */
const HUB_ACTIONS: readonly IssueAction[] = ['opened', 'edited', 'closed', 'reopened', 'deleted'];

/** The issue action `forge` names `said`. */
function actionOf(forge: Forge, said: string): IssueAction {
    if (forge === 'gitlab') {
        return GITLAB_ACTIONS.get(said) ?? 'other';
    }
    return HUB_ACTIONS.find((action) => action === said) ?? 'other';
}

/** An issue event, as any of the forges describes it. */
export class IssueEvent {
    readonly #repository: string;
    readonly #action: IssueAction;
    readonly #said: string;
    readonly #issue: Issue;

    private constructor(repository: string, said: string, action: IssueAction, issue: Issue) {
        this.#repository = repository;
        this.#said = said;
        this.#action = action;
        this.#issue = issue;
    }

    /**
     * The issue event `forge` sent as `node`.
     *
     * @internal
     * @throws {ForgeError} `malformed` where it is not one, or where GitHub's names a pull request
     */
    static read(forge: Forge, node: Node): IssueEvent {
        if (forge === 'gitlab') {
            return IssueEvent.#lab(node);
        }
        const found = members(node, ['action', 'issue', 'repository']);
        const said = text(found, 'action');
        const issue = Issue.weigh(forge, needed(found, 'issue'))[1];
        const repository = hubRepository(found);
        if (issue === undefined) {
            throw malformed();
        }
        return new IssueEvent(repository, said, actionOf(forge, said), issue);
    }

    /** The issue event GitLab's `Issue Hook` or `Confidential Issue Hook` sent as `node`. */
    static #lab(node: Node): IssueEvent {
        const found = members(node, ['object_attributes', 'labels', 'project']);
        const attributes = members(needed(found, 'object_attributes'), [
            'iid',
            'title',
            'description',
            'state',
            'url',
            'created_at',
            'updated_at',
            'closed_at',
            'confidential',
            'action',
        ]);
        const read = {
            number: number(attributes, 'iid'),
            title: text(attributes, 'title'),
            body: maybeText(attributes, 'description'),
            state: text(attributes, 'state'),
            url: text(attributes, 'url'),
            created: text(attributes, 'created_at'),
            updated: maybeText(attributes, 'updated_at'),
            closed: maybeText(attributes, 'closed_at'),
            confidential: flag(attributes, 'confidential'),
            action: maybeText(attributes, 'action'),
            labels: listed(found, 'labels').map((label) =>
                text(members(label, ['title']), 'title'),
            ),
            repository: labProject(found),
        };
        let state: State;
        if (read.state === 'opened') {
            state = 'open';
        } else if (read.state === 'closed') {
            state = 'closed';
        } else {
            throw malformed();
        }
        const said = read.action ?? '';
        const issue = Issue.of({
            number: read.number,
            title: read.title,
            body: read.body,
            state,
            author: undefined,
            labels: read.labels,
            url: read.url,
            created: hookAt(read.created),
            updated: hookAtAny(read.updated),
            closed: hookAtAny(read.closed),
            confidential: read.confidential,
            reason: undefined,
        });
        return new IssueEvent(read.repository, said, actionOf('gitlab', said), issue);
    }

    /** The full path of the repository the issue is in. */
    repository(): string {
        return this.#repository;
    }

    /** What it did to the issue. */
    action(): IssueAction {
        return this.#action;
    }

    /**
     * The forge's own word for what it did, which {@link IssueEvent.action} reads; GitLab's, where
     * its hook names none, as it does not for an issue's labels changed alone, is empty.
     */
    said(): string {
        return this.#said;
    }

    /**
     * The issue, as it is after the event. A GitLab issue names no author, as its hook names its
     * author by an id alone.
     */
    issue(): Issue {
        return this.#issue;
    }
}
