// An issue, as each forge describes it, read from the JSON the forge writes it in.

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
} from './read.ts';

/** What an issue holds. */
interface IssueFields {
    readonly number: number;
    readonly title: string;
    readonly body: string | undefined;
    readonly state: State;
    readonly author: Account | undefined;
    readonly labels: readonly string[];
    readonly url: string;
    readonly created: Moment;
    readonly updated: Moment | undefined;
    readonly closed: Moment | undefined;
    readonly confidential: boolean;
    readonly reason: string | undefined;
    readonly project: string | undefined;
}

/** An issue, as any of the forges describes it. */
export class Issue {
    readonly #of: IssueFields;

    private constructor(fields: IssueFields) {
        this.#of = fields;
    }

    /**
     * The issue `node` describes as `forge` writes one, as a poll weighs it, and nothing for the
     * issue where it is a pull request: GitHub and Forgejo list pull requests among issues, and
     * answer one asked for as an issue.
     *
     * @internal
     */
    static weigh(forge: Forge, node: Node): Weighed<Issue> {
        if (forge === 'gitlab') {
            const found = members(node);
            const fields = {
                number: number(found, 'iid'),
                title: text(found, 'title'),
                body: maybeText(found, 'description'),
                url: text(found, 'web_url'),
                state: text(found, 'state'),
                author: Account.maybe(forge, maybe(found, 'author')),
                closed: maybeText(found, 'closed_at'),
                created: text(found, 'created_at'),
                updated: maybeText(found, 'updated_at'),
                labels: texts(found, 'labels'),
                confidential: flag(found, 'confidential'),
                references: maybe(found, 'references'),
            };
            const issue = new Issue({
                ...fields,
                state: issueState(fields.state, 'opened'),
                created: at(fields.created),
                updated: atAny(fields.updated),
                closed: atAny(fields.closed),
                reason: undefined,
                project: projectOf(fields.references),
            });
            return [changed(fields.number, fields.created, fields.updated), issue];
        }
        const found = members(node);
        const fields = {
            number: number(found, 'number'),
            title: text(found, 'title'),
            body: maybeText(found, 'body'),
            url: text(found, 'html_url'),
            state: text(found, 'state'),
            author: Account.maybe(forge, maybe(found, 'user')),
            reason: maybeText(found, 'state_reason'),
            closed: maybeText(found, 'closed_at'),
            created: text(found, 'created_at'),
            updated: maybeText(found, 'updated_at'),
            labels: labels(found),
            repository: maybe(found, 'repository'),
        };
        const stamp = changed(fields.number, fields.created, fields.updated);
        if (maybe(found, 'pull_request') !== undefined) {
            return [stamp, undefined];
        }
        const issue = new Issue({
            ...fields,
            state: issueState(fields.state, 'open'),
            created: at(fields.created),
            updated: atAny(fields.updated),
            closed: atAny(fields.closed),
            confidential: false,
            project:
                fields.repository === undefined
                    ? undefined
                    : maybeText(members(fields.repository), 'full_name'),
        });
        return [stamp, issue];
    }

    /**
     * The issue `fields` describe, as a webhook names one.
     *
     * @internal
     */
    static of(fields: IssueFields): Issue {
        return new Issue(fields);
    }

    /**
     * Each item one page of `forge`'s issues lists, pull requests among them, as a poll weighs it,
     * with the issue where it is one.
     *
     * @internal
     */
    static weighed(forge: Forge, body: string): readonly Weighed<Issue>[] {
        return weighed(forge, body, (on, node) => Issue.weigh(on, node));
    }

    /**
     * The issue `forge` answered with, or nothing where it is a pull request.
     *
     * @internal
     */
    static one(forge: Forge, body: string): Issue | undefined {
        return Issue.weigh(forge, root(body))[1];
    }

    /** Its number in the repository: GitHub's and Forgejo's `number`, GitLab's `iid`, and never GitLab's `id`, which is the instance's. */
    number(): number {
        return this.#of.number;
    }

    /** Its title. */
    title(): string {
        return this.#of.title;
    }

    /** Its text, as its author wrote it, where it has one. */
    body(): string | undefined {
        return this.#of.body;
    }

    /** Whether it is open or closed. */
    state(): State {
        return this.#of.state;
    }

    /** Who opened it, where the forge names them. */
    author(): Account | undefined {
        return this.#of.author;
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

    /** When it was closed, where it was. */
    closed(): Moment | undefined {
        return this.#of.closed;
    }

    /** Whether GitLab keeps it confidential, to those who may see it. Never on GitHub and Forgejo, which have no such issue. */
    confidential(): boolean {
        return this.#of.confidential;
    }

    /** Why GitHub says it is in its state, as GitHub writes it, such as `completed` or `not_planned`, where it says. */
    reason(): string | undefined {
        return this.#of.reason;
    }

    /**
     * The full path of the repository it is in, where the forge names it: GitLab's from its full
     * reference, `group/project#12`, and GitHub's and Forgejo's from the repository an answer names
     * beside it, as a listing of more than one repository's issues does. A caller that lists a GitLab
     * group's issues tells by it which project each is in.
     */
    project(): string | undefined {
        return this.#of.project;
    }
}

/** The full path of the project GitLab's `references` name, before the last `#` of the full one. */
function projectOf(references: Node | undefined): string | undefined {
    const full = references === undefined ? undefined : maybeText(members(references), 'full');
    const hash = full?.lastIndexOf('#') ?? -1;
    return full === undefined || hash < 0 ? undefined : full.slice(0, hash);
}

/** The state an issue's `state` names, where `open` is how the forge writes an open one. */
function issueState(state: string, open: string): State {
    if (state === open) {
        return 'open';
    }
    if (state === 'closed') {
        return 'closed';
    }
    throw malformed();
}
