// A forge's API, what is asked of it beside its repositories, and what a repository is asked to
// make.

import { longerThan, trimmedEnd } from '@nightworksio/lunarlight-bytes';
import {
    Base,
    Credential,
    type HttpRequest,
    type Plain,
    httpRequest,
    isSegmentValue,
} from '@nightworksio/lunarlight-http';
import type { Json } from '@nightworksio/lunarlight-json';
import { Secret, SecretText } from '@nightworksio/lunarlight-secret';

import {
    type Finding,
    type InstallationToken,
    type Installed,
    Narrowing,
    type Revoking,
    finding,
    minting,
    revoking,
} from './app.ts';
import { ForgeError } from './error.ts';
import {
    AGENT,
    type Forge,
    GITHUB_MEDIA,
    GITHUB_VERSION,
    Limits,
    type Token,
    publicApi,
} from './forge.ts';
import { type Batch, type Member, batch } from './batch.ts';
import type { Create } from './flow.ts';
import type { Listing } from './listing.ts';
import { MOST_GITLAB_NAMES, MOST_NUMBER, MOST_PATH, escaped } from './names.ts';
import { type Owner, organization, user } from './owner.ts';
import { type Querying, type Variables, connection, querying } from './query.ts';
import { Repository } from './repository.ts';

/** The JSON the forges other than GitHub answer in, and every body is sent as. */
const JSON_MEDIA = 'application/json';

/**
 * The token an API's requests carry, checked when it was given: whether it is a job's, which GitLab
 * takes in a header of its own, and the token.
 */
interface Access {
    readonly job: boolean;
    readonly credential: Credential;
}

/**
 * A forge's API: where it answers, the token each request carries, who it says asks, and the
 * limits its answers are read within. It shows no token where it is printed.
 */
export class Api {
    readonly #forge: Forge;
    readonly #base: string;
    readonly #token: Access | undefined;
    readonly #agent: string;
    readonly #limits: Limits;
    readonly #graphql: string | undefined;

    private constructor(
        forge: Forge,
        base: string,
        token?: Access,
        agent: string = AGENT,
        limits: Limits = new Limits(),
        graphql?: string,
    ) {
        this.#forge = forge;
        this.#base = base;
        this.#token = token;
        this.#agent = agent;
        this.#limits = limits;
        this.#graphql = graphql;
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

    /**
     * The same API, each request carrying `token`: a {@link ForgeError} of `bad_token` where it is
     * empty, or holds a byte that is not printable ASCII or a space, or a space at an end, as its
     * header would not carry it as it is.
     */
    token(token: Token): Api {
        let credential: Credential;
        try {
            credential = Credential.of(token.secret);
        } catch {
            throw new ForgeError('bad_token');
        }
        const access = { job: token.job, credential };
        return new Api(this.#forge, this.#base, access, this.#agent, this.#limits, this.#graphql);
    }

    /**
     * The same API, each request saying it is sent by `agent`, in place of {@link AGENT}. An agent
     * that cannot be written as one header makes each request http's `HeaderError` where it is
     * made.
     */
    identified(agent: string): Api {
        return new Api(this.#forge, this.#base, this.#token, agent, this.#limits, this.#graphql);
    }

    /** The same API, read within `limits`. */
    limits(limits: Limits): Api {
        return new Api(this.#forge, this.#base, this.#token, this.#agent, limits, this.#graphql);
    }

    /** The forge. */
    forge(): Forge {
        return this.#forge;
    }

    /** Where it answers, with no `/` at the end: every request goes below it. */
    base(): string {
        return this.#base;
    }

    /**
     * The same API, its GraphQL API at `endpoint` rather than beside its REST API, where its
     * operator put it elsewhere: every query, the package's own and a caller's, is asked there, with
     * the same token.
     *
     * @throws {ForgeError} `bad_url` where `endpoint` is no URL a request is sent to, or is at
     *   another origin than the API's, where its token would go to another server than the one it
     *   was given for
     */
    graphqlAt(endpoint: string): Api {
        let at: Base;
        try {
            at = Base.endpoint(endpoint, 'allowed');
        } catch {
            // A `BaseError`, which is all `Base.endpoint` throws.
            throw new ForgeError('bad_url');
        }
        if (at.origin() !== Base.new(this.#base, 'allowed').origin()) {
            throw new ForgeError('bad_url', { origin: at.origin() });
        }
        const graphql = at.asStr();
        return new Api(this.#forge, this.#base, this.#token, this.#agent, this.#limits, graphql);
    }

    /**
     * Where its GraphQL API is, where {@link Api.graphqlAt} put it elsewhere than beside its REST
     * API.
     *
     * @internal
     */
    graphqlEndpoint(): string | undefined {
        return this.#graphql;
    }

    /**
     * The flow that asks its GraphQL API `query` with `variables`, a query that changes nothing, so
     * its request may be sent again where it failed in a way that may pass.
     */
    graphql(query: string, variables: Variables): Querying {
        return querying(this, query, variables, true);
    }

    /**
     * The flow that asks its GraphQL API the mutation `query` with `variables`: one that changes
     * what it names, so its request is not sent again on its own.
     */
    graphqlMutation(query: string, variables: Variables): Querying {
        return querying(this, query, variables, false);
    }

    /**
     * The listing of a connection a caller's `query` asks for, at the path `at` of the fields of its
     * data, such as `['repository', 'issues']`, read page by page as the package reads its own:
     * each page asked with `variables`, `$first` the items a page holds, as `graphqlFirst` holds
     * it, and `$after` the cursor the page before ended at, `null` on the first. The query declares
     * both and asks the connection for its `nodes` and its `pageInfo { hasNextPage endCursor }`,
     * and may ask its `totalCount`. Each node is listed as it was answered.
     *
     * The listing finds nothing where the first answer names no such connection, as where a field
     * on the path is `null`, or GitHub says the thing it asks of is not there; and is `missing`
     * where a later answer does, so the pages read before it are not taken for all of it.
     *
     * @throws {ForgeError} `bad_name` where `at` is empty or names an empty field, or `variables`
     *   is no object, which `$first` and `$after` are set in
     */
    connection(query: string, variables: Variables, at: readonly string[]): Listing<Json> {
        return connection(this, query, variables, at);
    }

    /**
     * The batch that asks `members` for their newest releases and tags, which asks neither until
     * `Batch.releases` and `Batch.tags` say how many, each in `light` fields until `Batch.fields`
     * says otherwise.
     *
     * @throws {ForgeError} `unsupported` on Forgejo, which has no GraphQL API, and where a member is
     *   not named as the forge's batch names one: by its path on GitHub and by its project id on
     *   GitLab; `bad_repository` where a path is not a repository's; `bad_name` where a project id
     *   is no whole number of one or more, or is larger than {@link MOST_NUMBER}; `empty` where
     *   there are no members; and `too_many` where there are more than GitLab lists of one
     *   connection, `GRAPHQL_MOST_FIRST`, or more than GitHub answers nodes in one query,
     *   `GRAPHQL_MOST_NODES`
     */
    batch(members: readonly Member[]): Batch {
        return batch(this, members);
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
        // The length is asked first, so a path of millions of slashes is never cut into its names.
        if (longerThan(path, MOST_PATH)) {
            throw new ForgeError('bad_repository');
        }
        const names = path.split('/');
        const gitlab = this.#forge === 'gitlab';
        const counted = gitlab
            ? names.length >= 2 && names.length <= MOST_GITLAB_NAMES
            : names.length === 2;
        const named = names.every(isSegmentValue);
        if (!counted || !named) {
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
     * The organization `login` names: on GitLab the group at the full path `login`, such as
     * `group/subgroup`, written as one segment, as GitLab names a group by its path.
     *
     * @throws {ForgeError} `bad_name` where `login` is empty, `.` or `..`, longer than is read, or
     *   holds a `/`, or on GitLab where it holds a name that is empty, `.` or `..`, or more names
     *   than a group's path, one fewer than {@link MOST_GITLAB_NAMES}
     */
    organization(login: string): Owner {
        return organization(this, login);
    }

    /**
     * The user `login` names.
     *
     * @throws {ForgeError} `bad_name` where `login` is empty, `.` or `..`, longer than is read, or
     *   holds a `/`
     */
    user(login: string): Owner {
        return user(this, login);
    }

    /**
     * The flow that looks up the app's installation where `installed` says, its requests carrying
     * the app's JWT as this API's token: the installation, or nothing where the app is not
     * installed there. Looked up by an owner's login, it is asked of the organization and, where
     * that has none, of the user.
     *
     * @throws {ForgeError} `unsupported` on GitLab and Forgejo, which have no apps;
     *   `bad_repository` where a repository is not `owner/name`; and `bad_name` where a login is
     *   empty, `.` or `..`, or longer than is read, or an id is no whole number of none or more up
     *   to {@link MOST_NUMBER}
     */
    installation(installed: Installed): Finding {
        return finding(this, installed);
    }

    /**
     * The flow that asks GitHub for a token of the installation `id`, narrowed as `narrowing` says,
     * its request carrying the app's JWT as this API's token: the token GitHub made, which
     * {@link InstallationToken.within} holds to what was asked for. Sent twice, it makes two.
     *
     * @throws {ForgeError} `unsupported` on GitLab and Forgejo, `bad_name` where `id` is no whole
     *   number of none or more up to {@link MOST_NUMBER}, and as the narrowing is refused
     */
    installationToken(
        id: number,
        narrowing: Narrowing = new Narrowing(),
    ): Create<InstallationToken> {
        return minting(this, id, narrowing);
    }

    /**
     * The flow that revokes the installation token this API carries, with itself.
     *
     * @throws {ForgeError} `unsupported` on GitLab and Forgejo
     */
    revokeInstallationToken(): Revoking {
        return revoking(this);
    }

    /**
     * A request with `method` to `url`, with the headers the forge reads and the token, and `body`
     * where it has one: a `Secret` where it holds what a file holds, so that it is not shown. A URL
     * the forge led to is held as it was given, its signed query a secret; one written here is
     * plain. It is made through http's `httpRequest`, so an agent that cannot be written as one
     * header, which would end the header and add another, is a `HeaderError`.
     *
     * @internal
     */
    request(
        method: 'GET' | 'POST' | 'PUT' | 'PATCH' | 'DELETE',
        url: string | SecretText,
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
                headers.push(['JOB-TOKEN', token.credential.value()]);
            } else {
                const scheme = this.#forge === 'forgejo' ? 'token' : 'Bearer';
                headers.push(['Authorization', token.credential.under(scheme)]);
            }
        }
        if (body !== undefined) {
            headers.push(['Content-Type', SecretText.of(JSON_MEDIA)]);
        }
        return httpRequest({
            method,
            url: SecretText.of(url),
            headers,
            body,
            mostBytes: this.#limits.mostAnswer(),
        });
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
