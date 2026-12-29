// An issue opened, edited, closed, reopened or deleted, as a webhook delivers it.

import {
    Account,
    type Forge,
    Issue,
    type RepositoryInfo,
    type State,
} from '@nightworksio/lunarlight-forge';
import {
    flag,
    listed,
    malformed,
    maybe,
    maybeNumber,
    maybeText,
    members,
    needed,
    number,
    text,
} from '@nightworksio/lunarlight-forge/family/read';
import type { Node } from '@nightworksio/lunarlight-json';

import { hookAt, hookAtAny, hubRepository, labProject, wrote } from './delivered.ts';

/**
 * What an issue event did, as every forge's actions are read into one: opened it (`opened`:
 * `opened`, GitLab's `open`); edited it (`edited`: `edited`, and GitLab's `update`, which GitLab
 * sends for any change but its state, its labels and its assignees among them); closed it
 * (`closed`: `closed`, GitLab's `close`); reopened it (`reopened`: `reopened`, GitLab's `reopen`);
 * deleted it (`deleted`, on GitHub and Forgejo); or anything else (`other`), such as GitHub's
 * `labeled` or `assigned` and Forgejo's `label_updated`, which the event's
 * {@link IssueEvent.said} names. It is what a milestone's event did too.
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
    readonly #source: RepositoryInfo;
    readonly #action: IssueAction;
    readonly #said: string;
    readonly #issue: Issue;

    private constructor(source: RepositoryInfo, said: string, action: IssueAction, issue: Issue) {
        this.#source = source;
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
        const found = members(node);
        const said = text(found, 'action');
        const issue = Issue.weigh(forge, needed(found, 'issue'))[1];
        const source = hubRepository(forge, found);
        if (issue === undefined) {
            throw malformed();
        }
        return new IssueEvent(source, said, actionOf(forge, said), issue);
    }

    /** The issue event GitLab's `Issue Hook` or `Confidential Issue Hook` sent as `node`. */
    static #lab(node: Node): IssueEvent {
        const found = members(node);
        const attributes = members(needed(found, 'object_attributes'));
        const read = {
            number: number(attributes, 'iid'),
            title: text(attributes, 'title'),
            body: maybeText(attributes, 'description'),
            state: text(attributes, 'state'),
            url: text(attributes, 'url'),
            created: text(attributes, 'created_at'),
            updated: maybeText(attributes, 'updated_at'),
            closed: maybeText(attributes, 'closed_at'),
            author: maybeNumber(attributes, 'author_id'),
            acted: Account.maybe('gitlab', maybe(found, 'user')),
            confidential: flag(attributes, 'confidential'),
            action: maybeText(attributes, 'action'),
            labels: listed(found, 'labels').map((label) => text(members(label), 'title')),
            source: labProject(found),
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
        const action = actionOf('gitlab', said);
        const authored =
            read.author === undefined ? action === 'opened' : wrote(read.acted, read.author);
        const issue = Issue.of({
            number: read.number,
            title: read.title,
            body: read.body,
            state,
            author: authored ? read.acted : undefined,
            labels: read.labels,
            url: read.url,
            created: hookAt(read.created),
            updated: hookAtAny(read.updated),
            closed: hookAtAny(read.closed),
            confidential: read.confidential,
            reason: undefined,
            project: read.source.path,
        });
        return new IssueEvent(read.source, said, action, issue);
    }

    /** The full path of the repository the issue is in. */
    repository(): string {
        return this.#source.path;
    }

    /**
     * The repository the issue is in, as the delivery describes it: its id, its page, who may see it and
     * the rest a caller routes or filters by, each where the forge says.
     */
    source(): RepositoryInfo {
        return this.#source;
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
     * The issue, as it is after the event. GitLab's hook names the account that acted, and the
     * author by an id, so its author is named only where they acted. Who opened it is its author,
     * but where GitLab says otherwise, as it does of an issue another moved to the project.
     */
    issue(): Issue {
        return this.#issue;
    }
}
