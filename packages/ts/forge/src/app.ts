// A GitHub App's installation tokens, as the Rust crate's `app` module holds them: the JWT the app
// asserts itself with, its installation looked up, and a token asked for it and read.

import { byBytes, longerThan, lower, secondIn, utf8 } from '@nightworksio/lunarlight-bytes';
import {
    JwtClaims,
    type PrivateKey,
    type SharedKey,
    type Sign,
    jwtHeader,
    sign as signed,
    signingInput,
} from '@nightworksio/lunarlight-crypto';
import {
    Credential,
    EARLIEST_TIMESTAMP,
    type Flow,
    type HttpRequest,
    type HttpResponse,
    LATEST_TIMESTAMP,
    type Send,
    type Step,
    run,
} from '@nightworksio/lunarlight-http';
import { type Node, quoted } from '@nightworksio/lunarlight-json';
import { inspectedAs, Secret } from '@nightworksio/lunarlight-secret';

import { Account } from './account.ts';
import { checked } from './answer.ts';
import type { Api } from './api.ts';
import { ForgeError } from './error.ts';
import { Create } from './flow.ts';
import type { Moment } from './moment.ts';
import { MOST_NAME, numbered, segment } from './names.ts';
import {
    at,
    atAny,
    items,
    malformed,
    maybe,
    maybeNumber,
    maybeText,
    members,
    number,
    root,
    text,
    textIn,
    type Members,
} from './read.ts';

/**
 * How long before the time it is signed at an app's JWT says it was issued, in seconds: GitHub's
 * own advice, so that a clock a little ahead of GitHub's does not make a JWT that is not yet good.
 */
export const APP_JWT_BACKDATED = 60;

/**
 * How long after the time it is signed at an app's JWT ends, in seconds, where the caller sets no
 * other: a minute short of the most GitHub takes, so that a clock a little ahead of GitHub's does
 * not make one it refuses as lasting too long.
 */
export const APP_JWT_LASTS: number = 9 * 60;

/**
 * The longest an app's JWT may last after the time it is signed at, in seconds: GitHub refuses one
 * that ends more than ten minutes ahead.
 */
export const MOST_APP_JWT: number = 10 * 60;

/** The most repositories an installation token may be narrowed to, by name and by id together. */
export const MOST_TOKEN_REPOSITORIES = 500;

/** The JOSE header of every app's JWT: RS256, the one algorithm GitHub takes. */
const HEADER: string = jwtHeader('RsaPkcs1Sha256');

/**
 * The permission GitHub gives every installation token, whatever it was asked for, which a
 * narrowed token may hold beside those it was asked for.
 */
const METADATA = ['metadata', 'read'] as const;

/**
 * A GitHub App, as it asserts itself to GitHub's API: by the JWT it signs with its private key,
 * under RS256.
 *
 * The JWT's header is `{"alg":"RS256","typ":"JWT"}`, and its claims `iat`,
 * {@link APP_JWT_BACKDATED} before the time it is signed at, `exp`, as long after it as the app
 * lasts, and `iss`, the app's issuer; in that order, with no space, so the bytes signed are the
 * same in every language. Each time is in whole seconds since 1970.
 */
export class App {
    readonly #issuer: string;
    readonly #lasts: number;

    private constructor(issuer: string, lasts: number) {
        this.#issuer = issuer;
        this.#lasts = lasts;
    }

    /**
     * The app `issuer` names: its client ID, which GitHub advises, or its app ID, both on its
     * settings page. Its JWT lasts {@link APP_JWT_LASTS}.
     */
    static of(issuer: string): App {
        return new App(issuer, APP_JWT_LASTS);
    }

    /**
     * The same app, its JWT lasting `seconds` after the time it is signed at, in whole seconds: at
     * least one, and at most {@link MOST_APP_JWT}.
     */
    lasting(seconds: number): App {
        const whole = Number.isNaN(seconds) ? 1 : Math.floor(seconds);
        return new App(this.#issuer, Math.min(Math.max(whole, 1), MOST_APP_JWT));
    }

    /** Its issuer. */
    issuer(): string {
        return this.#issuer;
    }

    /** How long its JWT lasts after the time it is signed at, in seconds. */
    lasts(): number {
        return this.#lasts;
    }

    /**
     * What it signs at `moment`: its JWT's header and claims, each JSON in base64url, joined by a
     * dot. The time is the whole second the moment is in.
     *
     * @throws {ForgeError} `empty` where its issuer is empty, and `unsigned` where the JWT would
     *   begin or end past what a timestamp holds
     */
    signingInput(moment: Moment): string {
        return signingInput(utf8(HEADER), utf8(this.#claims(moment)));
    }

    /**
     * Its JWT, signed at `moment` by `signer` with `key`, the app's private key: the signing input,
     * a dot, and the signature in base64url. It is a bearer's credential, so it is answered as a
     * secret, which {@link Token.access} carries to GitHub.
     *
     * @throws {ForgeError} as {@link App.signingInput} says, and `unsigned` where the signer does
     *   not sign with the key, with what it threw as {@link ForgeError.crypto}
     */
    async sign(signer: Sign, key: PrivateKey | SharedKey, moment: Moment): Promise<Secret> {
        const claims = this.#claims(moment);
        try {
            return await signed(signer, 'RsaPkcs1Sha256', key, utf8(HEADER), utf8(claims));
        } catch (error) {
            throw new ForgeError('unsigned', { crypto: error });
        }
    }

    /** Its claims at `moment`, as compact JSON. */
    #claims(moment: Moment): string {
        if (this.#issuer === '') {
            throw new ForgeError('empty');
        }
        const second = secondIn(moment.epochNanoseconds);
        const issued = second - APP_JWT_BACKDATED;
        const ends = second + this.#lasts;
        if (issued < EARLIEST_TIMESTAMP || ends > LATEST_TIMESTAMP) {
            throw new ForgeError('unsigned');
        }
        return new JwtClaims()
            .number('iat', issued)
            .number('exp', ends)
            .text('iss', this.#issuer)
            .written();
    }
}

/**
 * Where an app's installation is looked up: by its id; the one that reaches a repository,
 * `owner/name`; the one on an organization or a user's account; or the one on the account of an
 * owner's login, asked of the organization of that login and then of the user, as a login names
 * one or the other and nothing says which.
 */
export type Installed =
    | { readonly id: number }
    | { readonly repository: string }
    | { readonly organization: string }
    | { readonly user: string }
    | { readonly owner: string };

/** An app's installation on an account, as GitHub answers its lookup. */
export class Installation {
    readonly #id: number;
    readonly #app: number | undefined;
    readonly #slug: string | undefined;
    readonly #clientId: string | undefined;
    readonly #account: Account | undefined;
    readonly #target: string | undefined;
    readonly #selection: string | undefined;
    readonly #permissions: readonly (readonly [string, string])[];
    readonly #suspended: Moment | undefined;

    /** @internal */
    constructor(found: Members) {
        this.#id = number(found, 'id');
        this.#app = maybeNumber(found, 'app_id');
        this.#slug = maybeText(found, 'app_slug');
        this.#clientId = maybeText(found, 'client_id');
        this.#account = Account.maybe('github', maybe(found, 'account'));
        this.#target = maybeText(found, 'target_type');
        this.#selection = maybeText(found, 'repository_selection');
        this.#permissions = permissions(found);
        this.#suspended = atAny(maybeText(found, 'suspended_at'));
    }

    /** Its id, which a token is asked for by. */
    id(): number {
        return this.#id;
    }

    /** The id of the app it is of, where GitHub named it. */
    app(): number | undefined {
        return this.#app;
    }

    /**
     * The slug of the app it is of, as GitHub names the app in its URLs, where GitHub named it: what
     * the family's `app` reads the app by.
     */
    slug(): string | undefined {
        return this.#slug;
    }

    /** The client ID of the app it is of, where GitHub named it: what the app's JWT may name it by. */
    clientId(): string | undefined {
        return this.#clientId;
    }

    /** The account it is on, where GitHub named one: an enterprise's installation is on none. */
    account(): Account | undefined {
        return this.#account;
    }

    /** The kind of account it is on, as GitHub writes it: `Organization`, `User` or `Enterprise`. */
    target(): string | undefined {
        return this.#target;
    }

    /** Which of the account's repositories it reaches, as GitHub writes it: `all` or `selected`. */
    selection(): string | undefined {
        return this.#selection;
    }

    /** Each permission it was granted, GitHub's name with its level, by name. */
    permissions(): readonly (readonly [string, string])[] {
        return this.#permissions;
    }

    /** When it was suspended, where it is: a token asked for it is refused until it is not. */
    suspended(): Moment | undefined {
        return this.#suspended;
    }
}

/**
 * Each permission the member `permissions` of `found` names, by name, each level a text; none where
 * it is not written. Written as `null`, it is no object, as the crate reads it: an installation's,
 * and an app's that its family reads.
 *
 * @internal
 */
export function permissions(found: Members): (readonly [string, string])[] {
    const node = permissionsIn(found);
    return node === undefined ? [] : permissionsOf(node);
}

/**
 * The member `permissions` of `found`, where it is written, an object: the shape the crate reads
 * before it reads anything of what an object holds.
 */
function permissionsIn(found: Members): Node | undefined {
    const node = found.get('permissions');
    if (node !== undefined && node.kind !== 'object') {
        throw malformed();
    }
    return node;
}

/** Each permission `node`, an object, names at its level, sorted by name. */
function permissionsOf(node: Node): (readonly [string, string])[] {
    // A name written twice holds its later level, as serde_json's map keeps it.
    const read = new Map<string, string>();
    for (const member of node.children) {
        read.set(member.name(), textIn(member));
    }
    // By their UTF-8, as a Rust map orders its keys.
    return [...read].sort(([one], [other]) => byBytes(one, other));
}

/** The installation `body` holds. */
function installation(body: string): Installation {
    return new Installation(members(root(body)));
}

/**
 * The flow that looks an app's installation up: it, or nothing where the app is not installed
 * there, or GitHub shows none to the JWT. Every request carries the app's JWT, which its API's
 * token holds.
 */
export class Finding implements Flow<Installation | undefined> {
    readonly #first: HttpRequest;
    readonly #then: HttpRequest | undefined;
    // Whether the second request was sent, which `start` sets as every run begins.
    #second!: boolean;

    /** @internal */
    constructor(first: HttpRequest, then: HttpRequest | undefined) {
        this.#first = first;
        this.#then = then;
    }

    start(): HttpRequest {
        this.#second = false;
        return this.#first;
    }

    /**
     * @throws {ForgeError} where GitHub refuses, as it does a JWT it cannot check with `401`, or
     *   answers what is too long or not an installation
     */
    answer(response: HttpResponse): Step<Installation | undefined> {
        if (response.status === 404) {
            const next = this.#second ? undefined : this.#then;
            this.#second = true;
            return next === undefined
                ? { act: 'done', found: undefined }
                : { act: 'send', request: next };
        }
        return { act: 'done', found: installation(checked('github', response)) };
    }

    /** What the flow finds, each request sent by `send`, as `run` of the http package finds it. */
    run(send: Send): Promise<Installation | undefined> {
        return run(this, send);
    }
}

/**
 * What an installation token is narrowed to: some of the installation's repositories, by name or
 * by id, and some of its permissions, each at a level. Nothing narrowed asks for a token that
 * reaches all the installation reaches, with all its permissions. Each method answers a new one.
 */
export class Narrowing {
    /** @internal */
    readonly asked: {
        readonly repositories: readonly string[];
        readonly repositoryIds: readonly number[];
        readonly permissions: readonly (readonly [string, string])[];
    };

    constructor(
        repositories: readonly string[] = [],
        repositoryIds: readonly number[] = [],
        permissions: readonly (readonly [string, string])[] = [],
    ) {
        this.asked = {
            repositories: [...repositories],
            repositoryIds: [...repositoryIds],
            permissions: [...permissions],
        };
    }

    /** The same, reaching the repository `name` too, its name without its owner. */
    repository(name: string): Narrowing {
        const { repositories, repositoryIds, permissions } = this.asked;
        return new Narrowing([...repositories, name], repositoryIds, permissions);
    }

    /** The same, reaching the repository whose id is `id` too. */
    repositoryId(id: number): Narrowing {
        const { repositories, repositoryIds, permissions } = this.asked;
        return new Narrowing(repositories, [...repositoryIds, id], permissions);
    }

    /**
     * The same, holding the permission `name` at `level` too, each as GitHub names them:
     * `contents` at `read`, `pull_requests` at `write`.
     */
    permission(name: string, level: string): Narrowing {
        const { repositories, repositoryIds, permissions } = this.asked;
        return new Narrowing(repositories, repositoryIds, [...permissions, [name, level]]);
    }

    /** Whether nothing is narrowed. */
    whole(): boolean {
        const { repositories, repositoryIds, permissions } = this.asked;
        return repositories.length + repositoryIds.length + permissions.length === 0;
    }

    /**
     * The body a token is asked for with, where anything is narrowed: `repositories`,
     * `repository_ids` and `permissions`, each where it names any.
     *
     * @throws {ForgeError} `bad_name` where a repository's name is empty, `.` or `..`, holds a
     *   `/`, or is longer than is read, an id is no whole number of none or more up to
     *   {@link MOST_NUMBER}, or a permission or a level is empty; and `too_many` where more than
     *   {@link MOST_TOKEN_REPOSITORIES} are named, or a repository or a permission is named twice: a
     *   repository's name in either case, as GitHub reads one
     *
     * @internal
     */
    body(): string | undefined {
        const { repositories, repositoryIds, permissions } = this.asked;
        if (repositories.length + repositoryIds.length > MOST_TOKEN_REPOSITORIES) {
            throw new ForgeError('too_many');
        }
        for (const name of repositories) {
            if (name.includes('/') || longerThan(name, MOST_NAME)) {
                throw new ForgeError('bad_name');
            }
            segment(name);
        }
        repositoryIds.forEach(numbered);
        if (permissions.some(([name, level]) => name === '' || level === '')) {
            throw new ForgeError('bad_name');
        }
        const names = permissions.map(([name]) => name);
        if (
            [repositories.map((name) => lower(name)), repositoryIds, names].some((listed) =>
                twice(listed),
            )
        ) {
            throw new ForgeError('too_many');
        }
        if (this.whole()) {
            return undefined;
        }
        // Written in the order the crate writes them, each permission where it was named: an object
        // of JavaScript's would put a name that reads as a number first.
        const body: string[] = [];
        if (repositories.length > 0) {
            body.push(`"repositories":[${repositories.map((name) => quoted(name)).join(',')}]`);
        }
        if (repositoryIds.length > 0) {
            body.push(`"repository_ids":[${repositoryIds.map(String).join(',')}]`);
        }
        if (permissions.length > 0) {
            const levels = permissions.map(([name, level]) => `${quoted(name)}:${quoted(level)}`);
            body.push(`"permissions":{${levels.join(',')}}`);
        }
        return `{${body.join(',')}}`;
    }
}

/** Whether `listed` holds one item twice. */
function twice(listed: readonly unknown[]): boolean {
    return new Set(listed).size !== listed.length;
}

/** A repository an installation token reaches, as GitHub's answer names it. */
export class Reached {
    readonly #id: number;
    readonly #name: string;
    readonly #fullName: string;

    /** @internal */
    constructor(found: Members) {
        this.#id = number(found, 'id');
        this.#name = text(found, 'name');
        this.#fullName = text(found, 'full_name');
    }

    /** Its id. */
    id(): number {
        return this.#id;
    }

    /** Its name, without its owner. */
    name(): string {
        return this.#name;
    }

    /** Its owner's login and its name, joined by `/`. */
    fullName(): string {
        return this.#fullName;
    }
}

/**
 * An installation token GitHub made: the token, which reaches what the installation reaches as
 * narrowed, held as a secret, and when it expires, an hour after it was made. It shows no token
 * where it is printed.
 */
export class InstallationToken {
    readonly #token: Secret;
    readonly #expires: Moment;
    readonly #permissions: readonly (readonly [string, string])[];
    readonly #selection: string | undefined;
    readonly #repositories: readonly Reached[] | undefined;

    /**
     * The token `found` holds, read in the order the Rust crate reads it: each member's type, then
     * the token, held to the rule every token written into a header is, as http's `Credential`
     * says, here where GitHub answered it, so that one that fails is no token, said of the forge,
     * and not refused later as a token the caller gave; then its expiry and its levels.
     *
     * @internal
     */
    constructor(found: Members) {
        const token = text(found, 'token');
        const expires = text(found, 'expires_at');
        const levels = permissionsIn(found);
        this.#selection = maybeText(found, 'repository_selection');
        const reached = maybe(found, 'repositories');
        this.#repositories =
            reached === undefined
                ? undefined
                : items(reached).map((node) => new Reached(members(node)));
        if (Credential.refusal(token) !== undefined) {
            throw new ForgeError('no_token');
        }
        this.#token = Secret.of(token);
        this.#expires = at(expires);
        this.#permissions = levels === undefined ? [] : permissionsOf(levels);
    }

    /** The token, which {@link Token.access} carries to GitHub until it expires. */
    token(): Secret {
        return this.#token;
    }

    /** When it expires. */
    expires(): Moment {
        return this.#expires;
    }

    /** Each permission it holds, GitHub's name with its level, by name, where the answer named them. */
    permissions(): readonly (readonly [string, string])[] {
        return this.#permissions;
    }

    /** Which of the installation's repositories it reaches, as GitHub writes it: `all` or `selected`. */
    selection(): string | undefined {
        return this.#selection;
    }

    /** The repositories it reaches, where GitHub's answer named them, as it does where it was narrowed to some. */
    repositories(): readonly Reached[] | undefined {
        return this.#repositories;
    }

    /**
     * Whether it reaches no more than `narrowing` asked for, as GitHub's answer says: where
     * permissions were asked for, it holds each at the level asked and no other but `metadata` at
     * `read`, which GitHub gives every token; and where repositories were asked for, its answer
     * names those and no other, each by its name or its id as it was asked for. A name is GitHub's,
     * which takes `Hello-World` for `hello-world`, so names are compared with ASCII's case set aside,
     * as a repository's name is ASCII. A token that holds more is one to revoke, not to use.
     */
    within(narrowing: Narrowing): boolean {
        const { repositories, repositoryIds, permissions: asked } = narrowing.asked;
        const same = (one: readonly [string, string], other: readonly [string, string]): boolean =>
            one[0] === other[0] && one[1] === other[1];
        const held = this.#permissions;
        const permitted =
            asked.length === 0 ||
            (held.every(
                (pair) => same(pair, METADATA) || asked.some((wanted) => same(pair, wanted)),
            ) &&
                asked.every((wanted) => held.some((pair) => same(pair, wanted))));
        const reached = this.#repositories;
        const narrowed = repositories.length + repositoryIds.length > 0;
        const named = repositories.map((name) => lower(name));
        const reaching =
            !narrowed ||
            (reached !== undefined &&
                reached.every(
                    (one) => named.includes(lower(one.name())) || repositoryIds.includes(one.id()),
                ) &&
                named.every((name) => reached.some((one) => lower(one.name()) === name)) &&
                repositoryIds.every((id) => reached.some((one) => one.id() === id)));
        return permitted && reaching;
    }

    /** What it holds, with its token redacted: its JSON, and what Node's inspector prints. */
    toJSON(): {
        readonly token: string;
        readonly expires: string;
        readonly permissions: readonly (readonly [string, string])[];
        readonly selection: string | null;
    } {
        return {
            token: this.#token.redacted(),
            expires: this.#expires.toString(),
            permissions: this.#permissions,
            selection: this.#selection ?? null,
        };
    }
}

inspectedAs(InstallationToken, 'InstallationToken', (one) => one.toJSON());

/** The token `body` holds. */
function token(_: unknown, body: string): InstallationToken {
    return new InstallationToken(members(root(body)));
}

/**
 * The flow that revokes the token its API carries: an installation token, revoked with itself once
 * what it was asked for is done, so that it reaches nothing for the rest of its hour.
 */
export class Revoking implements Flow<undefined> {
    readonly #request: HttpRequest;

    /** @internal */
    constructor(request: HttpRequest) {
        this.#request = request;
    }

    start(): HttpRequest {
        return this.#request;
    }

    /**
     * @throws {ForgeError} where GitHub refuses, as it does a token that has expired or was revoked
     *   already with `401`
     */
    answer(response: HttpResponse): Step<undefined> {
        checked('github', response);
        return { act: 'done', found: undefined };
    }

    /** What the flow finds, each request sent by `send`, as `run` of the http package finds it. */
    run(send: Send): Promise<undefined> {
        return run(this, send);
    }
}

/**
 * Whether `api` is GitHub's, which alone has apps.
 *
 * @throws {ForgeError} `unsupported` where it is not
 */
function apps(api: Api): void {
    if (api.forge() !== 'github') {
        throw new ForgeError('unsupported');
    }
}

/**
 * The flow that looks up the app's installation where `installed` says, through `api`, which
 * carries the app's JWT as its token.
 *
 * @internal
 */
export function finding(api: Api, installed: Installed): Finding {
    apps(api);
    const base = api.base();
    const get = (url: string): HttpRequest => api.request('GET', url);
    if ('id' in installed) {
        return new Finding(get(`${base}/app/installations/${numbered(installed.id)}`), undefined);
    }
    if ('repository' in installed) {
        return new Finding(
            get(`${api.repository(installed.repository).url()}/installation`),
            undefined,
        );
    }
    if ('organization' in installed) {
        return new Finding(
            get(`${base}/orgs/${segment(installed.organization)}/installation`),
            undefined,
        );
    }
    if ('user' in installed) {
        return new Finding(get(`${base}/users/${segment(installed.user)}/installation`), undefined);
    }
    const login = segment(installed.owner);
    return new Finding(
        get(`${base}/orgs/${login}/installation`),
        get(`${base}/users/${login}/installation`),
    );
}

/**
 * The flow that asks GitHub for a token of the installation `id`, narrowed as `narrowing` says,
 * through `api`, which carries the app's JWT as its token.
 *
 * @internal
 */
export function minting(api: Api, id: number, narrowing: Narrowing): Create<InstallationToken> {
    apps(api);
    const url = `${api.base()}/app/installations/${numbered(id)}/access_tokens`;
    return new Create('github', api.request('POST', url, narrowing.body()), token);
}

/**
 * The flow that revokes the installation token `api` carries, with itself.
 *
 * @internal
 */
export function revoking(api: Api): Revoking {
    apps(api);
    return new Revoking(api.request('DELETE', `${api.base()}/installation/token`));
}
