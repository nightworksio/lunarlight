// A forge's API, what is asked of it beside its repositories, and what a repository is asked to
// make.

import { longerThan, trimmedEnd } from '@nightworksio/lunarlight-shared';
import {
    Base,
    Credential,
    type HttpRequest,
    type Plain,
    type Send,
    httpRequest,
    isSegmentValue,
} from '@nightworksio/lunarlight-http';
import type { PrivateKey } from '@nightworksio/lunarlight-crypto';
import { Secret, SecretText } from '@nightworksio/lunarlight-secret';

import {
    type App,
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
import type { Create } from './flow.ts';
import { apiAt } from './hosts.ts';
import { Minting } from './minted.ts';
import { type Now, Renewing, type Tokens } from './tokens.ts';
import { MOST_GITLAB_NAMES, MOST_NUMBER, MOST_PATH, escaped } from './names.ts';
import { type Owner, organization, user } from './owner.ts';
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
     * The API of the instance of `forge` whose web pages are below `root`, as {@link apiAt} finds
     * it: the same instance address a sign-in to it is asked at, its path kept on every request.
     *
     * @throws {ForgeError} as {@link apiAt} refuses
     */
    static instance(forge: Forge, root: string): Api {
        return Api.at(forge, apiAt(forge, root));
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
     * A sender that sends each request through `send` with a token of `tokens` written on it where
     * it goes to this API's origin, a new one asked for `RENEWED_BEFORE` the one it holds ends
     * by `clock`. The API it is made from is best made with no token of its own: its requests carry
     * the one written here in its place.
     */
    renewing(send: Send, tokens: Tokens, clock: Now): Renewing {
        return Renewing.of(this, send, tokens, clock);
    }

    /**
     * Whether the token its requests carry is a CI job's.
     */
    jobToken(): boolean {
        return this.#token?.job === true;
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
     *   holds a character no login of the forge has, as {@link Api.user} says, or on GitLab where it
     *   holds a name that is empty, `.` or `..`, or more names than a group's path, one fewer than
     *   {@link MOST_GITLAB_NAMES}
     */
    organization(login: string): Owner {
        return organization(this, login);
    }

    /**
     * The user `login` names.
     *
     * A login is written into searches as well as paths, where a space or a `:` would begin another
     * term and ask for more than the owner's. So one is taken only in the characters its forge names
     * accounts by: ASCII letters and digits, `-` and `_`, and on GitHub an app's `[bot]` at the end;
     * on GitLab `.` as well; and on Forgejo `.`, and the `@`, `:` and letters past ASCII of an
     * account federated from another server, such as `@ana@example.com`.
     *
     * @throws {ForgeError} `bad_name` where `login` is empty, `.` or `..`, longer than is read, or
     *   holds a character no login of the forge has
     */
    user(login: string): Owner {
        return user(this, login);
    }

    /**
     * How the tokens of the installation `installed` names are made, of the app `app` whose private
     * key is `key`: each reaches all the installation does until it is narrowed.
     *
     * {@link Minting.through} makes the source of tokens that {@link Api.renewing} takes. A token
     * this API carries is not used.
     *
     * @throws {ForgeError} `unsupported` on GitLab and Forgejo, which have no apps; `empty` where
     *   the app's issuer is empty; `unsigned` where the key is none RS256 takes; `bad_url` where the
     *   host of the API is not one a secret is bound to; and as {@link Api.installation} refuses
     *   `installed`
     */
    minting(app: App, key: PrivateKey, installed: Installed): Minting {
        return Minting.of(this, app, key, installed);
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
     * A request with `method` to `path` below the API, with the headers the forge reads and the
     * token, for an endpoint this package has no flow for, and with `body`, JSON, where it is given:
     * a `Secret` where it holds what is not to be shown. `path` is written as the forge's
     * documentation writes one, `/repos/acme/app/actions/caches?per_page=100`, each name in it
     * escaped by the caller, as `encodeURIComponent` escapes one.
     *
     * The token goes wherever the request does, so a path is taken only where every client sends it
     * below the API's own base: it begins with one `/`, holds no empty name and no `.` or `..` name,
     * a dot or a `/` escaped or not, as a server may read an escaped one as it is, and is printable
     * ASCII with no `\` and no `#`. No URL, no other host and no login can be written so. The URL is
     * shown where the request is, so a secret does not go in it.
     *
     * @throws {ForgeError} `bad_path` where `path` is not such a path
     */
    asking(
        method: 'GET' | 'POST' | 'PUT' | 'PATCH' | 'DELETE',
        path: string,
        body?: string | Secret,
    ): HttpRequest {
        const url = `${this.#base}${path}`;
        if (!Base.new(this.#base, 'allowed').holds(url) || !staysBelow(path)) {
            throw new ForgeError('bad_path');
        }
        return this.request(method, url, body);
    }

    /**
     * A request with `method` to `url`, with the headers the forge reads and the token, and `body`
     * where it has one: a `Secret` where it holds what a file holds, so that it is not shown. A URL
     * the forge led to is held as it was given, its signed query a secret; one written here is
     * plain. It is made through http's `httpRequest`, so an agent that cannot be written as one
     * header, which would end the header and add another, is a `HeaderError`.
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

/** What a path below an API is written in: printable ASCII but `\` and `#`. */
const WRITTEN = /^[\x21\x22\x24-\x5b\x5d-\x7e]*$/;

/**
 * Whether `path`, one a client sends below the base it is written after, is read there by the server
 * too: its characters are printable ASCII to its end, with no `\` a reader takes for a `/` and no
 * `#` a client cuts it at; none of its names is empty, so that nothing reads its beginning as a
 * host; and none is a dot segment once its escaped `/`, `\` and `.` are read as they are, as a
 * server that reads them so before it walks the path does. An escaped `/` stands otherwise, since
 * GitLab names a project so.
 */
function staysBelow(path: string): boolean {
    const named = path.replace(/\?.*/, '');
    const read = named.replaceAll(/%2e/gi, '.').replaceAll(/%2f|%5c/gi, '/');
    return (
        WRITTEN.test(path) &&
        !named.includes('//') &&
        !read.split('/').some((name) => name === '.' || name === '..')
    );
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
    /** What is asked for, as the pull requests' family sends it. */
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

/** What a pull request is changed to: its title, its text and the branch it is into, each left as it is where the edit names none. */
export class PullEdit {
    /** @internal */
    readonly asked: {
        readonly title: string | undefined;
        readonly body: string | undefined;
        readonly base: string | undefined;
    };

    /** An edit to `title`, `body` and `base`, which changes each it is given. */
    constructor(title?: string, body?: string, base?: string) {
        this.asked = { title, body, base };
    }

    /** The same edit, which titles the pull request `text`. */
    title(text: string): PullEdit {
        const { body, base } = this.asked;
        return new PullEdit(text, body, base);
    }

    /** The same edit, which gives the pull request `text`, empty for none. */
    body(text: string): PullEdit {
        const { title, base } = this.asked;
        return new PullEdit(title, text, base);
    }

    /** The same edit, which has the pull request merge into the branch `name`. */
    base(name: string): PullEdit {
        const { title, body } = this.asked;
        return new PullEdit(title, body, name);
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
