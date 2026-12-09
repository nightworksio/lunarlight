// A forge's API, the repositories below it, and what is asked of them.

import { base64, utf8 } from '@nightworksio/lunarlight-bytes';
import {
    Base,
    type HttpRequest,
    type Plain,
    percentEncode,
    percentForm,
} from '@nightworksio/lunarlight-http';
import { Secret, SecretText } from '@nightworksio/lunarlight-secret';

import { type Sent, bodyOf } from './body.ts';
import { Branch, HEADS } from './branch.ts';
import { Check, Checking, Requiring } from './check.ts';
import {
    type Change,
    Committing,
    MOST_CHANGED,
    ReadFile,
    checkedPath,
    pathSegments,
} from './files.ts';
import { Entry } from './tree.ts';
import { ForgeError } from './error.ts';
import {
    AGENT,
    type Forge,
    GITHUB_MEDIA,
    GITHUB_VERSION,
    Limits,
    type Token,
    type Which,
    publicApi,
    sizedBy,
    stateOf,
} from './forge.ts';
import { Create, Get } from './flow.ts';
import { Comment, Commit, Issue, Release } from './items.ts';
import { PullRequest } from './pull.ts';
import { Keeping, type On } from './keep.ts';
import { Listing } from './listing.ts';
import { trimmedEnd } from './moment.ts';

/** The JSON the forges other than GitHub answer in, and every body is sent as. */
const JSON_MEDIA = 'application/json';

/**
 * The most bytes of a repository's path read. GitLab's longest, a top group and twenty subgroups
 * each of 255 bytes, would be longer, and is not one anybody names.
 */
export const MOST_PATH = 1024;

/** The most names a GitLab project's path holds: its top group, 20 subgroups and its own name. */
export const MOST_GITLAB_NAMES = 22;

/** The most bytes of a tag, a branch or a commit read where it is named in a request. */
export const MOST_NAME = 1024;

/**
 * The largest number of an issue, a pull request, a comment, a label or a GitLab project that is
 * read or asked for: 2^53 − 1, the largest whole number every language holds exactly, as
 * JavaScript's numbers hold none larger. No forge numbers anything past it.
 */
export const MOST_NUMBER: number = Number.MAX_SAFE_INTEGER;

/** What a GitLab merge request's title of a draft starts with, which is how one is opened as a draft. */
const GITLAB_DRAFT = 'Draft: ';

/** What a Forgejo pull request's title of a draft starts with, which is how one is opened as a draft. */
const FORGEJO_DRAFT = 'WIP: ';

/**
 * A forge's API: where it answers, the token each request carries, who it says asks, and the
 * limits its answers are read within. It shows no token where it is printed.
 */
export class Api {
    readonly #forge: Forge;
    readonly #base: string;
    readonly #token: Token | undefined;
    readonly #agent: string;
    readonly #limits: Limits;

    private constructor(
        forge: Forge,
        base: string,
        token?: Token,
        agent: string = AGENT,
        limits: Limits = new Limits(),
    ) {
        this.#forge = forge;
        this.#base = base;
        this.#token = token;
        this.#agent = agent;
        this.#limits = limits;
    }

    /** GitHub's own API. */
    static github(): Api {
        return new Api('github', publicApi('github'));
    }

    /** GitLab.com's API. */
    static gitlab(): Api {
        return new Api('gitlab', publicApi('gitlab'));
    }

    /** Codeberg's API. */
    static codeberg(): Api {
        return new Api('forgejo', publicApi('forgejo'));
    }

    /**
     * The API of `forge` at `base`: a GitHub Enterprise Server's `https://ghe.example/api/v3`, a
     * self-managed GitLab's `https://git.example/api/v4`, a Forgejo's `https://git.example/api/v1`.
     *
     * The base is kept as written, but for a `/` at its end, so a request goes to the host as the
     * caller spelled it.
     *
     * @throws {ForgeError} `bad_url` where `base` is not an `https` URL of a host, or has a login, a
     *   query or a fragment, as `lunarlight-http`'s `Base` reads one: a token goes with every
     *   request, and over plain HTTP anyone between would read it
     */
    static at(forge: Forge, base: string): Api {
        return Api.#reached(forge, base, 'refused');
    }

    /**
     * The API of `forge` at `base`, which may be plain `http` to any host: for a forge reached
     * over a network the caller trusts that serves no TLS, such as one a test starts or one on a
     * private network beside it. Its token crosses that network as it was given, to be read by
     * whoever is on the way.
     *
     * @throws {ForgeError} as {@link Api.at} refuses, but for plain `http`
     */
    static atAllowingHttp(forge: Forge, base: string): Api {
        return Api.#reached(forge, base, 'allowed');
    }

    static #reached(forge: Forge, base: string, plain: Plain): Api {
        let read: Base;
        try {
            read = Base.new(base, plain);
        } catch {
            // A `BaseError`, which is all `Base.new` throws.
            throw new ForgeError('bad_url');
        }
        return new Api(forge, trimmedEnd(read.asStr(), '/'));
    }

    /** The same API, each request carrying `token`. */
    token(token: Token): Api {
        return new Api(this.#forge, this.#base, token, this.#agent, this.#limits);
    }

    /** The same API, each request saying it is sent by `agent`, in place of {@link AGENT}. */
    identified(agent: string): Api {
        return new Api(this.#forge, this.#base, this.#token, agent, this.#limits);
    }

    /** The same API, read within `limits`. */
    limits(limits: Limits): Api {
        return new Api(this.#forge, this.#base, this.#token, this.#agent, limits);
    }

    /** The forge. */
    forge(): Forge {
        return this.#forge;
    }

    /** Where it answers, with no `/` at the end: every request goes below it. */
    base(): string {
        return this.#base;
    }

    /** The limits it is read within. */
    readWithin(): Limits {
        return this.#limits;
    }

    /**
     * The repository `path` names: `owner/name` on GitHub and Forgejo, a project's full path such
     * as `group/subgroup/name` on GitLab.
     *
     * Each of its names is written in the URL as one segment, every byte but a letter, a digit and
     * `-._~` escaped, so no name reaches another path of the API; GitLab's is written as one
     * segment whole, `/` escaped too, as GitLab names a project by its path.
     *
     * @throws {ForgeError} `bad_repository` where `path` is longer than {@link MOST_PATH}, holds a
     *   name that is empty, `.` or `..`, or holds other than two names, or on GitLab two to
     *   {@link MOST_GITLAB_NAMES}
     */
    repository(path: string): Repository {
        const names = path.split('/');
        const gitlab = this.#forge === 'gitlab';
        const counted = gitlab
            ? names.length >= 2 && names.length <= MOST_GITLAB_NAMES
            : names.length === 2;
        const named = names.every((name) => !['', '.', '..'].includes(name));
        if (utf8(path).length > MOST_PATH || !counted || !named) {
            throw new ForgeError('bad_repository');
        }
        const url = gitlab
            ? `${this.#base}/projects/${escaped(path)}`
            : `${this.#base}/repos/${names.map(escaped).join('/')}`;
        return new Repository(this, path, url);
    }

    /**
     * The GitLab project numbered `id`, as GitLab names a project by its number as well as by its
     * path: a number stays the same where a project is renamed or moved to another group, and is
     * what a CI job is handed, as `CI_PROJECT_ID`. Its {@link Repository.path} is the number,
     * written in decimal.
     *
     * @throws {ForgeError} `unsupported` on GitHub and Forgejo, whose repositories are asked by
     *   their owner and name, and `bad_repository` where `id` is not a whole number of none or
     *   more, which every project is numbered
     */
    project(id: number): Repository {
        if (this.#forge !== 'gitlab') {
            throw new ForgeError('unsupported');
        }
        if (!Number.isInteger(id) || id < 0 || id > MOST_NUMBER) {
            throw new ForgeError('bad_repository');
        }
        return new Repository(this, String(id), `${this.#base}/projects/${String(id)}`);
    }

    /**
     * A request with `method` to `url`, with the headers the forge reads and the token, and `body`
     * where it has one: a `Secret` where it holds what a file holds, so that it is not shown.
     *
     * @internal
     */
    request(
        method: 'GET' | 'POST' | 'PUT' | 'PATCH' | 'DELETE',
        url: string,
        body?: string | Secret,
    ): HttpRequest {
        const headers: (readonly [string, SecretText])[] =
            this.#forge === 'github'
                ? [
                      ['Accept', SecretText.of(GITHUB_MEDIA)],
                      ['X-GitHub-Api-Version', SecretText.of(GITHUB_VERSION)],
                  ]
                : [['Accept', SecretText.of(JSON_MEDIA)]];
        headers.push(['User-Agent', SecretText.of(this.#agent)]);
        const token = this.#token;
        if (token !== undefined) {
            if (token.job && this.#forge === 'gitlab') {
                headers.push(['JOB-TOKEN', SecretText.of(token.secret)]);
            } else {
                const scheme = this.#forge === 'forgejo' ? 'token ' : 'Bearer ';
                headers.push(['Authorization', SecretText.of(scheme).thenSecret(token.secret)]);
            }
        }
        if (body !== undefined) {
            headers.push(['Content-Type', SecretText.of(JSON_MEDIA)]);
        }
        return {
            method,
            url: SecretText.of(url),
            headers,
            body,
            mostBytes: this.#limits.mostAnswer(),
        };
    }
}

/** An issue to open. */
export class NewIssue {
    /** @internal */
    readonly asked: {
        readonly title: string;
        readonly body: string | undefined;
        readonly labels: readonly string[];
        readonly labelIds: readonly number[];
    };

    /**
     * An issue titled `title`, with `body` where it is given, labelled by the names `labels` or,
     * on Forgejo, by the ids `labelIds`.
     */
    constructor(
        title: string,
        body?: string,
        labels: readonly string[] = [],
        labelIds: readonly number[] = [],
    ) {
        this.asked = { title, body, labels: [...labels], labelIds: [...labelIds] };
    }

    /** The same issue, with `text`. */
    body(text: string): NewIssue {
        const { title, labels, labelIds } = this.asked;
        return new NewIssue(title, text, labels, labelIds);
    }

    /** The same issue, labelled with each of `names`. */
    labels(names: Iterable<string>): NewIssue {
        const { title, body, labelIds } = this.asked;
        return new NewIssue(title, body, [...names], labelIds);
    }

    /**
     * The same issue, labelled with each of the labels `ids` names, as Forgejo's API takes them: a
     * label is named there by its id, which its labels' listing gives, and not by its name.
     */
    labelIds(ids: Iterable<number>): NewIssue {
        const { title, body, labels } = this.asked;
        return new NewIssue(title, body, labels, [...ids]);
    }
}

/** A pull request to open. */
export class NewPull {
    /** @internal */
    readonly asked: {
        readonly title: string;
        readonly head: string;
        readonly base: string;
        readonly body: string | undefined;
        readonly draft: boolean;
    };

    /**
     * A pull request titled `title` that brings the branch `head` into `base`, with `body` where it
     * is given, and a draft where `draft` says.
     */
    constructor(title: string, head: string, base: string, body?: string, draft = false) {
        this.asked = { title, head, base, body, draft };
    }

    /** The same pull request, with `text`. */
    body(text: string): NewPull {
        const { title, head, base, draft } = this.asked;
        return new NewPull(title, head, base, text, draft);
    }

    /**
     * The same pull request, opened as a draft: GitHub's own, and on GitLab and Forgejo with the
     * title each marks a draft by, `Draft: ` and `WIP: `.
     */
    draft(): NewPull {
        const { title, head, base, body } = this.asked;
        return new NewPull(title, head, base, body, true);
    }
}

/** A release to publish. */
export class NewRelease {
    /** @internal */
    readonly asked: {
        readonly tag: string;
        readonly target: string | undefined;
        readonly name: string | undefined;
        readonly body: string | undefined;
        readonly draft: boolean;
        readonly prerelease: boolean;
    };

    /**
     * A release of the tag `tag`, made at `target` where the tag is not there yet, named `name`,
     * with the notes `body`, and a draft or a pre-release where those say.
     */
    constructor(
        tag: string,
        target?: string,
        name?: string,
        body?: string,
        draft = false,
        prerelease = false,
    ) {
        this.asked = { tag, target, name, body, draft, prerelease };
    }

    /** The same release, its tag made at `reference`, a branch or a commit, where it is not there yet. */
    target(reference: string): NewRelease {
        const { tag, name, body, draft, prerelease } = this.asked;
        return new NewRelease(tag, reference, name, body, draft, prerelease);
    }

    /** The same release, named `name`. */
    name(name: string): NewRelease {
        const { tag, target, body, draft, prerelease } = this.asked;
        return new NewRelease(tag, target, name, body, draft, prerelease);
    }

    /** The same release, with the notes `notes`. */
    body(notes: string): NewRelease {
        const { tag, target, name, draft, prerelease } = this.asked;
        return new NewRelease(tag, target, name, notes, draft, prerelease);
    }

    /** The same release, as a draft, which only those who may push see. GitLab has none. */
    draft(): NewRelease {
        const { tag, target, name, body, prerelease } = this.asked;
        return new NewRelease(tag, target, name, body, true, prerelease);
    }

    /** The same release, marked a pre-release. GitLab marks none. */
    prerelease(): NewRelease {
        const { tag, target, name, body, draft } = this.asked;
        return new NewRelease(tag, target, name, body, draft, true);
    }
}

/** What a body sent may hold. */
/** A repository on a forge, and the flows that read and write it. */
export class Repository {
    readonly #api: Api;
    readonly #path: string;
    readonly #url: string;

    /** @internal */
    constructor(api: Api, path: string, url: string) {
        this.#api = api;
        this.#path = path;
        this.#url = url;
    }

    /** The API it is asked through. */
    api(): Api {
        return this.#api;
    }

    /** The forge it is on. */
    forge(): Forge {
        return this.#api.forge();
    }

    /** Its path, as it was given. */
    path(): string {
        return this.#path;
    }

    /** The URL of its API, below which every request of it goes. */
    url(): string {
        return this.#url;
    }

    /**
     * The flow that lists the issues `which` names, the most recently changed first where the
     * forge orders them: GitHub and GitLab by when each last changed, Forgejo as it lists them, the
     * newest first. GitHub's and Forgejo's pull requests are left out.
     */
    issues(which: Which): Listing<Issue> {
        const forge = this.forge();
        const size = this.#size();
        const state = stateOf(which, forge);
        const tail = {
            github: `/issues?state=${state}&sort=updated&direction=desc&per_page=${size}`,
            gitlab: `/issues?state=${state}&order_by=updated_at&sort=desc&per_page=${size}`,
            forgejo: `/issues?state=${state}&type=issues&limit=${size}`,
        }[forge];
        const since = forge === 'gitlab' ? 'updated_after' : 'since';
        return new Listing(this, this.#url + tail, (on, body) => Issue.page(on, body), since);
    }

    /**
     * The flow that reads the issue `number`: it, or nothing where there is none, or where the
     * number is a pull request's.
     *
     * @throws {ForgeError} `bad_name` where `number` is not a whole number of none or more
     */
    issue(number: number): Get<Issue> {
        return new Get(this.forge(), this.#get(`/issues/${numbered(number)}`), (on, body) =>
            Issue.one(on, body),
        );
    }

    /**
     * The flow that opens `issue`, and reads it as it was opened.
     *
     * @throws {ForgeError} `empty` where its title is blank, and `unsupported` where it is
     *   labelled by name on Forgejo, whose API takes labels by their ids, by id on GitHub or
     *   GitLab, whose APIs take them by name, or on GitLab with a name holding `,`, which GitLab's
     *   list of names is parted by; and `bad_name` where a label's id is not a whole number of none
     *   or more, or is larger than {@link MOST_NUMBER}
     */
    openIssue(issue: NewIssue): Create<Issue> {
        const { title, body, labels, labelIds } = issue.asked;
        if (blank(title)) {
            throw new ForgeError('empty');
        }
        const forge = this.forge();
        const sent: Record<string, Sent> = { title };
        if (body !== undefined) {
            sent[forge === 'gitlab' ? 'description' : 'body'] = body;
        }
        if (labels.length > 0) {
            if (forge === 'github') {
                sent['labels'] = labels;
            } else if (forge === 'gitlab' && !labels.some((label) => label.includes(','))) {
                sent['labels'] = labels.join(',');
            } else {
                throw new ForgeError('unsupported');
            }
        }
        if (labelIds.length > 0) {
            if (forge !== 'forgejo') {
                throw new ForgeError('unsupported');
            }
            labelIds.forEach(numbered);
            sent['labels'] = labelIds;
        }
        return new Create(forge, this.#send('/issues', sent), (on, body) => Issue.one(on, body));
    }

    /** The flow that lists the pull requests `which` names, the most recently changed first. */
    pulls(which: Which): Listing<PullRequest> {
        const forge = this.forge();
        const size = this.#size();
        const state = stateOf(which, forge);
        const tail = {
            github: `/pulls?state=${state}&sort=updated&direction=desc&per_page=${size}`,
            gitlab: `/merge_requests?state=${state}&order_by=updated_at&sort=desc&per_page=${size}`,
            forgejo: `/pulls?state=${state}&sort=recentupdate&limit=${size}`,
        }[forge];
        return new Listing(this, this.#url + tail, (on, body) => PullRequest.page(on, body));
    }

    /**
     * The flow that reads the pull request `number`: it, or nothing where there is none.
     *
     * @throws {ForgeError} `bad_name` where `number` is not a whole number of none or more
     */
    pull(number: number): Get<PullRequest> {
        const pulls = this.forge() === 'gitlab' ? 'merge_requests' : 'pulls';
        return new Get(this.forge(), this.#get(`/${pulls}/${numbered(number)}`), (on, body) =>
            PullRequest.one(on, body),
        );
    }

    /**
     * The flow that opens `pull`, and reads it as it was opened.
     *
     * @throws {ForgeError} `empty` where its title or either branch is blank
     */
    openPull(pull: NewPull): Create<PullRequest> {
        const { title, head, base, body, draft } = pull.asked;
        if (blank(title) || blank(head) || blank(base)) {
            throw new ForgeError('empty');
        }
        const forge = this.forge();
        const gitlab = forge === 'gitlab';
        let marked = '';
        if (draft && gitlab) {
            marked = GITLAB_DRAFT;
        } else if (draft && forge === 'forgejo') {
            marked = FORGEJO_DRAFT;
        }
        const sent: Record<string, Sent> = {
            title: marked + title,
            [gitlab ? 'source_branch' : 'head']: head,
            [gitlab ? 'target_branch' : 'base']: base,
        };
        if (body !== undefined) {
            sent[gitlab ? 'description' : 'body'] = body;
        }
        if (forge === 'github') {
            sent['draft'] = draft;
        }
        const pulls = gitlab ? '/merge_requests' : '/pulls';
        return new Create(forge, this.#send(pulls, sent), (on, body) => PullRequest.one(on, body));
    }

    /**
     * The flow that lists the commits reachable from `reference`, a branch, a tag or a commit, or
     * from the default branch where it names none, the newest first. On Forgejo, what each commit
     * changed is not asked for, which it would otherwise work out for every one.
     *
     * @throws {ForgeError} `bad_name` where `reference` is empty or longer than is read
     */
    commits(reference?: string): Listing<Commit> {
        const forge = this.forge();
        const size = this.#size();
        const tail = {
            github: `/commits?per_page=${size}`,
            gitlab: `/repository/commits?per_page=${size}`,
            forgejo: `/commits?limit=${size}&stat=false&verification=false&files=false`,
        }[forge];
        const listing = new Listing(this, this.#url + tail, (on, body) => Commit.page(on, body));
        if (reference === undefined) {
            return listing;
        }
        return listing.asking(forge === 'gitlab' ? 'ref_name' : 'sha', queried(reference));
    }

    /**
     * The flow that reads the commit `sha`, or the one a branch or a tag names: it, or nothing
     * where there is none.
     *
     * @throws {ForgeError} `bad_name` where `sha` is empty, `.` or `..`, or longer than is read
     */
    commit(sha: string): Get<Commit> {
        const named = segment(sha);
        const tail = {
            github: `/commits/${named}`,
            gitlab: `/repository/commits/${named}`,
            forgejo: `/git/commits/${named}`,
        }[this.forge()];
        return new Get(this.forge(), this.#get(tail), (on, body) => Commit.one(on, body));
    }

    /**
     * The flow that lists the releases, the newest first. GitHub and Forgejo list drafts only to a
     * token that may push.
     */
    releases(): Listing<Release> {
        const forge = this.forge();
        const first = `${this.#url}/releases?${sizedBy(forge)}=${this.#size()}`;
        return new Listing(this, first, (on, body) => Release.page(on, body));
    }

    /**
     * The flow that reads the release of the tag `tag`: it, or nothing where there is none.
     *
     * @throws {ForgeError} `bad_name` where `tag` is empty, `.` or `..`, or longer than is read
     */
    release(tag: string): Get<Release> {
        const named = segment(tag);
        const tail = this.forge() === 'gitlab' ? `/releases/${named}` : `/releases/tags/${named}`;
        return new Get(this.forge(), this.#get(tail), (on, body) => Release.one(on, body));
    }

    /**
     * The flow that publishes `release`, and reads it as it was published.
     *
     * @throws {ForgeError} `empty` where its tag is blank, and `unsupported` where it is a draft or
     *   a pre-release on GitLab, which has neither
     */
    publish(release: NewRelease): Create<Release> {
        const { tag, target, name, body, draft, prerelease } = release.asked;
        if (blank(tag)) {
            throw new ForgeError('empty');
        }
        const forge = this.forge();
        const gitlab = forge === 'gitlab';
        if (gitlab && (draft || prerelease)) {
            throw new ForgeError('unsupported');
        }
        const sent: Record<string, Sent> = { tag_name: tag };
        if (target !== undefined) {
            sent[gitlab ? 'ref' : 'target_commitish'] = target;
        }
        if (name !== undefined) {
            sent['name'] = name;
        }
        if (body !== undefined) {
            sent[gitlab ? 'description' : 'body'] = body;
        }
        if (!gitlab) {
            sent['draft'] = draft;
            sent['prerelease'] = prerelease;
        }
        return new Create(forge, this.#send('/releases', sent), (on, body) =>
            Release.one(on, body),
        );
    }

    /**
     * The flow that comments `text` on the issue `number`.
     *
     * @throws {ForgeError} `empty` where `text` is blank, and `bad_name` where `number` is not a
     *   whole number of none or more
     */
    commentOnIssue(number: number, text: string): Create<Comment> {
        return this.#comment(`/issues/${numbered(number)}/notes`, number, text);
    }

    /**
     * The flow that comments `text` on the pull request `number`: on GitHub and Forgejo as on an
     * issue, which shares its numbers, and on GitLab as a note on the merge request.
     *
     * @throws {ForgeError} `empty` where `text` is blank, and `bad_name` where `number` is not a
     *   whole number of none or more
     */
    commentOnPull(number: number, text: string): Create<Comment> {
        return this.#comment(`/merge_requests/${numbered(number)}/notes`, number, text);
    }

    /** The flow that comments `text` at `notes` on GitLab, and on the issue `number` elsewhere. */
    #comment(notes: string, number: number, text: string): Create<Comment> {
        if (blank(text)) {
            throw new ForgeError('empty');
        }
        const tail = this.forge() === 'gitlab' ? notes : `/issues/${numbered(number)}/comments`;
        return new Create(this.forge(), this.#send(tail, { body: text }), (on, body) =>
            Comment.one(on, body),
        );
    }

    /**
     * The flow that reads the file at `path` on `branch`, a branch, a tag or a commit, with what a
     * write names to replace it.
     *
     * @throws {ForgeError} `bad_path` where `path` is not a file's path, and `bad_name` where
     *   `branch` is empty or longer than is read
     */
    file(branch: string, path: string): ReadFile {
        const checked = checkedPath(path);
        const reference = queried(branch);
        const tail =
            this.forge() === 'gitlab'
                ? `/repository/files/${escaped(checked)}?ref=${reference}`
                : `/contents/${pathSegments(checked)}?ref=${reference}`;
        return new ReadFile(this, checked, this.#get(tail));
    }

    /**
     * The flow that writes `change` on `branch` as one commit, each of its files compared with what
     * it expects.
     *
     * GitHub takes one file through its contents API and several through its Git data API, which
     * writes each file as a plain file; Forgejo takes one through its contents API and several
     * through its own API of changed files; GitLab takes any through its commits API.
     *
     * @throws {ForgeError} `bad_name` where `branch` names nothing or a revision is empty or longer
     *   than is read; `bad_path` where a path is not a file's; `empty` where the message is blank
     *   or the change writes no file; and `too_many` where it writes more than
     *   {@link MOST_CHANGED} files or one twice
     */
    commitFiles(branch: string, change: Change): Committing {
        segment(branch);
        if (change.isEmpty() || blank(change.message())) {
            throw new ForgeError('empty');
        }
        if (change.len() > MOST_CHANGED) {
            throw new ForgeError('too_many');
        }
        const paths = new Set<string>();
        for (const { path, revision } of change.files()) {
            if (paths.has(checkedPath(path))) {
                throw new ForgeError('too_many');
            }
            paths.add(path);
            const named = revision?.asStr();
            if (named !== undefined && (named === '' || utf8(named).length > MOST_NAME)) {
                throw new ForgeError('bad_name');
            }
        }
        return new Committing(this, branch, change, this.#whole(branch, change));
    }

    /**
     * The flow that reads the branch `name`: it, or nothing where there is none.
     *
     * @throws {ForgeError} `bad_name` where `name` is empty, `.` or `..`, or longer than is read
     */
    branch(name: string): Get<Branch> {
        const named = segment(name);
        const tail =
            this.forge() === 'gitlab' ? `/repository/branches/${named}` : `/branches/${named}`;
        return new Get(this.forge(), this.#get(tail), (on, body) => Branch.one(on, body));
    }

    /**
     * The flow that makes the branch `name` at the commit `from`, and reads it as it was made.
     *
     * A branch is made from a commit's full sha alone, as a branch or a tag named in its place
     * would be read as each forge reads it, which differs, and a short sha as GitHub reads none.
     *
     * @throws {ForgeError} `bad_name` where `name` is empty, `.` or `..`, or longer than is read,
     *   or `from` is not a full sha of 40 or 64 lower-case hexadecimal digits. The forge refuses a
     *   branch that is there as `conflict`, and a commit that is not there as `missing` or
     *   `conflict`, as it tells them.
     */
    createBranch(name: string, from: string): Create<Branch> {
        segment(name);
        if (!/^(?:[0-9a-f]{40}|[0-9a-f]{64})$/u.test(from)) {
            throw new ForgeError('bad_name');
        }
        const forge = this.forge();
        let request: HttpRequest;
        if (forge === 'github') {
            request = this.#send('/git/refs', { ref: HEADS + name, sha: from });
        } else if (forge === 'gitlab') {
            const tail = `/repository/branches?branch=${queried(name)}&ref=${escaped(from)}`;
            request = this.#send(tail, {});
        } else {
            request = this.#send('/branches', { new_branch_name: name, old_ref_name: from });
        }
        return new Create(forge, request, (on, body) => Branch.made(on, body), true);
    }

    /**
     * The flow that lists the entries of the tree at `reference`, a branch, a tag or a commit,
     * below `path`, or below its root where it names none, however deep, each with its path from
     * the root.
     *
     * GitHub answers it in one page, which it cuts short past its own limit, and the listing is not
     * whole where it does; Forgejo and GitLab page it.
     *
     * @throws {ForgeError} `bad_path` where `path` is not a path, and `bad_name` where `reference`
     *   names nothing
     */
    tree(reference: string, path?: string): Listing<Entry> {
        const below = path === undefined ? undefined : checkedPath(path);
        const forge = this.forge();
        const size = this.#size();
        let tail: string;
        if (forge === 'gitlab') {
            const at = below === undefined ? '' : `path=${percentForm(below)}&`;
            tail = `/repository/tree?${at}ref=${queried(reference)}&recursive=true&per_page=${size}`;
        } else {
            const at = below === undefined ? '' : `:${pathSegments(below)}`;
            const query = forge === 'github' ? 'recursive=1' : `recursive=true&per_page=${size}`;
            tail = `/git/trees/${segment(reference)}${at}?${query}`;
        }
        return new Listing(this, this.#url + tail, (on, body) => Entry.page(on, below ?? '', body));
    }

    /**
     * The flow that reads every check of the commit `sha`: its check runs and its statuses on
     * GitHub, each in the order the forge lists them, its statuses elsewhere, the latest of each
     * name on GitHub and Forgejo and of each job on GitLab. GitHub and Forgejo take a branch or a
     * tag in place of a commit; GitLab takes a commit's sha alone.
     *
     * Each listing is read within the limits a listing is, and what was found is not whole where
     * either stopped at them.
     *
     * @throws {ForgeError} `bad_name` where `sha` is empty, `.` or `..`, or longer than is read
     */
    checks(sha: string): Checking {
        const named = segment(sha);
        const forge = this.forge();
        const size = this.#size();
        const runs =
            forge === 'github'
                ? new Listing(
                      this,
                      `${this.#url}/commits/${named}/check-runs?per_page=${String(size)}`,
                      (_, body) => Check.runs(body),
                  )
                : undefined;
        let tail = `/commits/${named}/status?per_page=${String(size)}`;
        if (forge === 'gitlab') {
            tail = `/repository/commits/${named}/statuses?per_page=${String(size)}`;
        } else if (forge === 'forgejo') {
            tail = `/commits/${named}/status?limit=${String(size)}`;
        }
        return new Checking(
            runs,
            new Listing(this, this.#url + tail, (on, body) => Check.statuses(on, body)),
        );
    }

    /**
     * The flow that reads what the branch `name` requires of a pull request into it before it is
     * merged.
     *
     * @throws {ForgeError} `bad_name` where `name` is empty, `.` or `..`, or longer than is read
     */
    requiredChecks(name: string): Requiring {
        const named = segment(name);
        const branch =
            this.forge() === 'gitlab' ? `/repository/branches/${named}` : `/branches/${named}`;
        const first = `${this.#url}/rules/branches/${named}?per_page=${String(this.#size())}`;
        const rules = new Listing(this, first, (_, body) => Requiring.rules(body));
        return new Requiring(this, this.#get(branch), rules);
    }

    /**
     * The flow that keeps the comment `marker` names on what it is `on` up to date with `text`,
     * which is written with the marker after it.
     *
     * @throws {ForgeError} `empty` where `text` is blank, and `bad_name` where the number is not a
     *   whole number of none or more, or is larger than {@link MOST_NUMBER}, or the marker is
     *   blank, longer than {@link MOST_NAME}, on more than one line, holds `--`, `<` or `>`, or
     *   starts or ends with `-`
     */
    keepComment(on: On, marker: string, text: string): Keeping {
        if (blank(text)) {
            throw new ForgeError('empty');
        }
        const number = numbered(on.number);
        if (!marked(marker)) {
            throw new ForgeError('bad_name');
        }
        const forge = this.forge();
        const size = String(this.#size());
        let tail = `/issues/${number}/comments?per_page=${size}`;
        if (forge === 'gitlab') {
            const notes = on.pull ? 'merge_requests' : 'issues';
            tail = `/${notes}/${number}/notes?sort=asc&order_by=created_at&per_page=${size}`;
        } else if (forge === 'forgejo') {
            tail = `/issues/${number}/comments`;
        }
        const line = `<!-- ${marker} -->`;
        const list = new Listing(this, this.#url + tail, (at, body) => Comment.page(at, body));
        return new Keeping(this, on, line, `${text}\n\n${line}`, list);
    }

    /**
     * The one request that writes `change` on `branch`, where the forge takes it whole; on GitHub,
     * of its first file alone, which is all it writes where it is the one file the change writes.
     */
    #whole(branch: string, change: Change): HttpRequest {
        const message = change.message();
        const files = change.files();
        const forge = this.forge();
        if (forge === 'gitlab') {
            const actions = files.map(({ word, path, content, revision }) => {
                const action: Record<string, Sent> = { action: word, file_path: path };
                if (content !== undefined) {
                    action['content'] = base64(content);
                    action['encoding'] = 'base64';
                }
                if (revision !== undefined) {
                    action['last_commit_id'] = revision.asStr();
                }
                return action;
            });
            const body = { branch, commit_message: message, actions };
            return this.#sealed('POST', '/repository/commits', body);
        }
        if (forge === 'forgejo' && files.length > 1) {
            const changed = files.map(({ word, path, content, revision }) => {
                const written: Record<string, Sent> = { operation: word, path };
                if (content !== undefined) {
                    written['content'] = base64(content);
                }
                if (revision !== undefined) {
                    written['sha'] = revision.asStr();
                }
                return written;
            });
            return this.#sealed('POST', '/contents', { branch, message, files: changed });
        }
        // A change writes a file, which `commitFiles` has made sure of.
        const [{ word, path, content, revision }] = files as [(typeof files)[number]];
        let method: 'DELETE' | 'POST' | 'PUT' = 'PUT';
        if (word === 'delete') {
            method = 'DELETE';
        } else if (forge === 'forgejo' && word === 'create') {
            method = 'POST';
        }
        const body: Record<string, Sent> = { message, branch };
        if (content !== undefined) {
            body['content'] = base64(content);
        }
        if (revision !== undefined) {
            body['sha'] = revision.asStr();
        }
        return this.#sealed(method, `/contents/${pathSegments(path)}`, body);
    }

    /** A request sending `body` as JSON with `method` to `tail` below it, sealed, as it holds what a file holds. */
    #sealed(
        method: 'POST' | 'PUT' | 'DELETE',
        tail: string,
        body: Readonly<Record<string, Sent>>,
    ): HttpRequest {
        return this.#api.request(method, this.#url + tail, Secret.of(bodyOf(body)));
    }

    /** How many items a page of its listings asks for. */
    #size(): number {
        return this.#api.readWithin().pageOn(this.forge());
    }

    /** A request reading `tail` below it. */
    #get(tail: string): HttpRequest {
        return this.#api.request('GET', this.#url + tail);
    }

    /** A request posting `sent` as JSON to `tail` below it. */
    #send(tail: string, sent: Readonly<Record<string, Sent>>): HttpRequest {
        return this.#api.request('POST', this.#url + tail, bodyOf(sent));
    }
}

/**
 * `number`, an issue's, a pull request's or a label's, as a path writes it: a whole number of none
 * or more, and no larger than {@link MOST_NUMBER}.
 *
 * @throws {ForgeError} `bad_name` where it is no such number
 */
function numbered(number: number): string {
    if (!Number.isInteger(number) || number < 0 || number > MOST_NUMBER) {
        throw new ForgeError('bad_name');
    }
    return String(number);
}

/**
 * Whether `marker` may be written inside an HTML comment, and found there alone: a line of no more
 * than {@link MOST_NAME} bytes, not blank, that neither holds `--`, `<` or `>` nor starts or ends
 * with `-`, any of which would end the comment early or leave it open.
 */
function marked(marker: string): boolean {
    return (
        !blank(marker) &&
        utf8(marker).length <= MOST_NAME &&
        !marker.includes('--') &&
        !marker.startsWith('-') &&
        !marker.endsWith('-') &&
        !/[<>\n\r]/u.test(marker)
    );
}

/** Whether `text` holds nothing but white space. */
function blank(text: string): boolean {
    return /^\p{White_Space}*$/u.test(text);
}

/** `name` as one segment of a path: every byte but a letter, a digit and `-._~` escaped. */
function escaped(name: string): string {
    return percentEncode(name);
}

/**
 * `name`, a tag, a branch or a commit, as one segment of a path.
 *
 * @throws {ForgeError} `bad_name` where it is empty, `.` or `..`, or longer than {@link MOST_NAME}
 */
function segment(name: string): string {
    if (['', '.', '..'].includes(name) || utf8(name).length > MOST_NAME) {
        throw new ForgeError('bad_name');
    }
    return escaped(name);
}

/**
 * `name`, a branch or a commit, as a value of a form's query: a space as `+`, and every byte but a
 * letter, a digit and `*-._` escaped.
 *
 * @throws {ForgeError} `bad_name` where it is empty or longer than {@link MOST_NAME}
 */
function queried(name: string): string {
    if (name === '' || utf8(name).length > MOST_NAME) {
        throw new ForgeError('bad_name');
    }
    return percentForm(name);
}
