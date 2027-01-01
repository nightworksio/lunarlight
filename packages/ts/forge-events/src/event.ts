// A forge's webhook deliveries: which forge sent one and which event it is, told by its headers,
// and its push, release, pull request, workflow run or issue read from its body into one model, as
// the Rust crate's `event` module reads them; and what an owner's references, packages, repositories
// and app installations came to, on the forges that say so.

import { longerThan, lower } from '@nightworksio/lunarlight-shared';
import {
    Account,
    Commit,
    type Forge,
    ForgeError,
    Person,
    Release,
    type RepositoryInfo,
} from '@nightworksio/lunarlight-forge';
import {
    atAny,
    bodyText,
    items,
    maybe,
    maybeNumber,
    maybeText,
    members,
    needed,
    root,
    text,
    textIn,
} from '@nightworksio/lunarlight-forge/family/read';
import type { Node } from '@nightworksio/lunarlight-json';

import { hookAtAny, hubRepository, labProject } from './delivered.ts';
import { ALERTS, AlertEvent } from './alert-event.ts';
import { CHECK_RUN, CheckEvent, CheckSuiteEvent } from './check-event.ts';
import { CONFIDENTIAL_NOTE, CommentEvent } from './comment-event.ts';
import { DeploymentEvent } from './deployment-event.ts';
import { IssueEvent } from './issue-event.ts';
import { MergeGroupEvent } from './merge-group-event.ts';
import { MilestoneEvent } from './milestone-event.ts';
import {
    CreateEvent,
    InstallationRepositoriesEvent,
    PackageEvent,
    RepositoryEvent,
} from './owner-event.ts';
import { PullEvent } from './pull-event.ts';
import { REVIEWS, ReviewEvent } from './review-event.ts';
import { WORKFLOW_RUN, WorkflowRun } from './run.ts';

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

/**
 * Which of the events read here a delivery is: a push (`push`), a release's (`release`), a pull
 * request's (`pull_request`, whose GitLab action `approved` is read as the review it is), a
 * workflow run's (`workflow_run`), an issue's (`issue`: `issues`, and GitLab's `Issue Hook` and
 * `Confidential Issue Hook` alike, the issue telling whether it is confidential), a branch or a tag
 * made (`create`, which GitHub and Forgejo say beside the push), a package's version published,
 * changed or deleted (`package`: GitHub's `package` and `registry_package`, Forgejo's `package`), a
 * repository made, deleted or changed (`repository`), an app's installation given repositories or
 * losing them (`installation_repositories`, GitHub's), a milestone (`milestone`, GitHub's and
 * GitLab's), a deployment made or come to stand elsewhere (`deployment`: GitHub's `deployment` and
 * `deployment_status`, GitLab's `Deployment Hook`), a security alert (`alert`: GitHub's
 * `code_scanning_alert`, `dependabot_alert` and `secret_scanning_alert`, GitLab's `Vulnerability
 * Hook`), a check run or a commit status (`check`: GitHub's `check_run`, GitHub's and Gitea's
 * `status`), a check suite (`check_suite`, GitHub's), a pull request reviewed (`review`: GitHub's
 * `pull_request_review`, Forgejo's and Gitea's `pull_request_approved`, `pull_request_rejected` and
 * `pull_request_comment`), a comment (`comment`: `issue_comment`, GitHub's
 * `pull_request_review_comment` and `commit_comment`, and GitLab's `Note Hook` and `Confidential
 * Note Hook` alike, the event telling whether it is confidential), the checks of a merge queue's
 * group asked for (`merge_group`, GitHub's), or any other, which is not read (`other`).
 */
export type EventKind =
    | 'push'
    | 'release'
    | 'pull_request'
    | 'workflow_run'
    | 'issue'
    | 'create'
    | 'package'
    | 'repository'
    | 'installation_repositories'
    | 'milestone'
    | 'deployment'
    | 'alert'
    | 'check'
    | 'check_suite'
    | 'review'
    | 'comment'
    | 'merge_group'
    | 'other';

/** Every kind, in the order Rust lists them. */
export const EVENT_KINDS: readonly EventKind[] = [
    'push',
    'release',
    'pull_request',
    'workflow_run',
    'issue',
    'create',
    'package',
    'repository',
    'installation_repositories',
    'milestone',
    'deployment',
    'alert',
    'check',
    'check_suite',
    'review',
    'comment',
    'merge_group',
    'other',
];

/** The kind of each event GitLab names. */
const GITLAB_KINDS: ReadonlyMap<string, EventKind> = new Map<string, EventKind>([
    ['Push Hook', 'push'],
    ['Tag Push Hook', 'push'],
    ['Release Hook', 'release'],
    ['Merge Request Hook', 'pull_request'],
    ['Pipeline Hook', 'workflow_run'],
    ['Issue Hook', 'issue'],
    ['Confidential Issue Hook', 'issue'],
    ['Milestone Hook', 'milestone'],
    ['Deployment Hook', 'deployment'],
    ['Vulnerability Hook', 'alert'],
    ['Note Hook', 'comment'],
    [CONFIDENTIAL_NOTE, 'comment'],
]);

/** The kind of each event GitHub, Forgejo and Gitea name alike. */
const HUB_KINDS: ReadonlyMap<string, EventKind> = new Map<string, EventKind>([
    ['push', 'push'],
    ['release', 'release'],
    ['pull_request', 'pull_request'],
    [WORKFLOW_RUN, 'workflow_run'],
    ['issues', 'issue'],
    ['create', 'create'],
    ['package', 'package'],
    ['repository', 'repository'],
    ['status', 'check'],
    ['issue_comment', 'comment'],
]);

/** The kind of each event GitHub alone names so. */
const GITHUB_KINDS: ReadonlyMap<string, EventKind> = new Map<string, EventKind>([
    ['registry_package', 'package'],
    ['installation_repositories', 'installation_repositories'],
    ['milestone', 'milestone'],
    ['deployment', 'deployment'],
    ['deployment_status', 'deployment'],
    [CHECK_RUN, 'check'],
    ['check_suite', 'check_suite'],
    ['pull_request_review', 'review'],
    ['pull_request_review_comment', 'comment'],
    ['commit_comment', 'comment'],
    ['merge_group', 'merge_group'],
]);

/** The kind of the event `forge` names `name`. */
function kindOf(forge: Forge, name: string): EventKind {
    if (forge === 'gitlab') {
        return GITLAB_KINDS.get(name) ?? 'other';
    }
    const shared = HUB_KINDS.get(name);
    if (shared !== undefined) {
        return shared;
    }
    if (forge === 'github') {
        return ALERTS.has(name) ? 'alert' : (GITHUB_KINDS.get(name) ?? 'other');
    }
    if (REVIEWS.has(name)) {
        return 'review';
    }
    return forgejoRun(name) ? 'workflow_run' : 'other';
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
export type Event =
    | Push
    | ReleaseEvent
    | PullEvent
    | WorkflowRun
    | IssueEvent
    | CreateEvent
    | PackageEvent
    | RepositoryEvent
    | InstallationRepositoriesEvent
    | MilestoneEvent
    | DeploymentEvent
    | AlertEvent
    | CheckEvent
    | CheckSuiteEvent
    | ReviewEvent
    | CommentEvent
    | MergeGroupEvent;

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
                throw new ForgeError('too_long', { mostBytes: most });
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
            case 'issue':
                return IssueEvent.read(forge, within());
            case 'create':
                return CreateEvent.read(forge, within());
            case 'package':
                return PackageEvent.read(forge, within());
            case 'repository':
                return RepositoryEvent.read(forge, within());
            case 'installation_repositories':
                return InstallationRepositoriesEvent.read(within());
            case 'milestone':
                return MilestoneEvent.read(forge, within());
            case 'deployment':
                return DeploymentEvent.read(forge, within());
            case 'alert':
                return AlertEvent.read(forge, this.#name, within());
            case 'check':
                return CheckEvent.read(forge, this.#name, within());
            case 'check_suite':
                return CheckSuiteEvent.read(forge, within());
            case 'review':
                return ReviewEvent.read(forge, this.#name, within());
            case 'comment':
                return CommentEvent.read(forge, this.#name, within());
            case 'merge_group':
                return MergeGroupEvent.read(forge, within());
            default:
                return undefined;
        }
    }
}

/** What a reference to a branch starts with. */
const BRANCHES = 'refs/heads/';
/** What a reference to a tag starts with. */
const TAGS = 'refs/tags/';

/** What a push holds. */
interface PushFields {
    readonly source: RepositoryInfo;
    readonly reference: string;
    readonly before: string;
    readonly after: string;
    readonly commits: readonly PushedCommit[];
    readonly paths: readonly string[];
    readonly total: number | undefined;
    readonly cutShort: boolean;
}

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
        const found = members(node);
        const reference = text(found, 'ref');
        const before = text(found, 'before');
        const afterAt = text(found, 'after');
        const listedNode = maybe(found, 'commits');
        const listed = listedNode === undefined ? [] : items(listedNode);
        const total = maybeNumber(found, gitlab ? 'total_commits_count' : 'total_commits');
        const source = gitlab ? labProject(found) : hubRepository(forge, found);
        const read = listed.map((commit) => PushedCommit.read(forge, commit));
        const commits = read.slice(0, limits.mostCommits());
        const fewer = total !== undefined && total > listed.length;
        const full = forge === 'github' && listed.length >= limits.mostGithubPushed();
        return new Push({
            source,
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
        return this.#of.source.path;
    }

    /**
     * The repository it was pushed to, as the delivery describes it: its id, its page, who may see it and
     * the rest a caller routes or filters by, each where the forge says.
     */
    source(): RepositoryInfo {
        return this.#of.source;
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
        const found = members(node);
        const sha = text(found, 'id');
        const message = text(found, 'message');
        const url = maybeText(found, 'url');
        const timestamp = maybeText(found, 'timestamp');
        const who = (name: string): readonly [string, string, string | undefined] | undefined => {
            const held = maybe(found, name);
            if (held === undefined) {
                return undefined;
            }
            const said = members(held);
            return [text(said, 'name'), text(said, 'email'), maybeText(said, 'username')];
        };
        const account = (login: string | undefined): Account | undefined =>
            login === undefined ? undefined : Account.named(login);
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
                authorAccount: account(author?.[2]),
                committerAccount: account(committer?.[2]),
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
     * author's, the committer where the forge names one, and the logins GitHub, Forgejo and Gitea
     * matched the two to. A push names no parents.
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
    const deleted = gitlab ? 'delete' : 'deleted';
    return said === deleted ? 'deleted' : 'other';
}

/** A release event, as any of the forges describes it. */
export class ReleaseEvent {
    readonly #source: RepositoryInfo;
    readonly #action: ReleaseAction;
    readonly #said: string;
    readonly #release: Release;

    private constructor(
        source: RepositoryInfo,
        said: string,
        action: ReleaseAction,
        release: Release,
    ) {
        this.#source = source;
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
            const found = members(node);
            const said = text(found, 'action');
            const read = {
                tag: text(found, 'tag'),
                name: maybeText(found, 'name'),
                body: maybeText(found, 'description'),
                url: text(found, 'url'),
                created: maybeText(found, 'created_at'),
                released: maybeText(found, 'released_at'),
            };
            const source = labProject(found);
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
            return new ReleaseEvent(source, said, releaseAction(forge, said), release);
        }
        const found = members(node);
        const said = text(found, 'action');
        const release = Release.read(forge, needed(found, 'release'));
        return new ReleaseEvent(
            hubRepository(forge, found),
            said,
            releaseAction(forge, said),
            release,
        );
    }

    /** The full path of the repository the release is of. */
    repository(): string {
        return this.#source.path;
    }

    /**
     * The repository the release is of, as the delivery describes it: its id, its page, who may see it and
     * the rest a caller routes or filters by, each where the forge says.
     */
    source(): RepositoryInfo {
        return this.#source;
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
