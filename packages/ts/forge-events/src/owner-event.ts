// What an owner's repositories, their references and packages came to, as the Rust crate's
// `event::owner` reads it: a branch or a tag made, a package published, a repository made or
// changed, and an app's installation given other repositories. GitHub and Forgejo send these;
// GitLab's push says a reference was made, and it sends none of the rest to a project.

import { type Forge, Installation, type RepositoryInfo } from '@nightworksio/lunarlight-forge';
import {
    type Members,
    hubInfo,
    items,
    malformed,
    maybe,
    maybeText,
    members,
    needed,
    text,
} from '@nightworksio/lunarlight-forge/family/read';
import type { Node } from '@nightworksio/lunarlight-json';

import { hubRepository } from './delivered.ts';

/**
 * A branch or a tag made, as GitHub's and Forgejo's `create` says it. It names no commit, which the
 * push of the same reference does. GitHub sends none where more than three tags are made at once.
 */
export class CreateEvent {
    readonly #source: RepositoryInfo;
    readonly #name: string;
    readonly #said: string;

    private constructor(source: RepositoryInfo, name: string, said: string) {
        this.#source = source;
        this.#name = name;
        this.#said = said;
    }

    /**
     * The `create` event `forge` sent as `node`. GitHub writes the name of what was made, and
     * Forgejo its reference in full.
     *
     * @internal
     */
    static read(forge: Forge, node: Node): CreateEvent {
        const found = members(node);
        const reference = text(found, 'ref');
        const said = text(found, 'ref_type');
        const under = said === 'tag' ? 'refs/tags/' : 'refs/heads/';
        const name = reference.startsWith(under) ? reference.slice(under.length) : reference;
        return new CreateEvent(hubRepository(forge, found), name, said);
    }

    /** The full path of the repository it was made in. */
    repository(): string {
        return this.#source.path;
    }

    /** The repository it was made in, as the delivery describes it. */
    source(): RepositoryInfo {
        return this.#source;
    }

    /** The branch's name, where a branch was made. */
    branch(): string | undefined {
        return this.#said === 'branch' ? this.#name : undefined;
    }

    /** The tag's name, where a tag was made. */
    tag(): string | undefined {
        return this.#said === 'tag' ? this.#name : undefined;
    }

    /** The forge's own word for what was made: `branch` or `tag`. */
    said(): string {
        return this.#said;
    }
}

/** What a package event holds. */
interface PackageFields {
    readonly source: RepositoryInfo | undefined;
    readonly said: string;
    readonly name: string;
    readonly kind: string;
    readonly version: string | undefined;
    readonly url: string | undefined;
}

/**
 * A package's version published, changed or deleted, as GitHub's `package` and `registry_package`,
 * alike but for the name they hold it under, and Forgejo's `package` say it.
 */
export class PackageEvent {
    readonly #of: PackageFields;

    private constructor(fields: PackageFields) {
        this.#of = fields;
    }

    /**
     * The package event `forge` sent as `node`.
     *
     * @internal
     */
    static read(forge: Forge, node: Node): PackageEvent {
        const found = members(node);
        const said = text(found, 'action');
        const linked = (by: Members): RepositoryInfo | undefined => {
            const repository = maybe(by, 'repository');
            return repository === undefined ? undefined : hubInfo(forge, repository);
        };
        if (forge === 'forgejo') {
            const held = members(needed(found, 'package'));
            return new PackageEvent({
                source: linked(held),
                said,
                name: text(held, 'name'),
                kind: text(held, 'type'),
                version: maybeText(held, 'version'),
                url: maybeText(held, 'html_url'),
            });
        }
        const named = maybe(found, 'package');
        const registered = maybe(found, 'registry_package');
        const written = named ?? registered;
        if (written === undefined) {
            throw malformed();
        }
        const held = members(written);
        const version = maybe(held, 'package_version');
        return new PackageEvent({
            source: linked(found),
            said,
            name: text(held, 'name'),
            kind: text(held, 'package_type'),
            version: version === undefined ? undefined : maybeText(members(version), 'version'),
            url: maybeText(held, 'html_url'),
        });
    }

    /**
     * The repository the package is linked to, as the delivery describes it, where it is linked to
     * one: a package is its owner's, and an owner's webhook says those of no repository too.
     */
    source(): RepositoryInfo | undefined {
        return this.#of.source;
    }

    /**
     * The forge's own word for what it did: GitHub's `published` and `updated`, Forgejo's `created`
     * and `deleted`.
     */
    said(): string {
        return this.#of.said;
    }

    /** The package's name. */
    name(): string {
        return this.#of.name;
    }

    /** Its type, as the forge names it: `container`, `npm` and the like. */
    kind(): string {
        return this.#of.kind;
    }

    /** The version it is of, where the forge says: a digest for a container's on GitHub. */
    version(): string | undefined {
        return this.#of.version;
    }

    /** Its web page, where the forge names one. */
    url(): string | undefined {
        return this.#of.url;
    }
}

/**
 * A repository made, deleted, renamed, moved, archived or shown to others, as GitHub's and Forgejo's
 * `repository` says it.
 */
export class RepositoryEvent {
    readonly #source: RepositoryInfo;
    readonly #said: string;

    private constructor(source: RepositoryInfo, said: string) {
        this.#source = source;
        this.#said = said;
    }

    /**
     * The repository event `forge` sent as `node`.
     *
     * @internal
     */
    static read(forge: Forge, node: Node): RepositoryEvent {
        const found = members(node);
        return new RepositoryEvent(hubRepository(forge, found), text(found, 'action'));
    }

    /** The full path of the repository, as it is after the event. */
    repository(): string {
        return this.#source.path;
    }

    /** The repository, as the delivery describes it after the event. */
    source(): RepositoryInfo {
        return this.#source;
    }

    /**
     * The forge's own word for what was done to it: `created`, `deleted`, and on GitHub `archived`,
     * `renamed`, `transferred`, `privatized` and the like.
     */
    said(): string {
        return this.#said;
    }
}

/**
 * An app's installation given repositories or losing them, as GitHub's `installation_repositories`
 * says it, which every app is sent.
 */
export class InstallationRepositoriesEvent {
    readonly #installation: Installation;
    readonly #said: string;
    readonly #added: readonly RepositoryInfo[];
    readonly #removed: readonly RepositoryInfo[];

    private constructor(
        installation: Installation,
        said: string,
        added: readonly RepositoryInfo[],
        removed: readonly RepositoryInfo[],
    ) {
        this.#installation = installation;
        this.#said = said;
        this.#added = added;
        this.#removed = removed;
    }

    /**
     * The installation's change of repositories GitHub sent as `node`.
     *
     * @internal
     */
    static read(node: Node): InstallationRepositoriesEvent {
        const found = members(node);
        const named = (name: string): RepositoryInfo[] => {
            const written = maybe(found, name);
            return written === undefined ? [] : items(written).map((one) => hubInfo('github', one));
        };
        return new InstallationRepositoriesEvent(
            new Installation(members(needed(found, 'installation'))),
            text(found, 'action'),
            named('repositories_added'),
            named('repositories_removed'),
        );
    }

    /** The installation, with the account or the enterprise it is on. */
    installation(): Installation {
        return this.#installation;
    }

    /** GitHub's own word for what was done: `added` or `removed`. */
    said(): string {
        return this.#said;
    }

    /** The repositories it was given. */
    added(): readonly RepositoryInfo[] {
        return this.#added;
    }

    /**
     * The repositories it lost. GitHub names none where an installation on all of an owner's
     * repositories is held to some, so a caller that keeps a list of them reads it again.
     */
    removed(): readonly RepositoryInfo[] {
        return this.#removed;
    }
}
