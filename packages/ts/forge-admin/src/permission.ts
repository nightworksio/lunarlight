// The access an account has to a repository, read into one level.
//
// GitHub names five roles, which a person holds directly, through a team or as an organization's
// owner; Forgejo names fewer, its owner and administrator each the most; and GitLab writes a
// number, an access level, which a member holds on the project or on a group above it. Each is read
// into one `AccessLevel`, the forge's own word kept beside it.
//
// What a GitLab token itself may do is its scopes, which `tokenSelf` reads with the day it expires.

import { lower } from '@nightworksio/lunarlight-shared';
import {
    type Api,
    type Forge,
    ForgeError,
    Get,
    type Repository,
} from '@nightworksio/lunarlight-forge';
import { get, numbered, queried, segment } from '@nightworksio/lunarlight-forge/family/ask';
import {
    type Members,
    day,
    items,
    malformed,
    maybe,
    maybeFlag,
    maybeNumber,
    maybeText,
    members,
    needed,
    number,
    root,
    text,
    textIn,
} from '@nightworksio/lunarlight-forge/family/read';

/**
 * How much an account may do on a repository, the least first: nothing past what anyone may; read
 * its code and take part in its issues; also sort its issues and pull requests; also push to it;
 * also manage it short of what is most sensitive; and everything.
 */
export type AccessLevel = 'none' | 'read' | 'triage' | 'write' | 'maintain' | 'admin';

/** Every level, the least first, as Rust lists them. */
export const ACCESS_LEVELS: readonly AccessLevel[] = [
    'none',
    'read',
    'triage',
    'write',
    'maintain',
    'admin',
];

/**
 * The least of GitLab's access levels each `AccessLevel` is, as GitLab numbers its roles: Guest and
 * Planner read, Reporter triages, Developer writes, Maintainer maintains and Owner administers.
 * Minimal access, 5, is below them all.
 */
export const GITLAB_ACCESS_LEVELS: readonly (readonly [AccessLevel, number])[] = [
    ['read', 10],
    ['triage', 20],
    ['write', 30],
    ['maintain', 40],
    ['admin', 50],
];

/**
 * The level GitLab's access level `level` is: the highest whose least number in
 * {@link GITLAB_ACCESS_LEVELS} it reaches, and none below them all.
 */
export function gitlabAccess(level: number): AccessLevel {
    return GITLAB_ACCESS_LEVELS.findLast(([, least]) => level >= least)?.[0] ?? 'none';
}

/**
 * The level a GitHub or Forgejo role named `said` is, in any ASCII case: GitHub's `admin`,
 * `maintain`, `write`, `triage` and `read`, GitHub's older `push` and `pull`, and Forgejo's
 * `owner`, `admin`, `write` and `read`. Any other name, such as a custom role's, is none, so a
 * role a forge adds is never read as more than it is.
 */
function roleNamed(said: string): AccessLevel {
    switch (lower(said)) {
        case 'admin':
        case 'owner':
            return 'admin';
        case 'maintain':
            return 'maintain';
        case 'write':
        case 'push':
            return 'write';
        case 'triage':
            return 'triage';
        case 'read':
        case 'pull':
            return 'read';
        default:
            return 'none';
    }
}

/** The access an account has to a repository: its level, and what the forge said of it. */
export class Permission {
    readonly #level: AccessLevel;
    readonly #said: string;

    private constructor(level: AccessLevel, said: string) {
        this.#level = level;
        this.#said = said;
    }

    /** @internal */
    static of(level: AccessLevel, said: string): Permission {
        return new Permission(level, said);
    }

    /** Its level. */
    level(): AccessLevel {
        return this.#level;
    }

    /**
     * What the forge said of it: GitHub's role, by its name, a custom role's too; Forgejo's
     * permission; and GitLab's access level, written in decimal.
     */
    said(): string {
        return this.#said;
    }
}

/**
 * What GitHub and Forgejo say each of a repository's actions is allowed, GitHub's five and
 * Forgejo's three, or GitLab the access levels an account holds on a project and on its group; each
 * left out where the forge says nothing of it.
 */
interface Allowed {
    readonly flags: readonly (readonly [boolean | undefined, AccessLevel])[];
    readonly gitlab: readonly number[];
}

/** What the member `name` of `held` says is allowed, where it is written and is not `null`. */
function allowedIn(held: Members, name: string): Allowed | undefined {
    const node = maybe(held, name);
    if (node === undefined) {
        return undefined;
    }
    const found = members(node);
    const accessed = ['project_access', 'group_access'].flatMap((name) => {
        const member = maybe(found, name);
        return member === undefined ? [] : [number(members(member), 'access_level')];
    });
    return {
        flags: [
            [maybeFlag(found, 'admin'), 'admin'],
            [maybeFlag(found, 'maintain'), 'maintain'],
            [maybeFlag(found, 'push'), 'write'],
            [maybeFlag(found, 'triage'), 'triage'],
            [maybeFlag(found, 'pull'), 'read'],
        ],
        gitlab: accessed,
    };
}

/** The most GitHub or Forgejo says `allowed` allows, none where it says nothing. */
function flaggedLevel(allowed: Allowed | undefined): AccessLevel {
    return allowed?.flags.find(([flagged]) => flagged === true)?.[1] ?? 'none';
}

/** The higher of the levels GitLab says `allowed`'s account holds, none where it says nothing. */
function gitlabLevel(allowed: Allowed | undefined): AccessLevel {
    const levels = new Set((allowed?.gitlab ?? []).map(gitlabAccess));
    return ACCESS_LEVELS.findLast((level) => levels.has(level)) ?? 'none';
}

/**
 * The permission `body` holds, as `forge` writes it: GitHub's by what its account is allowed where
 * it says, else by the role it names, Forgejo's by the permission it names, and GitLab's by the
 * access level of the member it is.
 *
 * @throws {ForgeError} `malformed` where it is not one, or names no role
 */
function permissionIn(forge: Forge, body: string): Permission {
    const found = members(root(body));
    if (forge === 'gitlab') {
        const level = number(found, 'access_level');
        return Permission.of(gitlabAccess(level), String(level));
    }
    const role = maybeText(found, 'role_name');
    const named = maybeText(found, 'permission');
    const said = role ?? named;
    const user = maybe(found, 'user');
    const allowed = user === undefined ? undefined : allowedIn(members(user), 'permissions');
    if (said === undefined) {
        throw malformed();
    }
    const level =
        forge === 'github' && allowed !== undefined ? flaggedLevel(allowed) : roleNamed(said);
    return Permission.of(level, said);
}

/**
 * The level of access `body`, a repository as `forge` describes it, says its token has: none where
 * it says nothing of it.
 */
function accessed(forge: Forge, body: string): AccessLevel {
    const allowed = allowedIn(members(root(body)), 'permissions');
    return forge === 'gitlab' ? gitlabLevel(allowed) : flaggedLevel(allowed);
}

/** The id of the account `body` holds: on GitLab the first it lists, none where it lists none. */
function userIdIn(forge: Forge, body: string): number | undefined {
    if (forge !== 'gitlab') {
        return number(members(root(body)), 'id');
    }
    const listed = items(root(body)).map((node) => number(members(node), 'id'));
    return listed[0];
}

/**
 * `login` as one segment of a path, read as a user's login is.
 *
 * @throws {ForgeError} `bad_name` where it is empty, `.` or `..`, longer than is read, or holds a
 *   character no login of the forge has, as `Api.user` says
 */
function loginSegment(api: Api, login: string): string {
    api.user(login);
    return segment(login);
}

/**
 * The flow that reads the access `repository`'s own token has to it, as the forge describes the
 * repository to that token: GitHub's and Forgejo's by what they say the token is allowed, and
 * GitLab's by the higher of the access levels its account holds on the project and on its group.
 * Nothing where the repository is not there, or the token may not see it.
 */
export function ownAccess(repository: Repository): Get<AccessLevel> {
    return new Get(repository.forge(), get(repository, ''), accessed);
}

/**
 * The flow that reads the permission the account `login` has on `repository`, directly, through a
 * team or as its owner's: it, or nothing where there is no such account.
 *
 * @throws {ForgeError} `unsupported` on GitLab, which reads a member by its id, as `memberAccess`
 *   asks; and `bad_name` where `login` is empty, `.` or `..`, longer than is read, or holds a
 *   character no login of the forge has, as `Api.user` says
 */
export function permission(repository: Repository, login: string): Get<Permission> {
    if (repository.forge() === 'gitlab') {
        throw new ForgeError('unsupported');
    }
    const tail = `/collaborators/${loginSegment(repository.api(), login)}/permission`;
    return new Get(repository.forge(), get(repository, tail), permissionIn);
}

/**
 * The flow that reads the access GitLab's account `id` has to `repository`, as a member of the
 * project or of a group above it, its highest: it, or nothing where the account is no member.
 *
 * @throws {ForgeError} `unsupported` on GitHub and Forgejo, which read a person by login, as
 *   `permission` asks; and `bad_name` where `id` is no whole number of none or more, or larger
 *   than `MOST_NUMBER`
 */
export function memberAccess(repository: Repository, id: number): Get<Permission> {
    if (repository.forge() !== 'gitlab') {
        throw new ForgeError('unsupported');
    }
    const tail = `/members/all/${numbered(id)}`;
    return new Get('gitlab', get(repository, tail), permissionIn);
}

/**
 * The flow that reads the id of the account `login`, which GitLab names a member by: GitLab's user
 * of that username, which it matches without regard to case, and GitHub's and Forgejo's user or
 * organization of that login. Nothing where there is none.
 *
 * @throws {ForgeError} `bad_name` where `login` is empty, `.` or `..`, longer than is read, or
 *   holds a character no login of the forge has, as `Api.user` says
 */
export function userId(api: Api, login: string): Get<number> {
    const named = loginSegment(api, login);
    const url =
        api.forge() === 'gitlab'
            ? `${api.base()}/users?username=${queried(login)}`
            : `${api.base()}/users/${named}`;
    return new Get(api.forge(), api.request('GET', url), userIdIn);
}

/** One granular scope of a GitLab token: some permissions, and what they reach. */
export interface GranularScope {
    /**
     * What its permissions reach, as GitLab names it: `personal_projects`, `all_memberships`,
     * `selected_memberships`, `user` or `instance`.
     */
    readonly access: string;
    /** Its permissions, as GitLab names them, such as `read_job`. */
    readonly permissions: readonly string[];
    /** The project it is for, where it is for one. */
    readonly project: number | undefined;
    /** The group it is for, where it is for one. */
    readonly group: number | undefined;
}

/** What a GitLab token says of itself. */
interface TokenFields {
    readonly name: string;
    readonly user: number | undefined;
    readonly active: boolean | undefined;
    readonly scopes: readonly string[];
    readonly granular: readonly GranularScope[];
    readonly expires: string | undefined;
}

/**
 * A GitLab token, as it reads itself: its name, whose it is, whether it is active, the scopes it
 * was given, and the day it expires, where it does.
 */
export class TokenInfo {
    readonly #of: TokenFields;

    private constructor(of: TokenFields) {
        this.#of = of;
    }

    /** @internal */
    static of(of: TokenFields): TokenInfo {
        return new TokenInfo(of);
    }

    /** The name it was given when it was made. */
    name(): string {
        return this.#of.name;
    }

    /**
     * The id of the account it acts as, where GitLab says: a person's, or the bot's of a project or
     * a group access token, whose access {@link memberAccess} reads.
     */
    userId(): number | undefined {
        return this.#of.user;
    }

    /**
     * Whether it is active, neither revoked nor expired, where GitLab says. A token GitLab does not
     * say it of is not known to be.
     */
    active(): boolean | undefined {
        return this.#of.active;
    }

    /**
     * The scopes it was given, as GitLab names them: `api`, `read_api` and the others. A token given
     * granular scopes may do what those say, which {@link TokenInfo.granularScopes} reads.
     */
    scopes(): readonly string[] {
        return this.#of.scopes;
    }

    /**
     * The granular scopes it was given, where it was given some in place of
     * {@link TokenInfo.scopes}. A GitLab before 19.5 does not name them to the token itself, so there
     * an empty list says nothing.
     */
    granularScopes(): readonly GranularScope[] {
        return this.#of.granular;
    }

    /**
     * The day it expires, where it does, written `YYYY-MM-DD`: GitLab ends it at the start of that
     * day, in UTC.
     */
    expires(): string | undefined {
        return this.#of.expires;
    }
}

/** The granular scope `found` is, as GitLab writes one of a token's. */
function granular(found: Members): GranularScope {
    return {
        access: text(found, 'access'),
        permissions: items(needed(found, 'permissions')).map(textIn),
        project: maybeNumber(found, 'project_id'),
        group: maybeNumber(found, 'group_id'),
    };
}

/** The token `body` holds, as a {@link Get} reads one. */
function token(_: Forge, body: string): TokenInfo {
    return tokenIn(body);
}

/**
 * The token `body` holds.
 *
 * @throws {ForgeError} `malformed` where it is no token, or the day it expires is not one
 * @internal
 */
export function tokenIn(body: string): TokenInfo {
    const found = members(root(body));
    const expires = maybeText(found, 'expires_at');
    const scoped = maybe(found, 'granular_scopes');
    return TokenInfo.of({
        name: text(found, 'name'),
        user: maybeNumber(found, 'user_id'),
        active: maybeFlag(found, 'active'),
        scopes: items(needed(found, 'scopes')).map(textIn),
        granular:
            scoped === undefined ? [] : items(scoped).map((scope) => granular(members(scope))),
        expires: expires === undefined ? undefined : day(expires),
    });
}

/**
 * The flow that reads the GitLab token `api` asks with: its name, whose it is, whether it is active,
 * its scopes and the day it expires. Nothing where the token is not a personal, group or project
 * access token, which GitLab answers with `404`.
 *
 * @throws {ForgeError} `unsupported` on GitHub and Forgejo, which read no token this way
 */
export function tokenSelf(api: Api): Get<TokenInfo> {
    if (api.forge() !== 'gitlab') {
        throw new ForgeError('unsupported');
    }
    const url = `${api.base()}/personal_access_tokens/self`;
    return new Get('gitlab', api.request('GET', url), token);
}
