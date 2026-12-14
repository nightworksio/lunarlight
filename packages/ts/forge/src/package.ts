// The packages a forge's registry holds: an owner's on GitHub and Forgejo, which name the
// repository each is linked to, and a project's or a group's on GitLab.

import type { Node } from '@nightworksio/lunarlight-json';

import type { Page } from './account.ts';
import { ForgeError } from './error.ts';
import type { Forge } from './forge.ts';
import { Listing } from './listing.ts';
import type { Moment } from './moment.ts';
import { queried, segment } from './names.ts';
import type { Owner } from './owner.ts';
import {
    atAny,
    items,
    maybe,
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
    readonly repository: string | undefined;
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
        return this.#of.repository;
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

/** The full path of the repository a package names as its `repository`, where it names one. */
function linked(found: ReadonlyMap<string, Node>): string | undefined {
    const repository = maybe(found, 'repository');
    return repository === undefined
        ? undefined
        : text(members(repository, ['full_name']), 'full_name');
}

/** A package, as GitHub lists an owner's. */
function hubPackage(node: Node): Package {
    const found = members(node, [
        'id',
        'name',
        'package_type',
        'html_url',
        'repository',
        'created_at',
        'updated_at',
    ]);
    const read = {
        id: number(found, 'id'),
        name: text(found, 'name'),
        kind: text(found, 'package_type'),
        url: maybeText(found, 'html_url'),
        repository: linked(found),
        created: maybeText(found, 'created_at'),
        updated: maybeText(found, 'updated_at'),
    };
    return Package.of({
        ...read,
        version: undefined,
        tags: [],
        created: atAny(read.created),
        updated: atAny(read.updated),
    });
}

/** A package's version, as GitLab lists a project's or a group's. */
function labPackage(node: Node): Package {
    const found = members(node, [
        'id',
        'name',
        'version',
        'package_type',
        'project_path',
        'created_at',
        '_links',
    ]);
    const links = maybe(found, '_links');
    const read = {
        id: number(found, 'id'),
        name: text(found, 'name'),
        version: maybeText(found, 'version'),
        kind: text(found, 'package_type'),
        repository: maybeText(found, 'project_path'),
        created: maybeText(found, 'created_at'),
        url: links === undefined ? undefined : maybeText(members(links, ['web_path']), 'web_path'),
    };
    return Package.of({ ...read, tags: [], created: atAny(read.created), updated: undefined });
}

/** A package's version, as Forgejo lists an owner's. */
function joPackage(node: Node): Package {
    const found = members(node, [
        'id',
        'name',
        'version',
        'type',
        'html_url',
        'repository',
        'created_at',
    ]);
    const read = {
        id: number(found, 'id'),
        name: text(found, 'name'),
        version: maybeText(found, 'version'),
        kind: text(found, 'type'),
        url: maybeText(found, 'html_url'),
        repository: linked(found),
        created: maybeText(found, 'created_at'),
    };
    return Package.of({ ...read, tags: [], created: atAny(read.created), updated: undefined });
}

/** The packages one page of `forge`'s lists, and how many. */
function page(forge: Forge, body: string): Page<Package> {
    const listed = items(root(body));
    const read = { github: hubPackage, gitlab: labPackage, forgejo: joPackage }[forge];
    return [listed.map(read), listed.length];
}

/** A version of the GitHub package `name` of the type `kind`, as GitHub lists them. */
function hubVersion(kind: string, name: string, node: Node): Package {
    const found = members(node, [
        'id',
        'name',
        'html_url',
        'created_at',
        'updated_at',
        'metadata',
    ]);
    const metadata = maybe(found, 'metadata');
    const described =
        metadata === undefined ? undefined : members(metadata, ['package_type', 'container']);
    const container = described === undefined ? undefined : maybe(described, 'container');
    const read = {
        id: number(found, 'id'),
        version: text(found, 'name'),
        url: maybeText(found, 'html_url'),
        created: maybeText(found, 'created_at'),
        updated: maybeText(found, 'updated_at'),
        kind: described === undefined ? undefined : maybeText(described, 'package_type'),
        tags: container === undefined ? [] : texts(members(container, ['tags']), 'tags'),
    };
    return Package.of({
        id: read.id,
        name,
        kind: read.kind ?? kind,
        version: read.version,
        tags: read.tags,
        repository: undefined,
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
    return new Listing(owner.api(), first, page);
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
    const read = (_: Forge, body: string): Page<Package> => {
        const listed = items(root(body));
        return [listed.map((node) => hubVersion(kind, name, node)), listed.length];
    };
    return new Listing(owner.api(), `${below}/versions?per_page=${size}`, read);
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
    return new Listing(repository.api(), first, page);
}
