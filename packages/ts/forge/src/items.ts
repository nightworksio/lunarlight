// What the forges describe, each read from the JSON the forge writes it in: an issue, a commit, a
// release and a comment. A pull request is read in `pull.ts`, and who wrote each in `account.ts`.

import { Stamped } from '@nightworksio/lunarlight-http';
import type { Node } from '@nightworksio/lunarlight-json';

import { Account, Person, type Weighed, changed, weighed } from './account.ts';
import type { Forge, State } from './forge.ts';
import type { End } from './listing.ts';
import type { Moment } from './moment.ts';
import {
    at,
    atAny,
    flag,
    items,
    labels,
    listed,
    malformed,
    maybe,
    maybeFlag,
    maybeText,
    members,
    needed,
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
}

/** What GitHub and Forgejo write of an issue that is read. */
const ISSUE_HUB = [
    'number',
    'title',
    'body',
    'html_url',
    'state',
    'user',
    'state_reason',
    'closed_at',
    'created_at',
    'updated_at',
    'labels',
    'pull_request',
];

/** What GitLab writes of an issue that is read. */
const ISSUE_LAB = [
    'iid',
    'title',
    'description',
    'web_url',
    'state',
    'author',
    'closed_at',
    'created_at',
    'updated_at',
    'labels',
    'confidential',
];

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
            const found = members(node, ISSUE_LAB);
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
            };
            const issue = new Issue({
                ...fields,
                state: issueState(fields.state, 'opened'),
                created: at(fields.created),
                updated: atAny(fields.updated),
                closed: atAny(fields.closed),
                reason: undefined,
            });
            return [changed(fields.number, fields.created, fields.updated), issue];
        }
        const found = members(node, ISSUE_HUB);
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

/** What a commit holds. */
interface CommitFields {
    readonly sha: string;
    readonly message: string;
    readonly author: Person | undefined;
    readonly committer: Person | undefined;
    readonly login: string | undefined;
    readonly parents: readonly string[];
    readonly url: string | undefined;
}

/** What GitHub and Forgejo write of a commit that is read. */
const COMMIT_HUB = ['sha', 'html_url', 'commit', 'author', 'parents'];

/** What GitLab writes of a commit that is read. */
const COMMIT_LAB = [
    'id',
    'message',
    'author_name',
    'author_email',
    'authored_date',
    'committer_name',
    'committer_email',
    'committed_date',
    'parent_ids',
    'web_url',
];

/** A commit, as any of the forges describes it. */
export class Commit {
    readonly #of: CommitFields;

    private constructor(fields: CommitFields) {
        this.#of = fields;
    }

    /**
     * The commit `node` describes, as `forge` writes one.
     *
     * @internal
     */
    static read(forge: Forge, node: Node): Commit {
        if (forge === 'gitlab') {
            const found = members(node, COMMIT_LAB);
            const read = {
                sha: text(found, 'id'),
                message: text(found, 'message'),
                authorName: maybeText(found, 'author_name'),
                authorEmail: maybeText(found, 'author_email'),
                authored: maybeText(found, 'authored_date'),
                committerName: maybeText(found, 'committer_name'),
                committerEmail: maybeText(found, 'committer_email'),
                committed: maybeText(found, 'committed_date'),
                parents: texts(found, 'parent_ids'),
                url: maybeText(found, 'web_url'),
            };
            return new Commit({
                sha: read.sha,
                message: read.message,
                author: person(read.authorName, read.authorEmail, read.authored),
                committer: person(read.committerName, read.committerEmail, read.committed),
                login: undefined,
                parents: read.parents,
                url: read.url,
            });
        }
        const found = members(node, COMMIT_HUB);
        const sha = text(found, 'sha');
        const url = maybeText(found, 'html_url');
        const git = members(needed(found, 'commit'), ['message', 'author', 'committer']);
        const message = text(git, 'message');
        const author = hubPerson(maybe(git, 'author'));
        const committer = hubPerson(maybe(git, 'committer'));
        // The account GitHub matched is read whole, as an account is, though its login alone is kept.
        const login = Account.maybe(forge, maybe(found, 'author'))?.login();
        const parents = listed(found, 'parents').map((parent) =>
            text(members(parent, ['sha']), 'sha'),
        );
        return new Commit({ sha, message, author, committer, login, parents, url });
    }

    /** @internal */
    static of(fields: CommitFields): Commit {
        return new Commit(fields);
    }

    /**
     * Each commit one page of `forge`'s lists, as a poll weighs it: by its sha alone, since its
     * dates are its author's and its committer's to write, and a rebase or a clock set wrong
     * leaves them in any order.
     *
     * @internal
     */
    static weighed(forge: Forge, body: string): readonly Weighed<Commit>[] {
        return weighed(forge, body, (on, node) => {
            const commit = Commit.read(on, node);
            return [new Stamped(commit.sha(), undefined), commit];
        });
    }

    /**
     * The commit `forge` answered with.
     *
     * @internal
     */
    static one(forge: Forge, body: string): Commit {
        return Commit.read(forge, root(body));
    }

    /** Its object id. */
    sha(): string {
        return this.#of.sha;
    }

    /** Its message, whole. */
    message(): string {
        return this.#of.message;
    }

    /** Who wrote it. */
    author(): Person | undefined {
        return this.#of.author;
    }

    /** Who committed it. */
    committer(): Person | undefined {
        return this.#of.committer;
    }

    /**
     * The login of the account GitHub or Forgejo matched its author's email to, where they matched
     * one. GitLab matches none in its answer.
     */
    login(): string | undefined {
        return this.#of.login;
    }

    /** The object ids of its parents, in order. */
    parents(): readonly string[] {
        return this.#of.parents;
    }

    /** Its web page, where the forge names one. */
    url(): string | undefined {
        return this.#of.url;
    }
}

/** Someone git recorded, as GitHub and Forgejo write them. */
function hubPerson(node: Node | undefined): Person | undefined {
    if (node === undefined) {
        return undefined;
    }
    const found = members(node, ['name', 'email', 'date']);
    return new Person(text(found, 'name'), text(found, 'email'), atAny(maybeText(found, 'date')));
}

/** Someone git recorded, from GitLab's three fields, where it names them. */
function person(
    name: string | undefined,
    email: string | undefined,
    date: string | undefined,
): Person | undefined {
    const when = atAny(date);
    return name === undefined && email === undefined
        ? undefined
        : new Person(name ?? '', email ?? '', when);
}

/** What a release holds. */
interface ReleaseFields {
    readonly tag: string;
    readonly name: string | undefined;
    readonly body: string | undefined;
    readonly draft: boolean;
    readonly prerelease: boolean | undefined;
    readonly upcoming: boolean | undefined;
    readonly url: string;
    readonly created: Moment | undefined;
    readonly published: Moment | undefined;
}

/** What GitHub and Forgejo write of a release that is read. */
const RELEASE_HUB = [
    'tag_name',
    'name',
    'body',
    'draft',
    'prerelease',
    'html_url',
    'created_at',
    'published_at',
];

/** What GitLab writes of a release that is read. */
const RELEASE_LAB = [
    'tag_name',
    'name',
    'description',
    'created_at',
    'released_at',
    'upcoming_release',
    '_links',
];

/** A release, as any of the forges describes it. */
export class Release {
    readonly #of: ReleaseFields;

    private constructor(fields: ReleaseFields) {
        this.#of = fields;
    }

    /**
     * The release `node` describes, as `forge` writes one.
     *
     * @internal
     */
    static read(forge: Forge, node: Node): Release {
        if (forge === 'gitlab') {
            const found = members(node, RELEASE_LAB);
            const read = {
                tag: text(found, 'tag_name'),
                name: maybeText(found, 'name'),
                body: maybeText(found, 'description'),
                created: maybeText(found, 'created_at'),
                released: maybeText(found, 'released_at'),
                upcoming: maybeFlag(found, 'upcoming_release'),
                url: text(members(needed(found, '_links'), ['self']), 'self'),
            };
            return new Release({
                tag: read.tag,
                name: read.name,
                body: read.body,
                draft: false,
                prerelease: undefined,
                upcoming: read.upcoming,
                url: read.url,
                created: atAny(read.created),
                published: atAny(read.released),
            });
        }
        const found = members(node, RELEASE_HUB);
        const read = {
            tag: text(found, 'tag_name'),
            name: maybeText(found, 'name'),
            body: maybeText(found, 'body'),
            draft: flag(found, 'draft'),
            prerelease: flag(found, 'prerelease'),
            url: text(found, 'html_url'),
            created: maybeText(found, 'created_at'),
            published: maybeText(found, 'published_at'),
        };
        return new Release({
            ...read,
            upcoming: undefined,
            created: atAny(read.created),
            published: atAny(read.published),
        });
    }

    /** @internal */
    static of(fields: ReleaseFields): Release {
        return new Release(fields);
    }

    /**
     * Each release one page of `forge`'s lists, as a poll weighs it: by its tag, and when it was
     * published, else made.
     *
     * @internal
     */
    static weighed(forge: Forge, body: string): readonly Weighed<Release>[] {
        return weighed(forge, body, (on, node) => {
            const release = Release.read(on, node);
            const when = release.published() ?? release.created();
            return [new Stamped(release.tag(), when?.epochNanoseconds), release];
        });
    }

    /**
     * The release `forge` answered with.
     *
     * @internal
     */
    static one(forge: Forge, body: string): Release {
        return Release.read(forge, root(body));
    }

    /** The tag it is of. */
    tag(): string {
        return this.#of.tag;
    }

    /** Its name, where it has one. */
    name(): string | undefined {
        return this.#of.name;
    }

    /** Its notes, where it has any. */
    body(): string | undefined {
        return this.#of.body;
    }

    /** Whether it is a draft, which only those who may push see. Never on GitLab, which has none. */
    draft(): boolean {
        return this.#of.draft;
    }

    /** Whether it is marked a pre-release, on GitHub and Forgejo; nothing on GitLab, which marks none, and leaves it to the tag to say. */
    prerelease(): boolean | undefined {
        return this.#of.prerelease;
    }

    /**
     * Whether it is to come, on GitLab: a release whose `released_at` is still ahead, as GitLab
     * marks one, which is published and not a draft. Nothing on GitHub and Forgejo, which mark
     * none, and where GitLab does not say.
     */
    upcoming(): boolean | undefined {
        return this.#of.upcoming;
    }

    /** Its web page. */
    url(): string {
        return this.#of.url;
    }

    /** When it was made, where the forge says. */
    created(): Moment | undefined {
        return this.#of.created;
    }

    /** When it was published: GitHub's and Forgejo's `published_at`, none for a draft; GitLab's `released_at`, which may be to come. */
    published(): Moment | undefined {
        return this.#of.published;
    }
}

/** A comment on an issue or a pull request: GitHub's and Forgejo's comment, GitLab's note. */
export class Comment {
    readonly #id: number;
    readonly #body: string;
    readonly #author: Account | undefined;
    readonly #url: string | undefined;
    readonly #created: Moment;

    private constructor(
        id: number,
        body: string,
        author: Account | undefined,
        url: string | undefined,
        created: Moment,
    ) {
        this.#id = id;
        this.#body = body;
        this.#author = author;
        this.#url = url;
        this.#created = created;
    }

    /**
     * The comment `forge` answered with.
     *
     * @internal
     */
    static one(forge: Forge, body: string): Comment {
        return Comment.read(forge, root(body))[0];
    }

    /**
     * The comments one page of `forge`'s comments on an issue or a pull request lists, oldest
     * first, GitLab's notes the system wrote of what was done left out; how many it lists in all;
     * and where the listing stands after it. Forgejo answers every comment in one page, as it pages
     * none of them, and so it is the last.
     *
     * @internal
     */
    static page(forge: Forge, body: string): readonly [readonly Comment[], number, End] {
        const nodes = items(root(body));
        const comments = nodes
            .map((node) => Comment.read(forge, node))
            .filter(([, system]) => !system)
            .map(([comment]) => comment);
        return [comments, nodes.length, forge === 'forgejo' ? 'last' : 'paged'];
    }

    /** The comment `node` describes, as `forge` writes one, and whether it is a note GitLab's system wrote. */
    static read(forge: Forge, node: Node): readonly [Comment, boolean] {
        const gitlab = forge === 'gitlab';
        const found = members(
            node,
            gitlab
                ? ['id', 'body', 'author', 'created_at', 'system']
                : ['id', 'body', 'user', 'html_url', 'created_at'],
        );
        const read = {
            id: number(found, 'id'),
            text: maybeText(found, 'body'),
            author: Account.maybe(forge, maybe(found, gitlab ? 'author' : 'user')),
            url: gitlab ? undefined : maybeText(found, 'html_url'),
            created: text(found, 'created_at'),
        };
        const system = gitlab && flag(found, 'system');
        const comment = new Comment(
            read.id,
            read.text ?? '',
            read.author,
            read.url,
            at(read.created),
        );
        return [comment, system];
    }

    /** Its id, the forge's own. */
    id(): number {
        return this.#id;
    }

    /** Its text. */
    body(): string {
        return this.#body;
    }

    /** Who wrote it, where the forge names them. */
    author(): Account | undefined {
        return this.#author;
    }

    /** Its web page, on GitHub and Forgejo; GitLab names none for a note. */
    url(): string | undefined {
        return this.#url;
    }

    /** When it was written. */
    created(): Moment {
        return this.#created;
    }
}
