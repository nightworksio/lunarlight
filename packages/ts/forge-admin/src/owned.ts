// An owner's repositories listed in an order, and the custom properties of each of a GitHub
// organization's repositories.
//
// The core's `Owner.repositories` lists GitHub's by name and GitLab's in GitLab's own order;
// `ordered` asks either in another, where the forge lists in it, and the same of
// `Owner.repositoriesByRest`. Forgejo lists an owner's repositories the oldest first, the one order
// it has.

import {
    type Forge,
    ForgeError,
    Listing,
    type OwnedRepository,
    type Owner,
} from '@nightworksio/lunarlight-forge';
import { type Page, pageSize, sizedBy } from '@nightworksio/lunarlight-forge/family/listing';
import {
    type Members,
    items,
    maybe,
    members,
    needed,
    number,
    root,
    text,
    textIn,
} from '@nightworksio/lunarlight-forge/family/read';

/**
 * The order an owner's repositories are listed in: by name, as GitHub lists them unless asked
 * otherwise, and GitLab by full path; the oldest first, as Forgejo lists them; or the most
 * recently pushed to first, on GitLab the most recently active first.
 */
export type RepositoryOrder = 'by_name' | 'by_creation' | 'pushed';

/** Every order, in the order Rust lists them. */
export const REPOSITORY_ORDERS: readonly RepositoryOrder[] = ['by_name', 'by_creation', 'pushed'];

/** GitHub's `orderBy` of `order`. */
function github(order: RepositoryOrder): { readonly field: string; readonly direction: string } {
    switch (order) {
        case 'by_name':
            return { field: 'NAME', direction: 'ASC' };
        case 'by_creation':
            return { field: 'CREATED_AT', direction: 'ASC' };
        default:
            return { field: 'PUSHED_AT', direction: 'DESC' };
    }
}

/**
 * How GitHub's and GitLab's REST APIs are asked for each order: by what, and which way. Forgejo is
 * asked for none.
 */
const BY_REST: Readonly<
    Record<
        'github' | 'gitlab',
        Record<RepositoryOrder, readonly [[string, string], [string, string]]>
    >
> = {
    github: {
        by_name: [
            ['sort', 'full_name'],
            ['direction', 'asc'],
        ],
        by_creation: [
            ['sort', 'created'],
            ['direction', 'asc'],
        ],
        pushed: [
            ['sort', 'pushed'],
            ['direction', 'desc'],
        ],
    },
    gitlab: {
        by_name: [
            ['order_by', 'path'],
            ['sort', 'asc'],
        ],
        by_creation: [
            ['order_by', 'id'],
            ['sort', 'asc'],
        ],
        pushed: [
            ['order_by', 'last_activity_at'],
            ['sort', 'desc'],
        ],
    },
};

/**
 * `listing`, an owner's repositories, in the order `order` says: GitHub's by name unless asked
 * otherwise, GitLab's in its own order, and Forgejo's the oldest first, which is the one order it
 * lists them in. By name, GitLab's REST API lists by the last of each path.
 *
 * @throws {ForgeError} `unsupported` where the forge lists in no such order: GitLab's GraphQL API by
 *   creation, and Forgejo by name or by push
 */
export function ordered(
    listing: Listing<OwnedRepository>,
    order: RepositoryOrder,
): Listing<OwnedRepository> {
    const forge = listing.forge();
    if (forge !== 'forgejo' && !listing.ofGraph()) {
        const [by, way] = BY_REST[forge][order];
        return listing.askingAnew(...by).askingAnew(...way);
    }
    if (forge === 'github') {
        return listing.varied('order', github(order));
    }
    if (forge === 'gitlab' && order !== 'by_creation') {
        return listing.varied('sort', order === 'by_name' ? 'FULL_PATH_ASC' : 'ACTIVITY_DESC');
    }
    if (forge === 'forgejo' && order === 'by_creation') {
        return listing;
    }
    throw new ForgeError('unsupported');
}

/** What a repository's custom properties hold. */
interface PropertiesFields {
    readonly id: number;
    readonly name: string;
    readonly path: string;
    readonly properties: readonly (readonly [string, readonly string[]])[];
}

/**
 * A repository's custom properties, as its organization lists them on GitHub: each property it has
 * a value for, by name, with that value, a list of one where GitHub writes a text.
 */
export class RepositoryProperties {
    readonly #of: PropertiesFields;

    private constructor(fields: PropertiesFields) {
        this.#of = fields;
    }

    /** @internal */
    static of(fields: PropertiesFields): RepositoryProperties {
        return new RepositoryProperties(fields);
    }

    /** The repository's id. */
    id(): number {
        return this.#of.id;
    }

    /** The repository's own name. */
    name(): string {
        return this.#of.name;
    }

    /** The repository's full path, `owner/name`. */
    path(): string {
        return this.#of.path;
    }

    /**
     * Each property with its value, in the order GitHub lists them: one that may hold several
     * values holds each, and one GitHub names with no value holds none.
     */
    properties(): readonly (readonly [string, readonly string[]])[] {
        return this.#of.properties;
    }
}

/**
 * The values of the property `found`, as GitHub writes them: a text, a list of texts, or none.
 *
 * @throws {ForgeError} `malformed` where it writes another
 */
function valuesIn(found: Members): readonly string[] {
    const value = maybe(found, 'value');
    if (value === undefined) {
        return [];
    }
    if (value.kind === 'string') {
        return [textIn(value)];
    }
    return items(value).map(textIn);
}

/** The repositories' properties one page of GitHub's lists, and how many. */
function properties(_: Forge, body: string): Page<RepositoryProperties> {
    const listed = items(root(body)).map((node) => {
        const found = members(node);
        return RepositoryProperties.of({
            id: number(found, 'repository_id'),
            name: text(found, 'repository_name'),
            path: text(found, 'repository_full_name'),
            properties: items(needed(found, 'properties')).map((property) => {
                const named = members(property);
                return [text(named, 'property_name'), valuesIn(named)] as const;
            }),
        });
    });
    return [listed, listed.length];
}

/**
 * The flow that lists the custom properties of each of `owner`'s repositories, a GitHub
 * organization's, each repository with the properties it has a value for.
 *
 * @throws {ForgeError} `unsupported` on GitLab and Forgejo, which have none, and for a GitHub user,
 *   whose repositories have none
 */
export function customProperties(owner: Owner): Listing<RepositoryProperties> {
    if (owner.forge() !== 'github' || owner.kind() !== 'organization') {
        throw new ForgeError('unsupported');
    }
    const api = owner.api();
    const first = `${owner.url()}/properties/values?${sizedBy('github')}=${String(pageSize(api))}`;
    return new Listing(api, first, properties);
}
