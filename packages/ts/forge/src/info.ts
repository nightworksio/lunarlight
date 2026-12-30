// What a forge says of a repository beside something else, as the Rust crate's `info` reads it: the
// one a webhook delivery is of, and the one a package is linked to.
//
// A forge says less here than where the repository is read whole, and each forge other things, so
// what it did not say is told from what it said is not so: a filter that asks whether a repository
// is archived must not read silence as no.

import { byBytes } from '@nightworksio/lunarlight-shared';
import type { Node } from '@nightworksio/lunarlight-json';

import type { Forge } from './forge.ts';
import { type Visibility, flagged, named } from './owned.ts';
import {
    type Members,
    given,
    items,
    malformed,
    maybe,
    maybeFlag,
    maybeNumber,
    maybeText,
    members,
    text,
    textIn,
    within,
} from './read.ts';

/** A repository's custom properties, each with its values, in the order of their names. */
export type Properties = readonly (readonly [string, readonly string[]])[];

/**
 * A repository, as a forge describes it beside a webhook delivery or a package: its full path, and of
 * the rest what the forge says, `undefined` where it does not.
 *
 * GitHub and Forgejo describe it as they do where it is asked for. GitLab names its id, its names,
 * its page and who may see it in a delivery, and its id and its path beside a package.
 */
export interface RepositoryInfo {
    /** Its id on the forge, which stays the same where it is renamed or moved. */
    readonly id: number | undefined;
    /**
     * Its full path, which names it to `Api.repository`: `owner/name`, or a GitLab project's path
     * through its groups.
     */
    readonly path: string;
    /** Its own name, the last of its path. */
    readonly name: string;
    /**
     * The name it shows: a GitLab project's display name, which may hold spaces, and its own name
     * where the forge says no other.
     */
    readonly title: string;
    /** Its web page. */
    readonly url: string | undefined;
    /** Who may see it. A caller that shows what it was told takes silence for `private`. */
    readonly visibility: Visibility | undefined;
    /** Its topics, in the order the forge lists them. GitLab says none in a delivery. */
    readonly topics: readonly string[] | undefined;
    /** The custom properties GitHub sets on it: one GitHub leaves unset is left out. */
    readonly properties: Properties | undefined;
    /** Whether it is archived, and takes no more changes. */
    readonly archived: boolean | undefined;
    /** Whether it is a fork of another. */
    readonly fork: boolean | undefined;
    /** Whether it is a template others are made from. */
    readonly template: boolean | undefined;
    /** The language most of its code is in, as GitHub and Forgejo name it. */
    readonly language: string | undefined;
}

/** What a forge says of a repository, each part left out or `undefined` where it does not. */
type Said = { readonly [Part in keyof RepositoryInfo]?: RepositoryInfo[Part] | undefined };

/**
 * The repository at `path`, of which what `said` holds is said and nothing else.
 *
 * @internal
 */
export function infoAt(path: string, said: Said = {}): RepositoryInfo {
    const name = path.slice(path.lastIndexOf('/') + 1);
    return {
        id: said.id,
        path,
        name,
        title: said.title ?? name,
        url: said.url,
        visibility: said.visibility,
        topics: said.topics,
        properties: said.properties,
        archived: said.archived,
        fork: said.fork,
        template: said.template,
        language: said.language,
    };
}

/**
 * Each custom property GitHub's `custom_properties` sets, with its values, by name: one text, or
 * several for a property of several choices; one GitHub leaves unset, `null`, is left out. Nothing
 * where GitHub names none of them at all.
 *
 * @internal
 */
export function propertiesOf(found: Members): Properties | undefined {
    const node = maybe(found, 'custom_properties');
    if (node === undefined) {
        return undefined;
    }
    if (node.kind !== 'object') {
        throw malformed(node);
    }
    const set: (readonly [string, readonly string[]])[] = [];
    for (const value of within(node)) {
        if (value.kind === 'null') {
            continue;
        }
        const values = value.kind === 'string' ? [textIn(value)] : items(value).map(textIn);
        // A map of the crate's keeps the last of a name written twice, having read each.
        if (!value.shadowed) {
            set.push([value.name(), values]);
        }
    }
    return set.sort(([a], [b]) => byBytes(a, b));
}

/**
 * The repository `node` is, as GitHub, Forgejo and Gitea describe one beside something else, read as
 * `forge` writes it.
 *
 * @internal
 */
export function hubInfo(forge: Forge, node: Node): RepositoryInfo {
    const found = members(node);
    const topics = maybe(found, 'topics');
    const read = {
        visibility: maybeText(found, 'visibility'),
        private: maybeFlag(found, 'private'),
        internal: maybeFlag(found, 'internal') ?? false,
        named: maybeFlag(found, 'is_template'),
        template: maybeFlag(found, 'template'),
    };
    // GitHub names who may see it; Forgejo flags it, as GitHub does too, where it names nothing.
    let visibility: Visibility | undefined;
    if (forge === 'github' && read.visibility !== undefined) {
        visibility = named(read.visibility);
    } else if (read.private !== undefined) {
        visibility = flagged(read.private, read.internal);
    }
    return infoAt(text(found, 'full_name'), {
        id: maybeNumber(found, 'id'),
        url: maybeText(found, 'html_url'),
        visibility,
        topics: topics === undefined ? undefined : items(topics).map(textIn),
        properties: propertiesOf(found),
        archived: maybeFlag(found, 'archived'),
        fork: maybeFlag(found, 'fork'),
        template: read.named ?? read.template,
        language: given(maybeText(found, 'language')),
    });
}

/**
 * Who may see a project of each level GitLab's deliveries give one, as `Gitlab::VisibilityLevel`
 * numbers them, but for a private one.
 */
const LEVELS: ReadonlyMap<number, Visibility> = new Map([
    [10, 'internal'],
    [20, 'public'],
]);

/**
 * The project `node` is, as GitLab describes one in a delivery. A level GitLab adds is read as
 * private, so it is never read as more open than it is.
 *
 * @internal
 */
export function labInfo(node: Node): RepositoryInfo {
    const found = members(node);
    const level = maybeNumber(found, 'visibility_level');
    return infoAt(text(found, 'path_with_namespace'), {
        id: maybeNumber(found, 'id'),
        title: maybeText(found, 'name'),
        url: maybeText(found, 'web_url'),
        visibility: level === undefined ? undefined : (LEVELS.get(level) ?? 'private'),
    });
}
