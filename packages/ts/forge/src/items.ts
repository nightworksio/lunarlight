// What the forges describe, each read from the JSON the forge writes it in.

import type { Node } from '@nightworksio/lunarlight-json';

import type { Forge, State } from './forge.ts';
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

/** What one page of a listing holds: the items asked for, and how many it lists in all. */
export type Page<T> = readonly [readonly T[], number];

/** The kind of account GitHub names a bot's or an app's. */
const BOT = 'Bot';

/** What a bot's login ends with, on Forgejo too, which names no account kind. */
const BOT_SUFFIX = '[bot]';

/** What a GitLab project's or group's access token bot's username holds. */
const TOKEN_BOT = '_bot_';

/** What a GitLab service's bot's username ends with. */
const GITLAB_BOT_ENDS = ['-bot', '[bot]'];

/** An account on a forge: who opened, merged or commented. */
export class Account {
    readonly #login: string;
    readonly #bot: boolean;

    private constructor(login: string, bot: boolean) {
        this.#login = login;
        this.#bot = bot;
    }

    /**
     * The account `node` describes, as `forge` names one: GitHub's and Forgejo's `login` and
     * `type`, GitLab's `username`.
     *
     * @internal
     */
    static read(forge: Forge, node: Node): Account {
        if (forge === 'gitlab') {
            const username = text(members(node, ['username']), 'username');
            const bot =
                username.includes(TOKEN_BOT) ||
                GITLAB_BOT_ENDS.some((end) => username.endsWith(end));
            return new Account(username, bot);
        }
        const found = members(node, ['login', 'type']);
        const login = text(found, 'login');
        return new Account(login, maybeText(found, 'type') === BOT || login.endsWith(BOT_SUFFIX));
    }

    /**
     * The account `node` describes, where it describes one and is not `null`.
     *
     * @internal
     */
    static maybe(forge: Forge, node: Node | undefined): Account | undefined {
        return node === undefined ? undefined : Account.read(forge, node);
    }

    /** Its login, as the forge writes it: GitHub's and Forgejo's `login`, GitLab's `username`. */
    login(): string {
        return this.#login;
    }

    /**
     * Whether it is a bot's or an app's, as each forge marks one: GitHub's account of the kind
     * `Bot`; a login ending in `[bot]`, as GitHub's apps and Forgejo's bots are named; and on
     * GitLab a project's or a group's access token's bot, whose username holds `_bot_`, or one
     * ending in `-bot`.
     */
    bot(): boolean {
        return this.#bot;
    }
}

/** Someone git recorded as a commit's author or committer. */
export class Person {
    readonly #name: string;
    readonly #email: string;
    readonly #at: Moment | undefined;

    /** @internal */
    constructor(name: string, email: string, when: Moment | undefined) {
        this.#name = name;
        this.#email = email;
        this.#at = when;
    }

    /** Their name. */
    name(): string {
        return this.#name;
    }

    /** Their email address, as git records it. */
    email(): string {
        return this.#email;
    }

    /** When they wrote or committed it, where the forge says. */
    at(): Moment | undefined {
        return this.#at;
    }
}

/** Each of the items of a page, read by `read`, and how many the page lists. */
function paged<T>(forge: Forge, body: string, read: (forge: Forge, node: Node) => T): Page<T> {
    const found = items(root(body)).map((item) => read(forge, item));
    return [found, found.length];
}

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
     * The issue `node` describes as `forge` writes one, or nothing where it is a pull request:
     * GitHub and Forgejo list pull requests among issues, and answer one asked for as an issue.
     *
     * @internal
     */
    static read(forge: Forge, node: Node): Issue | undefined {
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
            return new Issue({
                ...fields,
                state: issueState(fields.state, 'opened'),
                created: at(fields.created),
                updated: atAny(fields.updated),
                closed: atAny(fields.closed),
                reason: undefined,
            });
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
        if (maybe(found, 'pull_request') !== undefined) {
            return undefined;
        }
        return new Issue({
            ...fields,
            state: issueState(fields.state, 'open'),
            created: at(fields.created),
            updated: atAny(fields.updated),
            closed: atAny(fields.closed),
            confidential: false,
        });
    }

    /**
     * The issues one page of `forge`'s lists, pull requests left out, and how many items it lists
     * in all, pull requests among them.
     *
     * @internal
     */
    static page(forge: Forge, body: string): Page<Issue> {
        const [found, listed] = paged(forge, body, (on, node) => Issue.read(on, node));
        return [found.filter((issue) => issue !== undefined), listed];
    }

    /**
     * The issue `forge` answered with, or nothing where it is a pull request.
     *
     * @internal
     */
    static one(forge: Forge, body: string): Issue | undefined {
        return Issue.read(forge, root(body));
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

/** What GitHub and Forgejo write of a pull request that is read. */
const PULL_HUB = [
    'number',
    'title',
    'body',
    'html_url',
    'state',
    'user',
    'draft',
    'merged',
    'merged_at',
    'merged_by',
    'closed_at',
    'created_at',
    'updated_at',
    'base',
    'head',
    'labels',
];

/** What GitLab writes of a merge request that is read. */
const PULL_LAB = [
    'iid',
    'title',
    'description',
    'web_url',
    'state',
    'author',
    'draft',
    'work_in_progress',
    'merge_user',
    'merged_by',
    'merged_at',
    'closed_at',
    'created_at',
    'updated_at',
    'source_branch',
    'target_branch',
    'sha',
    'labels',
];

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
        return forge === 'gitlab' ? lab(node) : hub(forge, node);
    }

    /**
     * The pull requests one page of `forge`'s lists, and how many it lists.
     *
     * @internal
     */
    static page(forge: Forge, body: string): Page<PullRequest> {
        return paged(forge, body, (on, node) => PullRequest.read(on, node));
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

/** A pull request as GitHub and Forgejo write one. */
function hub(forge: Forge, node: Node): PullRequest {
    const found = members(node, PULL_HUB);
    const base = branch(maybe(found, 'base'));
    const head = branch(maybe(found, 'head'));
    const read = {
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
    };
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
    const upper = read.title.replace(/[a-z]+/g, (small) => small.toUpperCase());
    const marked = forge === 'forgejo' && FORGEJO_DRAFTS.some((mark) => upper.startsWith(mark));
    return PullRequest.of({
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
}

/** A merge request as GitLab writes one. */
function lab(node: Node): PullRequest {
    const found = members(node, PULL_LAB);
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
    return PullRequest.of({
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
}

/** The branch `node` names, and the commit at its tip, where it names one. */
function branch(node: Node | undefined): readonly [string, string | undefined] | undefined {
    if (node === undefined) {
        return undefined;
    }
    const found = members(node, ['ref', 'sha']);
    return [text(found, 'ref'), maybeText(found, 'sha')];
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
        const matched = maybe(found, 'author');
        const login =
            matched === undefined ? undefined : text(members(matched, ['login', 'type']), 'login');
        const parents = listed(found, 'parents').map((parent) =>
            text(members(parent, ['sha']), 'sha'),
        );
        return new Commit({ sha, message, author, committer, login, parents, url });
    }

    /**
     * The commits one page of `forge`'s lists, and how many it lists.
     *
     * @internal
     */
    static page(forge: Forge, body: string): Page<Commit> {
        return paged(forge, body, (on, node) => Commit.read(on, node));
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

    /**
     * The releases one page of `forge`'s lists, and how many it lists.
     *
     * @internal
     */
    static page(forge: Forge, body: string): Page<Release> {
        return paged(forge, body, (on, node) => Release.read(on, node));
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
        const gitlab = forge === 'gitlab';
        const found = members(
            root(body),
            gitlab
                ? ['id', 'body', 'author', 'created_at']
                : ['id', 'body', 'user', 'html_url', 'created_at'],
        );
        const read = {
            id: number(found, 'id'),
            text: maybeText(found, 'body'),
            author: Account.maybe(forge, maybe(found, gitlab ? 'author' : 'user')),
            url: gitlab ? undefined : maybeText(found, 'html_url'),
            created: text(found, 'created_at'),
        };
        return new Comment(read.id, read.text ?? '', read.author, read.url, at(read.created));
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
