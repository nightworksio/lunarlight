// The packages a forge's registry holds: an owner's on GitHub and Forgejo, which name the
// repository each is linked to, and a project's or a group's on GitLab; listed, or read back by a
// poll.

import { Stamped } from '@nightworksio/lunarlight-http';
import type { Node } from '@nightworksio/lunarlight-json';

import type { Page, Weighed } from './account.ts';
import type { Api } from './api.ts';
import { ForgeError } from './error.ts';
import type { Forge } from './forge.ts';
import { type RepositoryInfo, hubInfo, infoAt } from './info.ts';
import { Listing } from './listing.ts';
import type { Moment } from './moment.ts';
import { queried, segment } from './names.ts';
import { type Visibility, named } from './owned.ts';
import type { Owner } from './owner.ts';
import {
    type Members,
    atAny,
    items,
    maybe,
    maybeNumber,
    maybeText,
    members,
    number,
    root,
    text,
    texts,
} from './read.ts';
import type { Repository } from './repository.ts';

/** What a package holds. */
interface PackageFields {
    readonly id: number;
    readonly name: string;
    readonly kind: string;
    readonly version: string | undefined;
    readonly tags: readonly string[];
    readonly linked: RepositoryInfo | undefined;
    readonly repositoryId: number | undefined;
    readonly visibility: Visibility | undefined;
    readonly url: string | undefined;
    readonly created: Moment | undefined;
    readonly updated: Moment | undefined;
}

/**
 * A package, or one version of it, as any of the forges lists it.
 *
 * GitHub lists an owner's packages, and each package's versions apart; GitLab and Forgejo list
 * each version as a package of its own, with its version.
 */
export class Package {
    readonly #of: PackageFields;

    private constructor(fields: PackageFields) {
        this.#of = fields;
    }

    /** @internal */
    static of(fields: PackageFields): Package {
        return new Package(fields);
    }

    /** Its id, or its version's, on the forge. */
    id(): number {
        return this.#of.id;
    }

    /** Its name. */
    name(): string {
        return this.#of.name;
    }

    /** Its type, as the forge names it: `container`, `npm`, `maven` and the like. */
    kind(): string {
        return this.#of.kind;
    }

    /**
     * Its version, where it is one: GitHub's version's name, which is a digest for a container's,
     * and GitLab's and Forgejo's `version`. Nothing for a package GitHub lists, whose versions are
     * listed apart.
     */
    version(): string | undefined {
        return this.#of.version;
    }

    /** The tags of a container's version, on GitHub. */
    tags(): readonly string[] {
        return this.#of.tags;
    }

    /**
     * The full path of the repository it is linked to, where the forge names one: GitHub's and
     * Forgejo's, and the project of a package a GitLab group lists.
     */
    repository(): string | undefined {
        return this.#of.linked?.path;
    }

    /**
     * The repository it is linked to, as the forge describes it beside the package: GitHub's and
     * Forgejo's with who may see it, its topics, its custom properties and the rest, each where the
     * forge says, and the project of a package a GitLab group lists by its path and its id alone. A
     * repository may be seen by fewer than the package's own {@link Package.visibility} says, so a
     * caller that shows both holds them to the stricter.
     */
    linked(): RepositoryInfo | undefined {
        return this.#of.linked;
    }

    /**
     * The id of the repository it is linked to, where the forge names one: GitHub's and Forgejo's,
     * and on GitLab its project's, which stays the same where the repository is renamed or moved.
     */
    repositoryId(): number | undefined {
        return this.#of.repositoryId;
    }

    /**
     * Who may see it, where the forge says: GitHub's package's own visibility, and on Forgejo its
     * owner's, which a package takes, a `limited` owner's seen by anyone signed in, as internal.
     * GitLab's is its project's, which it does not name.
     */
    visibility(): Visibility | undefined {
        return this.#of.visibility;
    }

    /**
     * Its web page as the forge names it: a URL on GitHub and Forgejo, and on GitLab its path on
     * the instance's web host, which is all GitLab names.
     */
    url(): string | undefined {
        return this.#of.url;
    }

    /** When it, or its version, was published. */
    created(): Moment | undefined {
        return this.#of.created;
    }

    /** When it last changed, on GitHub. */
    updated(): Moment | undefined {
        return this.#of.updated;
    }
}

/** The repository a package of `forge` names as its `repository`, and its id, where it names one. */
function linkedIn(
    forge: Forge,
    found: Members,
): { linked: RepositoryInfo | undefined; repositoryId: number | undefined } {
    const repository = maybe(found, 'repository');
    const linked = repository === undefined ? undefined : hubInfo(forge, repository);
    return { linked, repositoryId: linked?.id };
}

/** What Forgejo calls an owner seen by anyone signed in. */
const LIMITED = 'limited';

/** Who may see a Forgejo package: its owner's visibility, a `limited` owner's as internal. */
function joVisibility(found: Members): Visibility | undefined {
    const owner = maybe(found, 'owner');
    const said = owner === undefined ? undefined : maybeText(members(owner), 'visibility');
    if (said === undefined) {
        return undefined;
    }
    return said === LIMITED ? 'internal' : named(said);
}

/** A package, as GitHub lists an owner's. */
function hubPackage(forge: Forge, node: Node): Package {
    const found = members(node);
    const read = {
        id: number(found, 'id'),
        name: text(found, 'name'),
        kind: text(found, 'package_type'),
        url: maybeText(found, 'html_url'),
        ...linkedIn(forge, found),
        visibility: maybeText(found, 'visibility'),
        created: maybeText(found, 'created_at'),
        updated: maybeText(found, 'updated_at'),
    };
    return Package.of({
        ...read,
        visibility: read.visibility === undefined ? undefined : named(read.visibility),
        version: undefined,
        tags: [],
        created: atAny(read.created),
        updated: atAny(read.updated),
    });
}

/** A package's version, as GitLab lists a project's or a group's. */
function labPackage(_: Forge, node: Node): Package {
    const found = members(node);
    const links = maybe(found, '_links');
    const read = {
        id: number(found, 'id'),
        name: text(found, 'name'),
        version: maybeText(found, 'version'),
        kind: text(found, 'package_type'),
        path: maybeText(found, 'project_path'),
        repositoryId: maybeNumber(found, 'project_id'),
        created: maybeText(found, 'created_at'),
        url: links === undefined ? undefined : maybeText(members(links), 'web_path'),
    };
    return Package.of({
        ...read,
        linked: read.path === undefined ? undefined : infoAt(read.path, { id: read.repositoryId }),
        visibility: undefined,
        tags: [],
        created: atAny(read.created),
        updated: undefined,
    });
}

/** A package's version, as Forgejo lists an owner's. */
function joPackage(forge: Forge, node: Node): Package {
    const found = members(node);
    const read = {
        id: number(found, 'id'),
        name: text(found, 'name'),
        version: maybeText(found, 'version'),
        kind: text(found, 'type'),
        url: maybeText(found, 'html_url'),
        ...linkedIn(forge, found),
        visibility: joVisibility(found),
        created: maybeText(found, 'created_at'),
    };
    return Package.of({ ...read, tags: [], created: atAny(read.created), updated: undefined });
}

/**
 * A package as a poll weighs it: by its id and when it was published, which never changes, so one
 * the poll before read is known by its id.
 */
function weighedPackage(found: Package): Weighed<Package> {
    return [new Stamped(String(found.id()), found.created()?.epochNanoseconds), found];
}

/** How a package of `forge` is read from one item of a page. */
type ReadOne = (forge: Forge, node: Node) => Package;

/** A package of `forge`'s registry as it lists it. */
function anyPackage(forge: Forge, node: Node): Package {
    return { github: hubPackage, gitlab: labPackage, forgejo: joPackage }[forge](forge, node);
}

/**
 * The listing of `first`, below `api`, each item of a page read by `one`, that a poll reads back:
 * on GitHub, which says nothing of the order it lists an owner's packages or a package's versions
 * in, whole, and with no validators, as a first page that did not change says nothing of those past
 * it, unless the caller says it is `newestFirst`; GitLab, asked so, and Forgejo list each the newest
 * first, so a poll reads them back to one the poll before had read.
 */
function polled(api: Api, first: string, one: ReadOne): Listing<Package> {
    const page = (forge: Forge, body: string): Page<Package> => {
        const listed = items(root(body));
        return [listed.map((node) => one(forge, node)), listed.length];
    };
    const weigh = (forge: Forge, body: string): readonly Weighed<Package>[] =>
        items(root(body)).map((node) => weighedPackage(one(forge, node)));
    return new Listing(api, first, page, { weigh, byMade: api.forge() === 'github' });
}

/** A version of the GitHub package `name` of the type `kind`, as GitHub lists them. */
function hubVersion(kind: string, name: string, node: Node): Package {
    const found = members(node);
    const metadata = maybe(found, 'metadata');
    const described = metadata === undefined ? undefined : members(metadata);
    const container = described === undefined ? undefined : maybe(described, 'container');
    const read = {
        id: number(found, 'id'),
        version: text(found, 'name'),
        url: maybeText(found, 'html_url'),
        created: maybeText(found, 'created_at'),
        updated: maybeText(found, 'updated_at'),
        kind: described === undefined ? undefined : maybeText(described, 'package_type'),
        tags: container === undefined ? [] : texts(members(container), 'tags'),
    };
    return Package.of({
        id: read.id,
        name,
        kind: read.kind ?? kind,
        version: read.version,
        tags: read.tags,
        linked: undefined,
        repositoryId: undefined,
        visibility: undefined,
        url: read.url,
        created: atAny(read.created),
        updated: atAny(read.updated),
    });
}

/** `kind`, a package's type, as the value of the query parameter `name`, where it names one. */
function typed(kind: string | undefined, name: string): string {
    return kind === undefined ? '' : `&${name}=${queried(kind)}`;
}

/**
 * The flow that lists `owner`'s packages of the type `kind`, or of every type.
 *
 * @internal
 */
export function packages(owner: Owner, kind?: string): Listing<Package> {
    const forge = owner.forge();
    const size = String(owner.api().readWithin().pageOn(forge));
    let first: string;
    if (forge === 'github') {
        if (kind === undefined) {
            throw new ForgeError('unsupported');
        }
        first = `${owner.url()}/packages?per_page=${size}${typed(kind, 'package_type')}`;
    } else if (forge === 'gitlab') {
        if (owner.kind() === 'user') {
            throw new ForgeError('unsupported');
        }
        const query = `order_by=created_at&sort=desc&per_page=${size}`;
        first = `${owner.url()}/packages?${query}${typed(kind, 'package_type')}`;
    } else {
        const below = `${owner.api().base()}/packages/${segment(owner.login())}`;
        first = `${below}?limit=${size}${typed(kind, 'type')}`;
    }
    return polled(owner.api(), first, anyPackage);
}

/**
 * The flow that lists the versions of `owner`'s GitHub package `name` of the type `kind`.
 *
 * @internal
 */
export function packageVersions(owner: Owner, kind: string, name: string): Listing<Package> {
    if (owner.forge() !== 'github') {
        throw new ForgeError('unsupported');
    }
    if (kind.includes('/')) {
        throw new ForgeError('bad_name');
    }
    const size = String(owner.api().readWithin().pageOn('github'));
    const below = `${owner.url()}/packages/${segment(kind)}/${segment(name)}`;
    const one = (_: Forge, node: Node): Package => hubVersion(kind, name, node);
    return polled(owner.api(), `${below}/versions?per_page=${size}`, one);
}

/**
 * The flow that lists each version of `repository`'s packages, a GitLab project's, of the type
 * `kind`, or of every type.
 *
 * @internal
 */
export function projectPackages(repository: Repository, kind?: string): Listing<Package> {
    if (repository.forge() !== 'gitlab') {
        throw new ForgeError('unsupported');
    }
    const size = String(repository.api().readWithin().pageOn('gitlab'));
    const query = `order_by=created_at&sort=desc&per_page=${size}`;
    const first = `${repository.url()}/packages?${query}${typed(kind, 'package_type')}`;
    return polled(repository.api(), first, anyPackage);
}
