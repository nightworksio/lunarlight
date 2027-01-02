// An owner's teams, and the members of each.
//
// GitHub's and Forgejo's organizations hold teams; GitLab has none, and a group stands in for one,
// so a group's teams are the group itself and every group below it, each named by its full path, as
// a CODEOWNERS file names it.

import {
    Account,
    type Flow,
    type Forge,
    ForgeError,
    type HttpRequest,
    type HttpResponse,
    Listed,
    Listing,
    type Owner,
    type Send,
    type Step,
} from '@nightworksio/lunarlight-forge';
import { checked } from '@nightworksio/lunarlight-forge/family/answer';
import { escaped, numbered, segment } from '@nightworksio/lunarlight-forge/family/ask';
import { type Page, pageSize, sizedBy } from '@nightworksio/lunarlight-forge/family/listing';
import {
    type Members,
    items,
    malformed,
    maybeText,
    members,
    number,
    root,
    text,
} from '@nightworksio/lunarlight-forge/family/read';
import { run } from '@nightworksio/lunarlight-http';

/** A team of an organization, or on GitLab a group. */
export class Team {
    readonly #id: number | undefined;
    readonly #name: string;
    readonly #slug: string;

    /**
     * The team `slug` names, of id `id` where the forge names one, as a caller holds one it read
     * before: its members are listed by its id on Forgejo, by its slug on GitHub, and on GitLab by
     * its id, or its full path where it has none.
     */
    constructor(id: number | undefined, name: string, slug: string) {
        this.#id = id;
        this.#name = name;
        this.#slug = slug;
    }

    /** Its id, where the forge names one. */
    id(): number | undefined {
        return this.#id;
    }

    /** Its name, as the forge shows it. */
    name(): string {
        return this.#name;
    }

    /**
     * What a review request or a CODEOWNERS file names it by after its owner: GitHub's slug,
     * Forgejo's name, and a GitLab group's full path.
     */
    slug(): string {
        return this.#slug;
    }
}

/**
 * Which members of a team are listed: its own, on GitLab a group's direct members, as GitHub lists
 * the members of the teams below a team among its own; or its own and those it holds through
 * another, on GitLab a group's members and those of the groups above it, which hold the same access
 * to it, as GitHub and Forgejo list the same as its own.
 */
export type Membership = 'direct' | 'inherited';

/** Every kind, in the order Rust lists them. */
export const MEMBERSHIPS: readonly Membership[] = ['direct', 'inherited'];

/**
 * The team `found`, a team as GitHub and Forgejo write one or GitLab a group, is on `forge`.
 *
 * @throws {ForgeError} `malformed` where GitHub names no slug, or GitLab no full path
 */
function teamIn(forge: Forge, found: Members): Team {
    const id = number(found, 'id');
    const name = text(found, 'name');
    const slug = maybeText(found, 'slug');
    const path = maybeText(found, 'full_path');
    const named = { github: slug, gitlab: path, forgejo: name }[forge];
    if (named === undefined) {
        throw malformed();
    }
    return new Team(id, name, named);
}

/** The teams one page of `forge`'s lists, and how many. */
function teamsPage(forge: Forge, body: string): Page<Team> {
    const listed = items(root(body));
    return [listed.map((node) => teamIn(forge, members(node))), listed.length];
}

/** The members one page of `forge`'s lists, and how many. */
function accounts(forge: Forge, body: string): Page<Account> {
    const listed = items(root(body));
    return [listed.map((node) => Account.read(forge, node)), listed.length];
}

/**
 * The flow that lists an owner's teams: the listing of its teams, after the group itself on GitLab.
 * It finds every team, or nothing where there is no such owner, or the token may not see its teams.
 */
export class Teaming implements Flow<Listed<Team> | undefined> {
    readonly #group: HttpRequest | undefined;
    readonly #listing: Listing<Team>;
    readonly #most: number;
    #found: Team | undefined;

    /**
     * The flow that asks `group` first where it is GitLab's, and then `listing`, holding at most
     * `most` teams.
     *
     * @internal
     */
    constructor(group: HttpRequest | undefined, listing: Listing<Team>, most: number) {
        this.#group = group;
        this.#listing = listing;
        this.#most = most;
    }

    start(): HttpRequest {
        this.#found = undefined;
        return this.#group ?? this.#listing.start();
    }

    /**
     * @throws {ForgeError} as a `Listing` throws, and where GitLab refuses the group, or answers
     *   what is too long or no group
     */
    answer(response: HttpResponse): Step<Listed<Team> | undefined> {
        if (this.#group !== undefined && this.#found === undefined) {
            if (response.status === 404) {
                return { act: 'done', found: undefined };
            }
            this.#found = teamIn('gitlab', members(root(checked('gitlab', response))));
            return { act: 'send', request: this.#listing.start() };
        }
        const step = this.#listing.answer(response);
        if (step.act === 'send' || step.found === undefined) {
            return step;
        }
        const found = [...(this.#found === undefined ? [] : [this.#found]), ...step.found.items()];
        const whole = step.found.whole() && found.length <= this.#most;
        return { act: 'done', found: new Listed(found.slice(0, this.#most), whole) };
    }

    /** What the flow finds, each request sent by `send`, as `run` of the http package finds it. */
    run(send: Send): Promise<Listed<Team> | undefined> {
        return run(this, send);
    }
}

/**
 * The flow that lists `owner`'s teams: an organization's on GitHub and Forgejo, and on GitLab the
 * group itself, first, and then every group below it, however deep.
 *
 * @throws {ForgeError} `unsupported` for a user, who holds no teams
 */
export function teams(owner: Owner): Teaming {
    if (owner.kind() !== 'organization') {
        throw new ForgeError('unsupported');
    }
    const api = owner.api();
    const forge = owner.forge();
    const gitlab = forge === 'gitlab';
    const tail = gitlab ? 'descendant_groups' : 'teams';
    const first = `${owner.url()}/${tail}?${sizedBy(forge)}=${String(pageSize(api))}`;
    const group = gitlab ? api.request('GET', owner.url()) : undefined;
    return new Teaming(group, new Listing(api, first, teamsPage), api.readWithin().mostItems());
}

/**
 * The flow that lists the members of `owner`'s team `team`, as `membership` says, each by the
 * account the forge names: GitHub's by the team's slug, Forgejo's by its id, and a GitLab group's
 * by its id, or its full path where it names none.
 *
 * @throws {ForgeError} `unsupported` for a user; and `bad_name` where the team names no slug, no id
 *   on Forgejo, or one that is not read
 */
export function teamMembers(owner: Owner, team: Team, membership: Membership): Listing<Account> {
    if (owner.kind() !== 'organization') {
        throw new ForgeError('unsupported');
    }
    const api = owner.api();
    const forge = owner.forge();
    const id = team.id();
    let below: string;
    if (forge === 'github') {
        below = `${owner.url()}/teams/${segment(team.slug())}/members`;
    } else if (forge === 'forgejo') {
        if (id === undefined) {
            throw new ForgeError('bad_name');
        }
        below = `${api.base()}/teams/${numbered(id)}/members`;
    } else {
        // Read as a group's path is, where the group is named by it.
        const group =
            id === undefined ? escaped(api.organization(team.slug()).login()) : numbered(id);
        const all = membership === 'inherited' ? '/all' : '';
        below = `${api.base()}/groups/${group}/members${all}`;
    }
    const first = `${below}?${sizedBy(forge)}=${String(pageSize(api))}`;
    return new Listing(api, first, accounts);
}
