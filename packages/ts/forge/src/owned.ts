// The repositories an owner holds: an organization's, a GitLab group's or a user's, each page of
// them asked in one query of GitHub's and GitLab's GraphQL APIs, and listed by Forgejo's REST API,
// which has no GraphQL.

import { lower } from '@nightworksio/lunarlight-shared';
import { type HttpResponse, Stamped } from '@nightworksio/lunarlight-http';
import type { Node } from '@nightworksio/lunarlight-json';

import type { Page, Weighed } from './account.ts';
import type { Forge } from './forge.ts';
import {
    type Connection,
    GITLAB_PROJECT,
    connectionIn,
    found,
    globalNumber,
    graphedOf,
} from './graphql.ts';
import { type Graphed, Listing } from './listing.ts';
import type { Moment } from './moment.ts';
import type { Owner } from './owner.ts';
import { type Properties, propertiesOf } from './properties.ts';
import {
    atAny,
    flag,
    given,
    items,
    malformed,
    maybe,
    maybeFlag,
    maybeText,
    maybeTexts,
    members,
    needFlag,
    needed,
    number,
    root,
    text,
} from './read.ts';

/**
 * Who may see a repository: anyone; anyone signed in to the instance, or on GitHub anyone in the
 * enterprise; or those it is shared with.
 */
export type Visibility = 'public' | 'internal' | 'private';

/** Every visibility, in the order Rust lists them. */
export const VISIBILITIES: readonly Visibility[] = ['public', 'internal', 'private'];

/**
 * The visibility a forge names `said`, in any ASCII case, as GitHub writes `PUBLIC` and GitLab
 * `public`: any name but public and internal is private, so one a forge adds is never read as more
 * open than it is.
 */
export function named(said: string): Visibility {
    const small = lower(said);
    return small === 'public' || small === 'internal' ? small : 'private';
}

/**
 * The visibility Forgejo's flags give: private unless it says it is not, and internal where it says
 * so.
 */
export function flagged(isPrivate: boolean | undefined, internal: boolean): Visibility {
    if (isPrivate !== false) {
        return 'private';
    }
    return internal ? 'internal' : 'public';
}

/** What a repository holds. */
interface OwnedFields {
    readonly id: number;
    readonly name: string;
    readonly path: string;
    readonly description: string | undefined;
    readonly url: string;
    readonly visibility: Visibility;
    readonly archived: boolean;
    readonly fork: boolean;
    readonly defaultBranch: string | undefined;
    readonly topics: readonly string[];
    readonly properties: Properties | undefined;
    readonly template: boolean;
    readonly language: string | undefined;
    readonly created: Moment | undefined;
    readonly updated: Moment | undefined;
    readonly pushed: Moment | undefined;
}

/** A repository, as its owner's listing describes it. */
export class OwnedRepository {
    readonly #of: OwnedFields;

    private constructor(fields: OwnedFields) {
        this.#of = fields;
    }

    /** @internal */
    static of(fields: OwnedFields): OwnedRepository {
        return new OwnedRepository(fields);
    }

    /**
     * Its id on the forge, which stays the same where it is renamed or moved: GitHub's
     * `databaseId`, and on GitLab the project's number, which names it to `Api.project`.
     */
    id(): number {
        return this.#of.id;
    }

    /**
     * Its own name, the last of its path: on GitLab the project's path, and not its name, which may
     * hold spaces.
     */
    name(): string {
        return this.#of.name;
    }

    /**
     * Its full path, which names it to `Api.repository`: `owner/name`, or a GitLab project's
     * `group/subgroup/name`.
     */
    path(): string {
        return this.#of.path;
    }

    /** What it says it is, where it says anything. */
    description(): string | undefined {
        return this.#of.description;
    }

    /** Its web page. */
    url(): string {
        return this.#of.url;
    }

    /** Who may see it. */
    visibility(): Visibility {
        return this.#of.visibility;
    }

    /** Whether it is archived, and takes no more changes. */
    archived(): boolean {
        return this.#of.archived;
    }

    /**
     * Whether it is a fork of another. GitLab names the project a fork was made from only where the
     * token may see it, so a fork of one it may not see is read as none.
     */
    fork(): boolean {
        return this.#of.fork;
    }

    /** Its default branch, where it has one: an empty repository has none. */
    defaultBranch(): string | undefined {
        return this.#of.defaultBranch;
    }

    /** Its topics, in the order the forge lists them. */
    topics(): readonly string[] {
        return this.#of.topics;
    }

    /**
     * The custom properties GitHub sets on it, each with its values, by name: one GitHub leaves
     * unset is left out. They are nothing where the listing does not say them, as GitHub's REST API
     * alone does, in `Owner.repositoriesByRest`: a caller that needs them of every repository of an
     * organization lists its custom properties.
     */
    properties(): Properties | undefined {
        return this.#of.properties;
    }

    /**
     * Whether it is a template that others are made from: GitHub's and Forgejo's mark, and never on
     * GitLab, which marks no project one.
     */
    template(): boolean {
        return this.#of.template;
    }

    /**
     * The language most of its code is in, as GitHub and Forgejo name it, where they name one;
     * GitLab's listing names none.
     */
    language(): string | undefined {
        return this.#of.language;
    }

    /** When it was made, where the forge says. */
    created(): Moment | undefined {
        return this.#of.created;
    }

    /** When it last changed, where the forge says. */
    updated(): Moment | undefined {
        return this.#of.updated;
    }

    /**
     * When a commit was last pushed to it, where the forge says: GitHub's last push, and GitLab's
     * last activity, a push or any other change; Forgejo says none.
     */
    pushed(): Moment | undefined {
        return this.#of.pushed;
    }
}

/**
 * The query of one page of a GitHub organization's or user's repositories, those it owns alone, in
 * the order `$order` asks, each with its topics: the 20 GitHub lets a repository have, all of them.
 */
const GITHUB_QUERY =
    'query($login: String!, $first: Int!, $after: String, $order: RepositoryOrder!) { owner: repositoryOwner(login: $login) { repositories(first: $first, after: $after, ownerAffiliations: [OWNER], orderBy: $order) { nodes { databaseId name nameWithOwner description url visibility isArchived isFork isTemplate primaryLanguage { name } defaultBranchRef { name } repositoryTopics(first: 20) { nodes { topic { name } } } createdAt updatedAt pushedAt } pageInfo { hasNextPage endCursor } } } }';

/**
 * The query of one page of a GitLab group's or user's projects, in the order `$sort` asks, or
 * GitLab's own where it is `null`, those of its subgroups too where `$subgroups` says.
 */
const GITLAB_QUERY =
    'query($login: ID!, $first: Int!, $after: String, $subgroups: Boolean!, $sort: NamespaceProjectSort) { owner: namespace(fullPath: $login) { repositories: projects(first: $first, after: $after, includeSubgroups: $subgroups, sort: $sort) { nodes { id path fullPath description webUrl visibility archived forkedFrom { id } repository { rootRef } topics createdAt updatedAt lastActivityAt } pageInfo { hasNextPage endCursor } } } }';

/**
 * GitHub's `orderBy` of its repositories by name, the order its listing asks for unless asked
 * otherwise.
 */
const BY_NAME = { field: 'NAME', direction: 'ASC' };

/**
 * What a forge writes of a repository, each member read as what it should be, and made a
 * repository once the forge is known to list no error: its id GitHub's number or GitLab's global
 * id, and its visibility the forge's own word.
 */
interface Written {
    readonly id: number | string;
    readonly name: string;
    readonly path: string;
    readonly description: string | undefined;
    readonly url: string | undefined;
    readonly visibility: string | undefined;
    readonly archived: boolean;
    readonly fork: boolean;
    readonly defaultBranch: string | undefined;
    readonly topics: readonly string[];
    readonly template: boolean;
    readonly language: string | undefined;
    readonly created: string | undefined;
    readonly updated: string | undefined;
    readonly pushed: string | undefined;
}

/** A repository, as GitHub's GraphQL API describes it. */
function hubWritten(node: Node): Written {
    const found = members(node);
    const branch = maybe(found, 'defaultBranchRef');
    const language = maybe(found, 'primaryLanguage');
    const topics = items(needed(members(needed(found, 'repositoryTopics')), 'nodes'));
    return {
        id: number(found, 'databaseId'),
        name: text(found, 'name'),
        path: text(found, 'nameWithOwner'),
        description: given(maybeText(found, 'description')),
        url: text(found, 'url'),
        visibility: text(found, 'visibility'),
        archived: needFlag(found, 'isArchived'),
        fork: needFlag(found, 'isFork'),
        defaultBranch: branch === undefined ? undefined : text(members(branch), 'name'),
        topics: topics.map((topic) => text(members(needed(members(topic), 'topic')), 'name')),
        template: flag(found, 'isTemplate'),
        language: language === undefined ? undefined : text(members(language), 'name'),
        created: maybeText(found, 'createdAt'),
        updated: maybeText(found, 'updatedAt'),
        pushed: maybeText(found, 'pushedAt'),
    };
}

/** A project, as GitLab's GraphQL API describes it. */
function labWritten(node: Node): Written {
    const found = members(node);
    const repository = maybe(found, 'repository');
    return {
        id: text(found, 'id'),
        name: text(found, 'path'),
        path: text(found, 'fullPath'),
        description: given(maybeText(found, 'description')),
        url: maybeText(found, 'webUrl'),
        visibility: maybeText(found, 'visibility'),
        archived: maybeFlag(found, 'archived') ?? false,
        fork: maybe(found, 'forkedFrom') !== undefined,
        defaultBranch:
            repository === undefined ? undefined : maybeText(members(repository), 'rootRef'),
        topics: maybeTexts(found, 'topics'),
        template: false,
        language: undefined,
        created: maybeText(found, 'createdAt'),
        updated: maybeText(found, 'updatedAt'),
        pushed: maybeText(found, 'lastActivityAt'),
    };
}

/**
 * The repository `read` is.
 *
 * @throws {ForgeError} `malformed` where GitLab's id is no project's, it names no web page, or a
 *   time it names is not one
 */
function made(read: Written): OwnedRepository {
    const id = typeof read.id === 'string' ? globalNumber(read.id, GITLAB_PROJECT) : read.id;
    if (read.url === undefined) {
        throw malformed();
    }
    return OwnedRepository.of({
        id,
        name: read.name,
        path: read.path,
        description: read.description,
        url: read.url,
        visibility: read.visibility === undefined ? 'private' : named(read.visibility),
        archived: read.archived,
        fork: read.fork,
        defaultBranch: read.defaultBranch,
        topics: read.topics,
        properties: undefined,
        template: read.template,
        language: read.language,
        created: atAny(read.created),
        updated: atAny(read.updated),
        pushed: atAny(read.pushed),
    });
}

/**
 * A repository as a listing weighs it: by its id alone, as no poll reads an owner's repositories
 * back.
 */
function weighed(repository: OwnedRepository): Weighed<OwnedRepository> {
    return [new Stamped(String(repository.id()), undefined), repository];
}

/**
 * The connection of repositories `node`, a GraphQL answer's data, names, where it names one, each
 * read by `read`.
 */
function connection(node: Node, read: (node: Node) => Written): Connection<Written> | undefined {
    const owner = maybe(members(node), 'owner');
    const listed = owner === undefined ? undefined : maybe(members(owner), 'repositories');
    return listed === undefined ? undefined : connectionIn(listed, read);
}

/**
 * One page of an owner's repositories on GitHub or GitLab, and the cursor the next begins after:
 * nothing where the forge has no such owner, or shows none to the token.
 *
 * @throws {ForgeError} where the forge refuses the page, answers one that is too long or not a page
 *   of repositories, or lists errors other than that the owner is not there, which `declined`
 *   says, or `rate_limited` where they are the rate limit's; and `malformed` where it says there is a next page but names no cursor for it
 */
function page(forge: Forge, response: HttpResponse): Graphed<OwnedRepository> | undefined {
    const read = forge === 'gitlab' ? labWritten : hubWritten;
    const named = found(forge, response, (node) => connection(node, read));
    return named === undefined ? undefined : graphedOf(named, (written) => weighed(made(written)));
}

/**
 * A repository, as GitHub's and Forgejo's REST APIs list an owner's: what GitHub alone names is none
 * on Forgejo.
 */
function restRepository(node: Node): OwnedRepository {
    const found = members(node);
    const said = maybeText(found, 'visibility');
    const open = flagged(maybeFlag(found, 'private'), flag(found, 'internal'));
    const read = {
        id: number(found, 'id'),
        name: text(found, 'name'),
        path: text(found, 'full_name'),
        description: given(maybeText(found, 'description')),
        url: text(found, 'html_url'),
        visibility: said === undefined ? open : named(said),
        archived: flag(found, 'archived'),
        fork: flag(found, 'fork'),
        defaultBranch: given(maybeText(found, 'default_branch')),
        topics: maybeTexts(found, 'topics'),
        properties: propertiesOf(found),
        template: maybeFlag(found, 'is_template') ?? maybeFlag(found, 'template') ?? false,
        language: given(maybeText(found, 'language')),
        created: maybeText(found, 'created_at'),
        updated: maybeText(found, 'updated_at'),
        pushed: maybeText(found, 'pushed_at'),
    };
    return OwnedRepository.of({
        ...read,
        created: atAny(read.created),
        updated: atAny(read.updated),
        pushed: atAny(read.pushed),
    });
}

/** A project, as GitLab's REST API lists an owner's. */
function restProject(node: Node): OwnedRepository {
    const found = members(node);
    const visibility = maybeText(found, 'visibility');
    const read = {
        id: number(found, 'id'),
        name: text(found, 'path'),
        path: text(found, 'path_with_namespace'),
        description: given(maybeText(found, 'description')),
        url: text(found, 'web_url'),
        visibility: visibility === undefined ? ('private' as const) : named(visibility),
        archived: flag(found, 'archived'),
        fork: maybe(found, 'forked_from_project') !== undefined,
        defaultBranch: given(maybeText(found, 'default_branch')),
        topics: maybeTexts(found, 'topics'),
        properties: undefined,
        template: false,
        language: undefined,
        created: maybeText(found, 'created_at'),
        updated: maybeText(found, 'updated_at'),
        pushed: maybeText(found, 'last_activity_at'),
    };
    return OwnedRepository.of({
        ...read,
        created: atAny(read.created),
        updated: atAny(read.updated),
        pushed: atAny(read.pushed),
    });
}

/** The repositories one page of `forge`'s REST API lists, and how many. */
function listed(forge: Forge, body: string): Page<OwnedRepository> {
    const found = items(root(body));
    return [found.map(forge === 'gitlab' ? restProject : restRepository), found.length];
}

/** What the path of an owner's repositories asks for, and how, before how many. */
const BY_REST = {
    github: {
        user: 'repos?type=owner&sort=full_name&direction=asc&per_page=',
        organization: 'repos?type=all&sort=full_name&direction=asc&per_page=',
    },
    gitlab: {
        user: 'projects?order_by=id&sort=asc&per_page=',
        organization: 'projects?with_shared=false&order_by=id&sort=asc&per_page=',
    },
    forgejo: { user: 'repos?limit=', organization: 'repos?limit=' },
} as const;

/**
 * The flow that lists the repositories `owner` owns through its forge's REST API.
 *
 * @internal
 */
export function repositoriesByRest(owner: Owner): Listing<OwnedRepository> {
    const api = owner.api();
    const forge = owner.forge();
    const size = String(api.readWithin().pageOn(forge));
    const first = `${owner.url()}/${BY_REST[forge][owner.kind()]}${size}`;
    return new Listing(api, first, listed);
}

/**
 * The flow that lists the repositories `owner` owns.
 *
 * @internal
 */
export function repositories(owner: Owner): Listing<OwnedRepository> {
    const api = owner.api();
    const forge = owner.forge();
    const first = api.readWithin().pageOn(forge);
    if (forge === 'github') {
        return Listing.graphed(api, {
            query: GITHUB_QUERY,
            variables: { login: owner.login(), first, after: null, order: BY_NAME },
            read: page,
        });
    }
    if (forge === 'gitlab') {
        return Listing.graphed(api, {
            query: GITLAB_QUERY,
            variables: { login: owner.login(), first, after: null, subgroups: false, sort: null },
            read: page,
        });
    }
    return repositoriesByRest(owner);
}
