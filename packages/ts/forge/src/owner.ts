// An owner of repositories on a forge: an organization, a GitLab group or a user, and the URLs
// below it.

import { longerThan } from '@nightworksio/lunarlight-shared';
import { isSegmentValue } from '@nightworksio/lunarlight-http';

import { type Activity, activity } from './activity.ts';
import type { Api } from './api.ts';
import { ForgeError } from './error.ts';
import type { Forge } from './forge.ts';
import type { Listing } from './listing.ts';
import { MOST_GITLAB_NAMES, MOST_PATH, escaped, segment } from './names.ts';
import { type OwnedRepository, repositories, repositoriesByRest } from './owned.ts';
import { type Package, packageVersions, packages } from './package.ts';

/**
 * Which kind of owner one is: an organization, or on GitLab a group, which may be a subgroup; or a
 * user.
 */
export type OwnerKind = 'organization' | 'user';

/** Every kind, in the order Rust lists them. */
export const OWNER_KINDS: readonly OwnerKind[] = ['organization', 'user'];

/**
 * An owner of repositories, as its forge's API names it, with what its {@link Api} holds: what it
 * lists, such as its packages and its activity, is asked below it.
 */
export class Owner {
    readonly #api: Api;
    readonly #login: string;
    readonly #kind: OwnerKind;
    readonly #url: string;

    /** @internal */
    constructor(api: Api, login: string, kind: OwnerKind, url: string) {
        this.#api = api;
        this.#login = login;
        this.#kind = kind;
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

    /** Its login, or a GitLab group's full path, as it was given. */
    login(): string {
        return this.#login;
    }

    /** Which kind of owner it is. */
    kind(): OwnerKind {
        return this.#kind;
    }

    /**
     * The URL of its API, below which what it lists is asked, but for Forgejo's packages, which
     * Forgejo lists below its own path.
     */
    url(): string {
        return this.#url;
    }

    /**
     * The flow that lists the repositories it owns, whichever the token may see, page by page:
     * GitHub's by name, each page asked in one query of its GraphQL API with each repository's
     * default branch and topics, and the repositories a user may only push to left out; GitLab's a
     * group's or a user's projects, in one query each page too, in the order GitLab lists them, a
     * subgroup's left out unless it is asked `withSubgroups`; and Forgejo's through its REST API,
     * which offers no GraphQL.
     */
    repositories(): Listing<OwnedRepository> {
        return repositories(this);
    }

    /**
     * The flow that lists the repositories it owns through the forge's REST API, page by numbered
     * page, each of which a caller asks again by the validators it was answered with, by
     * {@link Listing.relisted}: GitHub answers `304` to a page that did not change and counts it
     * against no rate limit, where each GraphQL query costs points.
     *
     * It lists what {@link Owner.repositories} lists, GitHub's of a user those the user owns and not
     * those shared with them, and GitLab's of a group its own projects and not those shared with it.
     * GitHub's are by name, GitLab's and Forgejo's the oldest first, orders a push does not change.
     */
    repositoriesByRest(): Listing<OwnedRepository> {
        return repositoriesByRest(this);
    }

    /**
     * The flow that lists its packages of the type `kind`, or of every type where it names none:
     * GitHub's an organization's or a user's packages, each with no version; Forgejo's each version
     * of an owner's packages, the newest first; and GitLab's each version of a group's packages,
     * the newest first.
     *
     * @throws {ForgeError} `unsupported` where GitHub is asked for every type, as it lists one type
     *   at a time, and where a GitLab user's are asked for, as GitLab keeps packages in projects and
     *   groups alone; and `bad_name` where `kind` is empty or longer than is read
     */
    packages(kind?: string): Listing<Package> {
        return packages(this, kind);
    }

    /**
     * The flow that lists the versions of its GitHub package `name` of the type `kind`, each with
     * its container's tags, in the order GitHub lists them, which its documentation does not name: a
     * caller that polls them and takes it to be the newest first says so by
     * {@link Listing.newestFirst}.
     *
     * @throws {ForgeError} `unsupported` on GitLab and Forgejo, whose listing of packages lists each
     *   version already, and `bad_name` where `kind` or `name` is empty, `.` or `..`, or longer
     *   than is read, or `kind` holds a `/`
     */
    packageVersions(kind: string, name: string): Listing<Package> {
        return packageVersions(this, kind, name);
    }

    /**
     * The flow that lists what happened in its repositories, the newest first: an organization's
     * public events on GitHub, or a user's, the private ones too where the token is the user's own,
     * each listed up to hours after it happened, as GitHub's documentation warns; an owner's
     * activity feed on Forgejo; and a user's contribution events on GitLab. Each lists only what
     * the token may see. A poll reads it back by each activity's id, so one GitHub lists late is
     * found where it is listed on a page the read reaches.
     *
     * @throws {ForgeError} `unsupported` for a GitLab group, whose events GitLab's REST API does not
     *   list
     */
    activity(): Listing<Activity> {
        return activity(this);
    }
}

/**
 * What a login holds on each forge: only the characters the forge names an account by.
 *
 * GitHub's are letters, digits and dashes, an `_` before the short code of a managed user's
 * enterprise, and an app's `[bot]` at the end
 * (<https://docs.github.com/en/enterprise-cloud@latest/admin/managing-iam/iam-configuration-reference/username-considerations-for-external-authentication>).
 * GitLab's add a `.` (<https://docs.gitlab.com/user/reserved_names/>), and so do Forgejo's and
 * Gitea's, and Forgejo names an account of another server by its handle, whose letters may be of
 * any script: nothing it is asked by a login reads one of them as more than a letter.
 */
const LOGINS: Readonly<Record<Forge, RegExp>> = {
    github: /^[\w-]+(?:\[bot\])?$/u,
    gitlab: /^[\w.-]+$/u,
    forgejo: /^[\w.@:\u0080-\u{10ffff}-]+$/u,
};

/**
 * `login`, an account's on `forge`, as one segment of a path.
 *
 * @throws {ForgeError} `bad_name` where it is empty, `.` or `..`, longer than is read, or holds a
 *   character no login of the forge has, a `/` among them
 */
function loginSegment(forge: Forge, login: string): string {
    // The length is asked first, so a login of millions of characters is never read.
    const written = segment(login);
    if (!LOGINS[forge].test(login)) {
        throw new ForgeError('bad_name');
    }
    return written;
}

/**
 * The organization `login` names below `api`: on GitLab the group at that full path.
 *
 * @internal
 */
export function organization(api: Api, login: string): Owner {
    if (api.forge() !== 'gitlab') {
        return new Owner(
            api,
            login,
            'organization',
            `${api.base()}/orgs/${loginSegment(api.forge(), login)}`,
        );
    }
    // The length is asked first, so a path of millions of slashes is never cut into its names. A
    // group's path holds one name fewer than a project's, the project's own.
    if (longerThan(login, MOST_PATH)) {
        throw new ForgeError('bad_name');
    }
    const names = login.split('/');
    const named = names.every((name) => isSegmentValue(name) && LOGINS.gitlab.test(name));
    if (names.length >= MOST_GITLAB_NAMES || !named) {
        throw new ForgeError('bad_name');
    }
    return new Owner(api, login, 'organization', `${api.base()}/groups/${escaped(login)}`);
}

/**
 * The user `login` names below `api`.
 *
 * @internal
 */
export function user(api: Api, login: string): Owner {
    return new Owner(api, login, 'user', `${api.base()}/users/${loginSegment(api.forge(), login)}`);
}
