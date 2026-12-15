// A GitHub App's installations, listed by owner and by user, and an app read by its slug.
//
// An organization lists the apps installed on it to its owners, and a user's token lists the
// installations it may reach to that user: each is an `Installation`, as the core's `Finding` reads
// one, with the app's slug and client ID beside its id. An app is read by its slug, the name GitHub
// gives it in its URLs, with the permissions it asks of whoever installs it.

import {
    type Api,
    type Forge,
    ForgeError,
    Get,
    Installation,
    Listing,
    type Owner,
} from '@nightworksio/lunarlight-forge';
import { segment } from '@nightworksio/lunarlight-forge/family/ask';
import { type Page, pageSize, sizedBy } from '@nightworksio/lunarlight-forge/family/listing';
import {
    items,
    maybeText,
    members,
    needed,
    number,
    permissions,
    root,
    text,
} from '@nightworksio/lunarlight-forge/family/read';

/** What an app holds. */
interface AppFields {
    readonly id: number;
    readonly slug: string;
    readonly clientId: string | undefined;
    readonly name: string;
    readonly permissions: readonly (readonly [string, string])[];
}

/** A GitHub App, as GitHub describes it to anyone who asks by its slug. */
export class AppInfo {
    readonly #of: AppFields;

    private constructor(fields: AppFields) {
        this.#of = fields;
    }

    /** @internal */
    static of(fields: AppFields): AppInfo {
        return new AppInfo(fields);
    }

    /** Its id, which an installation names it by. */
    id(): number {
        return this.#of.id;
    }

    /** Its slug, the name GitHub gives it in its URLs. */
    slug(): string {
        return this.#of.slug;
    }

    /** Its client ID, where GitHub named it: what its JWT may name it by. */
    clientId(): string | undefined {
        return this.#of.clientId;
    }

    /** Its name, as its page shows it. */
    name(): string {
        return this.#of.name;
    }

    /** Each permission it asks of whoever installs it, GitHub's name with its level, by name. */
    permissions(): readonly (readonly [string, string])[] {
        return this.#of.permissions;
    }
}

/** The app `body` holds. */
function read(_: Forge, body: string): AppInfo {
    const found = members(root(body));
    return AppInfo.of({
        id: number(found, 'id'),
        slug: text(found, 'slug'),
        clientId: maybeText(found, 'client_id'),
        name: text(found, 'name'),
        permissions: permissions(found),
    });
}

/**
 * The installations one page of an owner's or a user's lists, which GitHub writes as its
 * `installations`, and how many.
 */
function page(_: Forge, body: string): Page<Installation> {
    const listed = items(needed(members(root(body)), 'installations'));
    return [listed.map((node) => new Installation(members(node))), listed.length];
}

/**
 * Whether `api` is GitHub's, the one forge with apps.
 *
 * @throws {ForgeError} `unsupported` where it is not
 */
function apps(api: Api): void {
    if (api.forge() !== 'github') {
        throw new ForgeError('unsupported');
    }
}

/**
 * The flow that lists the installations of apps the user whose token `api` carries may reach, a
 * token GitHub made for that user: each app's installation on each account the user reaches it
 * through.
 *
 * @throws {ForgeError} `unsupported` on GitLab and Forgejo, which have no apps
 */
export function userInstallations(api: Api): Listing<Installation> {
    apps(api);
    const first = `${api.base()}/user/installations?${sizedBy('github')}=${String(pageSize(api))}`;
    return new Listing(api, first, page);
}

/**
 * The flow that reads the app whose slug is `slug`: it, or nothing where GitHub has none, as it
 * answers an app it does not show.
 *
 * @throws {ForgeError} `unsupported` on GitLab and Forgejo, and `bad_name` where `slug` is empty,
 *   `.` or `..`, or longer than is read
 */
export function app(api: Api, slug: string): Get<AppInfo> {
    apps(api);
    const url = `${api.base()}/apps/${segment(slug)}`;
    return new Get('github', api.request('GET', url), read);
}

/**
 * The flow that lists the installations of apps on `owner`, an organization, which GitHub lists to
 * its owners alone: nothing where GitHub shows none to the token.
 *
 * @throws {ForgeError} `unsupported` on GitLab and Forgejo, which have no apps, and for a user,
 *   whose installations GitHub lists to the user's own token alone, as `userInstallations` asks
 */
export function installations(owner: Owner): Listing<Installation> {
    const api = owner.api();
    apps(api);
    if (owner.kind() !== 'organization') {
        throw new ForgeError('unsupported');
    }
    const first = `${owner.url()}/installations?${sizedBy('github')}=${String(pageSize(api))}`;
    return new Listing(api, first, page);
}
