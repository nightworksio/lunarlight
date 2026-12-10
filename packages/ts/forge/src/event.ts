// A forge's webhook deliveries: which forge sent one and which event it is, told by its headers,
// and its push, release, pull request or workflow run read from its body into one model, as the
// Rust crate's `event` module reads them.

import { longerThan, lower } from '@nightworksio/lunarlight-bytes';
import type { Node } from '@nightworksio/lunarlight-json';

import { Account, Person } from './account.ts';
import { type CheckState, runState, statusState } from './check.ts';
import { ForgeError } from './error.ts';
import type { Forge } from './forge.ts';
import { Commit, Release } from './items.ts';
import { PullRequest } from './pull.ts';
import {
    type Members,
    atAny,
    bodyText,
    flag,
    hookAt,
    hookAtAny,
    items,
    malformed,
    maybe,
    maybeNumber,
    maybeText,
    members,
    needed,
    number,
    root,
    text,
    textIn,
} from './read.ts';

/**
 * The most bytes of a delivery's body read, where the caller sets no other: GitHub delivers no
 * payload larger than 25 MB, and the other forges send less.
 */
export const MOST_EVENT_BYTES: number = 25 << 20;

/**
 * The most commits of a push read, where the caller sets no other: the most a GitHub push event
 * lists, which is the most any forge lists.
 */
export const MOST_PUSHED = 2_048;

/**
 * The most commits GitHub lists in a push, where the caller sets no other: "The array includes a
 * maximum of 2048 commits", as GitHub's documentation of the `push` event says
 * (https://docs.github.com/en/webhooks/webhook-events-and-payloads#push). GitHub says nothing of
 * how many were pushed, so a push that lists this many may have been cut short. The 20 its REST
 * API's timeline of events lists is that API's, not a delivery's.
 */
export const GITHUB_PUSHED = 2_048;

/**
 * The headers a delivery's event is named in, in the order they are read, each with the forge that
 * sends it. Forgejo sends Gitea's header beside its own, and both send GitHub's as well, so the
 * one only Forgejo sends is read first and GitHub's, which the others copy, last.
 */
const NAMED: readonly (readonly [string, Forge])[] = [
    ['x-forgejo-event', 'forgejo'],
    ['x-gitea-event', 'forgejo'],
    ['x-gitlab-event', 'gitlab'],
    ['x-github-event', 'github'],
];

/**
 * What a forge's event names say Forgejo's workflow runs by, before the run's status, such as
 * `workflow_run_failure`: one name for each status in newer releases, and one for each way a run
 * ends in older ones.
 */
const FORGEJO_RUNS = ['workflow_run_', 'action_run_'];

/** The event GitHub and Gitea name a workflow run's by, whose payload is GitHub's shape. */
const WORKFLOW_RUN = 'workflow_run';

/**
 * Which of the events read here a delivery is: a push (`push`), a release's (`release`), a pull
 * request's (`pull_request`), a workflow run's (`workflow_run`), or any other, which is not read
 * (`other`).
 */
export type EventKind = 'push' | 'release' | 'pull_request' | 'workflow_run' | 'other';

/** Every kind, in the order Rust lists them. */
export const EVENT_KINDS: readonly EventKind[] = [
    'push',
    'release',
    'pull_request',
    'workflow_run',
    'other',
];

/** The kind of the event `forge` names `name`. */
function kindOf(forge: Forge, name: string): EventKind {
    if (forge === 'gitlab') {
        switch (name) {
            case 'Push Hook':
            case 'Tag Push Hook':
                return 'push';
            case 'Release Hook':
                return 'release';
            case 'Merge Request Hook':
                return 'pull_request';
            case 'Pipeline Hook':
                return 'workflow_run';
            default:
                return 'other';
        }
    }
    switch (name) {
        case 'push':
        case 'release':
        case 'pull_request':
        case WORKFLOW_RUN:
            return name;
        default:
            return forge === 'forgejo' && forgejoRun(name) ? 'workflow_run' : 'other';
    }
}

/** Whether Forgejo names a run's event `name`: one of {@link FORGEJO_RUNS} followed by a status. */
function forgejoRun(name: string): boolean {
    return FORGEJO_RUNS.some((prefix) => name.startsWith(prefix) && name.length > prefix.length);
}

/** How much of a delivery is read. */
export class EventLimits {
    readonly #bytes: number;
    readonly #commits: number;
    readonly #githubPushed: number;

    /**
     * Limits of `bytes` of a body, and `commits` of a push's commits, at least one, a GitHub push
     * of `githubPushed` commits, at least one, taken as cut short.
     */
    constructor(
        bytes: number = MOST_EVENT_BYTES,
        commits: number = MOST_PUSHED,
        githubPushed: number = GITHUB_PUSHED,
    ) {
        this.#bytes = Math.max(bytes, 0);
        this.#commits = Math.max(commits, 1);
        this.#githubPushed = Math.max(githubPushed, 1);
    }

    /** The same limits, reading at most `bytes` of a body. */
    bytes(bytes: number): EventLimits {
        return new EventLimits(bytes, this.#commits, this.#githubPushed);
    }

    /** The same limits, reading at most `commits` of a push's commits, and at least one. A push that lists more is cut short. */
    commits(commits: number): EventLimits {
        return new EventLimits(this.#bytes, commits, this.#githubPushed);
    }

    /** The same limits, taking a GitHub push that lists `commits` or more as cut short, at least one. */
    githubPushed(commits: number): EventLimits {
        return new EventLimits(this.#bytes, this.#commits, commits);
    }

    /** The most bytes of a body read. */
    mostBytes(): number {
        return this.#bytes;
    }

    /** The most commits of a push read. */
    mostCommits(): number {
        return this.#commits;
    }

    /** How many commits a GitHub push lists at most. */
    mostGithubPushed(): number {
        return this.#githubPushed;
    }
}

/** A delivery's event, read into one model whichever forge wrote it, or `undefined` for an event of no kind read. */
export type Event = Push | ReleaseEvent | PullEvent | WorkflowRun;

/**
 * A webhook delivery, as its headers name it: the forge that sent it and its event.
 *
 * Whether it came from the forge is not told here: that is the `webhook` package's to verify, by
 * the forge's scheme and key, and a delivery is read only once it is verified. Its forge chooses
 * the scheme: `github` for GitHub, `gitlab` for GitLab, and `forgejo_gitea` for Forgejo and Gitea.
 */
export class Delivery {
    readonly #forge: Forge;
    readonly #name: string;
    readonly #kind: EventKind;

    private constructor(forge: Forge, name: string) {
        this.#forge = forge;
        this.#name = name;
        this.#kind = kindOf(forge, name);
    }

    /**
     * The delivery `headers` name: by the first of `X-Forgejo-Event`, `X-Gitea-Event`,
     * `X-Gitlab-Event` and `X-GitHub-Event` they carry with a value, in any case. Forgejo sends the
     * first two and GitHub's, and Gitea the second and GitHub's, so each is told by the one only it
     * sends; Gitea is read as Forgejo. Where a header is sent twice, its first value is read.
     *
     * @throws {ForgeError} `not_an_event` where they carry none of them
     */
    static fromHeaders(headers: Iterable<readonly [string, string]>): Delivery {
        return Delivery.#named(Array.from(headers), NAMED);
    }

    /**
     * The delivery `headers` name, read as `forge`'s alone: by its own header, and on Forgejo by
     * `X-Forgejo-Event` or else `X-Gitea-Event`.
     *
     * @throws {ForgeError} `not_an_event` where they carry none of them
     */
    static fromForge(forge: Forge, headers: Iterable<readonly [string, string]>): Delivery {
        return Delivery.#named(
            Array.from(headers),
            NAMED.filter(([, sender]) => sender === forge),
        );
    }

    /** The delivery the first of `named` that `headers` carry with a value names. */
    static #named(
        headers: readonly (readonly [string, string])[],
        named: readonly (readonly [string, Forge])[],
    ): Delivery {
        for (const [header, forge] of named) {
            const name = headers.find(([held]) => lower(held) === header)?.[1];
            if (name !== undefined && name !== '') {
                return new Delivery(forge, name);
            }
        }
        throw new ForgeError('not_an_event');
    }

    /** The forge that sent it, by the header that named its event. */
    forge(): Forge {
        return this.#forge;
    }

    /** Its event's name, as the forge wrote it: `push`, `Tag Push Hook`, `workflow_run_success`. */
    name(): string {
        return this.#name;
    }

    /** Which of the events read here it is. */
    kind(): EventKind {
        return this.#kind;
    }

    /**
     * Its `body` read as its event, within `limits`: `undefined`, its body unread, where it is of
     * no kind read here.
     *
     * @throws {ForgeError} `too_long` where the body is longer than `limits` reads, and `malformed`
     *   where it is not the JSON its event is
     */
    read(body: Uint8Array | string, limits: EventLimits = new EventLimits()): Event | undefined {
        const forge = this.#forge;
        const within = (): Node => {
            const most = limits.mostBytes();
            if (typeof body === 'string' ? longerThan(body, most) : body.length > most) {
                throw new ForgeError('too_long');
            }
            return root(bodyText(body));
        };
        switch (this.#kind) {
            case 'push':
                return Push.read(forge, within(), limits);
            case 'release':
                return ReleaseEvent.read(forge, within());
            case 'pull_request':
                return PullEvent.read(forge, within());
            case 'workflow_run':
                return WorkflowRun.read(forge, this.#name, within());
            default:
                return undefined;
        }
    }
}

/** The full path of the repository GitHub, Forgejo and Gitea name as `repository`. */
function hubRepository(found: Members): string {
    return text(members(needed(found, 'repository'), ['full_name']), 'full_name');
}

/** The full path of the project GitLab names as `project`. */
function labProject(found: Members): string {
    return text(members(needed(found, 'project'), ['path_with_namespace']), 'path_with_namespace');
}

/** What a reference to a branch starts with. */
const BRANCHES = 'refs/heads/';
/** What a reference to a tag starts with. */
const TAGS = 'refs/tags/';

/** What a push holds. */
interface PushFields {
    readonly repository: string;
    readonly reference: string;
    readonly before: string;
    readonly after: string;
    readonly commits: readonly PushedCommit[];
    readonly paths: readonly string[];
    readonly total: number | undefined;
    readonly cutShort: boolean;
}

/** What a commit of a push is read by, on every forge. */
const PUSHED = [
    'id',
    'message',
    'url',
    'timestamp',
    'author',
    'committer',
    'added',
    'modified',
    'removed',
];

/** Whether `sha` names no commit, as every forge writes that: all zeros. */
function zeros(sha: string): boolean {
    return /^0+$/.test(sha);
}

/** The text after `prefix` in `reference`, where it starts with it. */
function after(reference: string, prefix: string): string | undefined {
    return reference.startsWith(prefix) ? reference.slice(prefix.length) : undefined;
}

/** A push, as any of the forges describes it. */
export class Push {
    readonly #of: PushFields;

    private constructor(fields: PushFields) {
        this.#of = fields;
    }

    /**
     * The push `forge` sent as `node`, its commits read within `limits`.
     *
     * @internal
     */
    static read(forge: Forge, node: Node, limits: EventLimits): Push {
        const gitlab = forge === 'gitlab';
        const found = members(
            node,
            gitlab
                ? ['ref', 'before', 'after', 'commits', 'total_commits_count', 'project']
                : ['ref', 'before', 'after', 'commits', 'total_commits', 'repository'],
        );
        const reference = text(found, 'ref');
        const before = text(found, 'before');
        const afterAt = text(found, 'after');
        const listedNode = maybe(found, 'commits');
        const listed = listedNode === undefined ? [] : items(listedNode);
        const total = maybeNumber(found, gitlab ? 'total_commits_count' : 'total_commits');
        const repository = gitlab ? labProject(found) : hubRepository(found);
        const read = listed.map((commit) => PushedCommit.read(forge, commit));
        const commits = read.slice(0, limits.mostCommits());
        const fewer = total !== undefined && total > listed.length;
        const full = forge === 'github' && listed.length >= limits.mostGithubPushed();
        return new Push({
            repository,
            reference,
            before,
            after: afterAt,
            commits,
            paths: changed(commits),
            total,
            cutShort: fewer || full || listed.length > limits.mostCommits(),
        });
    }

    /** The full path of the repository it was pushed to: `owner/name`, or a GitLab project's path through its groups. */
    repository(): string {
        return this.#of.repository;
    }

    /** The reference it moved, in full: `refs/heads/main`, `refs/tags/v1.2.0`. */
    reference(): string {
        return this.#of.reference;
    }

    /** The branch it moved, where its reference is a branch's. */
    branch(): string | undefined {
        return after(this.#of.reference, BRANCHES);
    }

    /** The tag it moved, where its reference is a tag's: GitLab's `Tag Push Hook`, and a tag pushed to the others. */
    tag(): string | undefined {
        return after(this.#of.reference, TAGS);
    }

    /** The commit the reference was at before, all zeros where it made the reference. */
    before(): string {
        return this.#of.before;
    }

    /** The commit the reference is at after, all zeros where it removed the reference. */
    after(): string {
        return this.#of.after;
    }

    /** Whether it made the reference: it was at no commit before, which every forge writes as all zeros. */
    created(): boolean {
        return zeros(this.#of.before);
    }

    /** Whether it removed the reference: it is at no commit after. */
    deleted(): boolean {
        return zeros(this.#of.after);
    }

    /** The commits it lists, oldest first, as the forge lists them, and no more than {@link EventLimits.mostCommits}. */
    commits(): readonly PushedCommit[] {
        return this.#of.commits;
    }

    /**
     * Every path those commits added, modified or removed, each once, in the order they first name
     * it: each commit's added paths, then its modified ones, then its removed ones. Where
     * {@link Push.cutShort} holds, the commits left out may have changed others.
     */
    paths(): readonly string[] {
        return this.#of.paths;
    }

    /**
     * How many commits were pushed, where the forge says: GitLab's `total_commits_count`, and
     * Forgejo's and Gitea's `total_commits`. GitHub says nothing.
     */
    total(): number | undefined {
        return this.#of.total;
    }

    /**
     * Whether its commits may be fewer than were pushed, so that what they changed is not all the
     * push changed, and a caller who needs it all compares `before` with `after` through the
     * forge's API. It holds where the forge says more were pushed than it lists, where GitHub,
     * which does not say, lists as many as it lists at most, and where more are listed than are
     * read.
     */
    cutShort(): boolean {
        return this.#of.cutShort;
    }
}

/** Every path `commits` added, modified or removed, each once, in the order they first name it. */
function changed(commits: readonly PushedCommit[]): string[] {
    const seen = new Set<string>();
    for (const commit of commits) {
        for (const path of [...commit.added(), ...commit.modified(), ...commit.removed()]) {
            seen.add(path);
        }
    }
    return [...seen];
}

/** A commit a push lists, with the paths it changed. */
export class PushedCommit {
    readonly #commit: Commit;
    readonly #added: readonly string[];
    readonly #modified: readonly string[];
    readonly #removed: readonly string[];

    private constructor(
        commit: Commit,
        added: readonly string[],
        modified: readonly string[],
        removed: readonly string[],
    ) {
        this.#commit = commit;
        this.#added = added;
        this.#modified = modified;
        this.#removed = removed;
    }

    /**
     * The commit `node` describes, as a push of `forge`'s lists one, its time read as `forge`
     * writes one.
     *
     * @internal
     */
    static read(forge: Forge, node: Node): PushedCommit {
        const found = members(node, PUSHED);
        const sha = text(found, 'id');
        const message = text(found, 'message');
        const url = maybeText(found, 'url');
        const timestamp = maybeText(found, 'timestamp');
        const who = (name: string): readonly [string, string, string | undefined] | undefined => {
            const held = maybe(found, name);
            if (held === undefined) {
                return undefined;
            }
            const said = members(held, ['name', 'email', 'username']);
            return [text(said, 'name'), text(said, 'email'), maybeText(said, 'username')];
        };
        const author = who('author');
        const committer = who('committer');
        const paths = (name: string): string[] => {
            const held = maybe(found, name);
            return held === undefined ? [] : items(held).map(textIn);
        };
        const [added, modified, removed] = [paths('added'), paths('modified'), paths('removed')];
        const when = forge === 'gitlab' ? hookAtAny(timestamp) : atAny(timestamp);
        return new PushedCommit(
            Commit.of({
                sha,
                message,
                author: author === undefined ? undefined : new Person(author[0], author[1], when),
                committer:
                    committer === undefined
                        ? undefined
                        : new Person(committer[0], committer[1], undefined),
                login: author?.[2],
                parents: [],
                url,
            }),
            added,
            modified,
            removed,
        );
    }

    /**
     * The commit: its sha, message, author and web page, the time the forge gives it as its
     * author's, the committer where the forge names one, and the login GitHub, Forgejo and Gitea
     * matched its author to. A push names no parents.
     */
    commit(): Commit {
        return this.#commit;
    }

    /** The paths it added. */
    added(): readonly string[] {
        return this.#added;
    }

    /** The paths it modified. */
    modified(): readonly string[] {
        return this.#modified;
    }

    /** The paths it removed. */
    removed(): readonly string[] {
        return this.#removed;
    }
}

/**
 * What a release event did, as every forge's actions are read into one: published it
 * (`published`: `published` on GitHub, Forgejo and Gitea, and GitLab's `create`), edited it
 * (`edited`: GitHub's `edited`, Forgejo's and Gitea's `updated`, GitLab's `update`), deleted it
 * (`deleted`: `deleted`, GitLab's `delete`), or anything else (`other`).
 */
export type ReleaseAction = 'published' | 'edited' | 'deleted' | 'other';

/** Every release action, in the order Rust lists them. */
export const RELEASE_ACTIONS: readonly ReleaseAction[] = [
    'published',
    'edited',
    'deleted',
    'other',
];

/** The release action `forge` names `said`. */
function releaseAction(forge: Forge, said: string): ReleaseAction {
    const gitlab = forge === 'gitlab';
    if (gitlab ? said === 'create' : said === 'published') {
        return 'published';
    }
    const edited = { github: 'edited', gitlab: 'update', forgejo: 'updated' }[forge];
    if (said === edited) {
        return 'edited';
    }
    return said === (gitlab ? 'delete' : 'deleted') ? 'deleted' : 'other';
}

/** A release event, as any of the forges describes it. */
export class ReleaseEvent {
    readonly #repository: string;
    readonly #action: ReleaseAction;
    readonly #said: string;
    readonly #release: Release;

    private constructor(repository: string, said: string, action: ReleaseAction, release: Release) {
        this.#repository = repository;
        this.#said = said;
        this.#action = action;
        this.#release = release;
    }

    /**
     * The release event `forge` sent as `node`.
     *
     * @internal
     */
    static read(forge: Forge, node: Node): ReleaseEvent {
        if (forge === 'gitlab') {
            const found = members(node, [
                'action',
                'tag',
                'name',
                'description',
                'url',
                'created_at',
                'released_at',
                'project',
            ]);
            const said = text(found, 'action');
            const read = {
                tag: text(found, 'tag'),
                name: maybeText(found, 'name'),
                body: maybeText(found, 'description'),
                url: text(found, 'url'),
                created: maybeText(found, 'created_at'),
                released: maybeText(found, 'released_at'),
            };
            const repository = labProject(found);
            const release = Release.of({
                tag: read.tag,
                name: read.name,
                body: read.body,
                draft: false,
                prerelease: undefined,
                upcoming: undefined,
                url: read.url,
                created: hookAtAny(read.created),
                published: hookAtAny(read.released),
            });
            return new ReleaseEvent(repository, said, releaseAction(forge, said), release);
        }
        const found = members(node, ['action', 'release', 'repository']);
        const said = text(found, 'action');
        const release = Release.read(forge, needed(found, 'release'));
        return new ReleaseEvent(hubRepository(found), said, releaseAction(forge, said), release);
    }

    /** The full path of the repository the release is of. */
    repository(): string {
        return this.#repository;
    }

    /** What it did to the release. */
    action(): ReleaseAction {
        return this.#action;
    }

    /** The forge's own word for what it did, which {@link ReleaseEvent.action} reads. */
    said(): string {
        return this.#said;
    }

    /** The release, as it is after the event. A GitLab release says nothing of whether it is upcoming, which its hook does not name. */
    release(): Release {
        return this.#release;
    }
}

/**
 * What a pull request event did, as every forge's actions are read into one: opened it (`opened`:
 * `opened`, GitLab's `open`), reopened it (`reopened`: `reopened`, GitLab's `reopen`), pushed
 * commits to the branch it brings (`pushed`: GitHub's `synchronize`, Forgejo's and Gitea's
 * `synchronized`, GitLab's `update` that names the head it had before), closed it without merging
 * it (`closed`: `closed` of one not merged, GitLab's `close`), merged it (`merged`: `closed` of one
 * merged, GitLab's `merge`), or anything else (`other`).
 */
export type PullAction = 'opened' | 'reopened' | 'pushed' | 'closed' | 'merged' | 'other';

/** Every pull request action, in the order Rust lists them. */
export const PULL_ACTIONS: readonly PullAction[] = [
    'opened',
    'reopened',
    'pushed',
    'closed',
    'merged',
    'other',
];

/** The action GitHub, Forgejo or Gitea name `said`, of `pull` as it is after it. */
function hubAction(forge: Forge, said: string, pull: PullRequest): PullAction {
    switch (said) {
        case 'opened':
        case 'reopened':
            return said;
        case 'closed':
            return pull.state() === 'merged' ? 'merged' : 'closed';
        default:
            return said === (forge === 'github' ? 'synchronize' : 'synchronized')
                ? 'pushed'
                : 'other';
    }
}

/** The action GitLab names `said`, an update naming the head it had before where `pushed`. */
function labAction(said: string, pushed: boolean): PullAction {
    switch (said) {
        case 'open':
            return 'opened';
        case 'reopen':
            return 'reopened';
        case 'update':
            return pushed ? 'pushed' : 'other';
        case 'close':
            return 'closed';
        case 'merge':
            return 'merged';
        default:
            return 'other';
    }
}

/** What GitLab's hook writes of a merge request that is read. */
const MERGE_REQUEST = [
    'iid',
    'title',
    'description',
    'url',
    'state',
    'action',
    'draft',
    'work_in_progress',
    'source_branch',
    'target_branch',
    'last_commit',
    'oldrev',
    'created_at',
    'updated_at',
];

/** Where a GitLab merge request whose `state` is `said` stands. */
function labState(said: string): 'open' | 'closed' | 'merged' {
    switch (said) {
        // Locked is the moment it is merged: it is open until it is.
        case 'opened':
        case 'locked':
            return 'open';
        case 'merged':
        case 'closed':
            return said;
        default:
            throw malformed();
    }
}

/** A pull request event, as any of the forges describes it. */
export class PullEvent {
    readonly #repository: string;
    readonly #action: PullAction;
    readonly #said: string;
    readonly #before: string | undefined;
    readonly #pull: PullRequest;

    private constructor(
        repository: string,
        [action, said]: readonly [PullAction, string],
        before: string | undefined,
        pull: PullRequest,
    ) {
        this.#repository = repository;
        this.#action = action;
        this.#said = said;
        this.#before = before;
        this.#pull = pull;
    }

    /**
     * The pull request event `forge` sent as `node`.
     *
     * @internal
     */
    static read(forge: Forge, node: Node): PullEvent {
        if (forge === 'gitlab') {
            return PullEvent.#lab(node);
        }
        const found = members(node, ['action', 'pull_request', 'before', 'repository']);
        const said = text(found, 'action');
        const pull = PullRequest.read(forge, needed(found, 'pull_request'));
        const before = maybeText(found, 'before');
        return new PullEvent(
            hubRepository(found),
            [hubAction(forge, said, pull), said],
            before,
            pull,
        );
    }

    /** The merge request event GitLab sent as `node`. */
    static #lab(node: Node): PullEvent {
        const found = members(node, ['user', 'project', 'object_attributes', 'labels']);
        const user = maybe(found, 'user');
        const repository = labProject(found);
        const attributes = members(needed(found, 'object_attributes'), MERGE_REQUEST);
        const last = maybe(attributes, 'last_commit');
        const read = {
            number: number(attributes, 'iid'),
            title: text(attributes, 'title'),
            body: maybeText(attributes, 'description'),
            url: text(attributes, 'url'),
            state: text(attributes, 'state'),
            said: maybeText(attributes, 'action') ?? '',
            draft: flag(attributes, 'draft'),
            wip: flag(attributes, 'work_in_progress'),
            head: maybeText(attributes, 'source_branch'),
            base: maybeText(attributes, 'target_branch'),
            sha: last === undefined ? undefined : text(members(last, ['id']), 'id'),
            oldrev: maybeText(attributes, 'oldrev'),
            created: text(attributes, 'created_at'),
            updated: maybeText(attributes, 'updated_at'),
        };
        const labelled = maybe(found, 'labels');
        const labels = (labelled === undefined ? [] : items(labelled)).map((label) =>
            text(members(label, ['title']), 'title'),
        );
        const acted = Account.maybe('gitlab', user);
        const action = labAction(read.said, read.oldrev !== undefined);
        const pull = PullRequest.of({
            number: read.number,
            title: read.title,
            body: read.body,
            state: labState(read.state),
            // `work_in_progress` is the name GitLab gave it before `draft`.
            draft: read.draft || read.wip,
            author: action === 'opened' ? acted : undefined,
            base: read.base,
            head: read.head,
            headSha: read.sha,
            mergedBy: action === 'merged' ? acted : undefined,
            labels,
            url: read.url,
            created: hookAt(read.created),
            updated: hookAtAny(read.updated),
            merged: undefined,
            closed: undefined,
        });
        return new PullEvent(repository, [action, read.said], read.oldrev, pull);
    }

    /** The full path of the repository it is to be merged into. */
    repository(): string {
        return this.#repository;
    }

    /** What it did to the pull request. */
    action(): PullAction {
        return this.#action;
    }

    /** The forge's own word for what it did, which {@link PullEvent.action} reads; empty where GitLab names none. */
    said(): string {
        return this.#said;
    }

    /**
     * The commit the branch it brings was at before commits were pushed to it, where the forge
     * says: GitHub's `before` and GitLab's `oldrev`. Where it is at after is the pull request's
     * {@link PullRequest.headSha}.
     */
    before(): string | undefined {
        return this.#before;
    }

    /**
     * The pull request, as it is after the event. GitLab's hook names the account that acted
     * alone, so its author is named only where the event opened it, and who merged it only where
     * the event merged it.
     */
    pull(): PullRequest {
        return this.#pull;
    }
}

/** What a run holds. */
interface RunFields {
    readonly repository: string;
    readonly id: number;
    readonly number: number | undefined;
    readonly attempt: number | undefined;
    readonly workflow: string | undefined;
    readonly event: string | undefined;
    readonly reference: string | undefined;
    readonly sha: string | undefined;
    readonly state: CheckState;
    readonly said: string;
    readonly url: string | undefined;
    readonly title: string | undefined;
}

/** What GitHub and Gitea write of a workflow run that is read. */
const HUB_RUN = [
    'id',
    'name',
    'run_number',
    'run_attempt',
    'event',
    'status',
    'conclusion',
    'head_branch',
    'head_sha',
    'html_url',
    'display_title',
];

/** What GitLab's hook writes of a pipeline that is read. */
const PIPELINE = ['id', 'iid', 'name', 'ref', 'sha', 'status', 'source', 'url'];

/** What Forgejo writes of a run that is read. */
const FORGEJO_RUN = [
    'id',
    'index_in_repo',
    'workflow_id',
    'title',
    'status',
    'event',
    'prettyref',
    'commit_sha',
    'html_url',
    'repository',
];

/** Where a Forgejo run whose status is `status` stands. */
function forgejoState(status: string): CheckState {
    if (status === 'success' || status === 'skipped') {
        return 'passed';
    }
    return status === 'failure' || status === 'cancelled' ? 'failed' : 'pending';
}

/** A CI run, as any of the forges describes it: a GitHub Actions workflow run, a GitLab pipeline, a Forgejo Actions run. */
export class WorkflowRun {
    readonly #of: RunFields;

    private constructor(fields: RunFields) {
        this.#of = fields;
    }

    /**
     * The run event `forge` sent as `node`, named `name`.
     *
     * @internal
     */
    static read(forge: Forge, name: string, node: Node): WorkflowRun {
        if (forge === 'gitlab') {
            const found = members(node, ['object_attributes', 'project']);
            const pipeline = members(needed(found, 'object_attributes'), PIPELINE);
            const status = text(pipeline, 'status');
            const fields = {
                id: number(pipeline, 'id'),
                number: maybeNumber(pipeline, 'iid'),
                workflow: maybeText(pipeline, 'name'),
                reference: maybeText(pipeline, 'ref'),
                sha: maybeText(pipeline, 'sha'),
                event: maybeText(pipeline, 'source'),
                url: maybeText(pipeline, 'url'),
            };
            return new WorkflowRun({
                ...fields,
                repository: labProject(found),
                attempt: undefined,
                state: statusState('gitlab', status, false),
                said: status,
                title: undefined,
            });
        }
        if (forge === 'forgejo' && name !== WORKFLOW_RUN) {
            const run = members(needed(members(node, ['run']), 'run'), FORGEJO_RUN);
            const fields = {
                id: number(run, 'id'),
                number: maybeNumber(run, 'index_in_repo'),
                workflow: maybeText(run, 'workflow_id'),
                title: maybeText(run, 'title'),
                said: text(run, 'status'),
                event: maybeText(run, 'event'),
                reference: maybeText(run, 'prettyref'),
                sha: maybeText(run, 'commit_sha'),
                url: maybeText(run, 'html_url'),
            };
            return new WorkflowRun({
                ...fields,
                repository: hubRepository(run),
                attempt: undefined,
                state: forgejoState(fields.said),
            });
        }
        const found = members(node, ['workflow_run', 'workflow', 'repository']);
        const run = members(needed(found, 'workflow_run'), HUB_RUN);
        const fields = {
            id: number(run, 'id'),
            name: maybeText(run, 'name'),
            number: maybeNumber(run, 'run_number'),
            attempt: maybeNumber(run, 'run_attempt'),
            event: maybeText(run, 'event'),
            status: text(run, 'status'),
            conclusion: maybeText(run, 'conclusion'),
            reference: maybeText(run, 'head_branch'),
            sha: maybeText(run, 'head_sha'),
            url: maybeText(run, 'html_url'),
            title: maybeText(run, 'display_title'),
        };
        const workflow = maybe(found, 'workflow');
        const named =
            workflow === undefined ? undefined : maybeText(members(workflow, ['name']), 'name');
        const repository = hubRepository(found);
        return new WorkflowRun({
            repository,
            id: fields.id,
            number: fields.number,
            attempt: fields.attempt,
            workflow: fields.name ?? named,
            event: fields.event,
            reference: fields.reference,
            sha: fields.sha,
            state: runState(fields.status, fields.conclusion),
            said: fields.conclusion ?? fields.status,
            url: fields.url,
            title: fields.title,
        });
    }

    /** The full path of the repository it ran in. */
    repository(): string {
        return this.#of.repository;
    }

    /** Its id on the forge. */
    id(): number {
        return this.#of.id;
    }

    /** Its number in the repository, where the forge counts them: GitHub's `run_number`, GitLab's `iid`, Forgejo's `index_in_repo`. */
    number(): number | undefined {
        return this.#of.number;
    }

    /** Which attempt it is, on GitHub, which runs one again under the same id. */
    attempt(): number | undefined {
        return this.#of.attempt;
    }

    /** The workflow it ran, where the forge names it: GitHub's name of it, a GitLab pipeline's name, Forgejo's file of it. */
    workflow(): string | undefined {
        return this.#of.workflow;
    }

    /** What started it, as the forge names that: `push`, `pull_request`, GitLab's `merge_request_event`. */
    event(): string | undefined {
        return this.#of.event;
    }

    /** The branch or tag it ran on, by its name. */
    reference(): string | undefined {
        return this.#of.reference;
    }

    /** The commit it ran on. */
    sha(): string | undefined {
        return this.#of.sha;
    }

    /** Where it stands, read as a check's state is: pending until it is done, then passed or failed. */
    state(): CheckState {
        return this.#of.state;
    }

    /**
     * The forge's own word for where it stands, which {@link WorkflowRun.state} reads: GitHub's
     * conclusion, or its status before it has one; a pipeline's or a Forgejo run's status.
     */
    said(): string {
        return this.#of.said;
    }

    /** Its web page, where the forge names one. */
    url(): string | undefined {
        return this.#of.url;
    }

    /** Its title, where the forge gives one: GitHub's `display_title`, Forgejo's `title`. */
    title(): string | undefined {
        return this.#of.title;
    }
}
