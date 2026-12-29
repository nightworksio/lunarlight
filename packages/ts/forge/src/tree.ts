// A tree of a repository: every entry below a path, however deep, or those of one directory alone.

import { percentForm } from '@nightworksio/lunarlight-http';

import { checkedPath, pathSegments } from './files.ts';
import type { Forge } from './forge.ts';
import { type End, Listing } from './listing.ts';
import { queried, segment } from './names.ts';
import { flag, items, maybe, maybeNumber, members, root, text } from './read.ts';
import type { Repository } from './repository.ts';

/** What an entry of a tree is: a file, an executable one, a symbolic link, a directory, or a submodule. */
export type EntryKind = 'file' | 'executable' | 'link' | 'directory' | 'submodule';

/** Every kind of entry, in the order Rust lists them. */
export const ENTRY_KINDS: readonly EntryKind[] = [
    'file',
    'executable',
    'link',
    'directory',
    'submodule',
];

/**
 * The kind of an entry of git's `kind` and `mode`; nothing for an object git has no tree entry of.
 *
 * @internal
 */
export function entryKindOf(kind: string, mode: string): EntryKind | undefined {
    if (kind === 'blob') {
        if (mode === '100755') {
            return 'executable';
        }
        return mode === '120000' ? 'link' : 'file';
    }
    if (kind === 'tree') {
        return 'directory';
    }
    return kind === 'commit' ? 'submodule' : undefined;
}

/**
 * The path below a GitLab project of its tree at `reference`, below `below` where it names a
 * directory, however deep where `deep` says, `size` entries a page.
 */
function labTree(
    reference: string,
    below: string | undefined,
    deep: boolean,
    size: string,
): string {
    const at = below === undefined ? '' : `path=${percentForm(below)}&`;
    const recursive = deep ? 'recursive=true&' : '';
    return `/repository/tree?${at}ref=${queried(reference)}&${recursive}per_page=${size}`;
}

/**
 * The path below a GitHub or Forgejo repository of its tree at `reference`, below `below` where it
 * names a directory, however deep where `deep` says: Forgejo pages it `size` entries at a time, and
 * GitHub answers it whole.
 */
function hubTree(
    forge: Forge,
    reference: string,
    below: string | undefined,
    deep: boolean,
    size: string,
): string {
    const at = below === undefined ? '' : `:${pathSegments(below)}`;
    let query: string;
    if (forge === 'github') {
        query = deep ? '?recursive=1' : '';
    } else {
        query = deep ? `?recursive=true&per_page=${size}` : `?per_page=${size}`;
    }
    return `/git/trees/${segment(reference)}${at}${query}`;
}

/**
 * The status, beside `404`, `forge` answers a tree with that is not there. Forgejo answers `400` for
 * every reference and path it finds no tree at. GitHub answers `422` for a path that is a file, and
 * for a commit it does not hold whose whole tree is asked for from the root.
 */
function absentOn(forge: Forge): number | undefined {
    if (forge === 'github') {
        return 422;
    }
    return forge === 'forgejo' ? 400 : undefined;
}

/** One entry of a tree. */
export class Entry {
    readonly #path: string;
    readonly #sha: string;
    readonly #kind: EntryKind;
    readonly #size: number | undefined;

    private constructor(path: string, sha: string, kind: EntryKind, size: number | undefined) {
        this.#path = path;
        this.#sha = sha;
        this.#kind = kind;
        this.#size = size;
    }

    /**
     * The entries one page of `forge`'s lists of the tree at `below`, how many it lists in all, and
     * where the listing stands after it.
     *
     * GitHub answers a tree in one page, and cuts it short past its own limit, which it says;
     * GitLab pages it as any listing.
     *
     * Forgejo pages it `per_page` entries at a time, no more than its operator's
     * `DefaultGitTreesPerPage` whatever is asked, and gives the pages no `Link`. Its `truncated`
     * does not say that pages remain past this one, whatever its API's description of `page` says:
     * it is set wherever the whole tree is longer than one page, on its last page too, and each
     * page counts every entry of the whole tree in `total_count` (`GetTreeBySHA` in
     * `services/repository/files/tree.go` of Forgejo's source). So a page that is not `truncated`
     * is the whole tree, and one that is ends the listing at the page at which the pages have
     * listed that count, since the page past it lists nothing. A page that is `truncated` and
     * counts nothing is read on as any listing is.
     *
     * @internal
     */
    static page(forge: Forge, below: string, body: string): readonly [Entry[], number, End] {
        const node = root(body);
        let read: (readonly [string, string, string, string, number | undefined])[];
        let end: End = 'paged';
        if (forge === 'gitlab') {
            read = items(node).map((entry) => {
                const found = members(entry);
                return [
                    text(found, 'path'),
                    text(found, 'id'),
                    text(found, 'type'),
                    text(found, 'mode'),
                    undefined,
                ] as const;
            });
        } else {
            const found = members(node);
            const tree = maybe(found, 'tree');
            read = (tree === undefined ? [] : items(tree)).map((entry) => {
                const held = members(entry);
                const path = text(held, 'path');
                return [
                    below === '' ? path : `${below}/${path}`,
                    text(held, 'sha'),
                    text(held, 'type'),
                    text(held, 'mode'),
                    maybeNumber(held, 'size'),
                ] as const;
            });
            if (!flag(found, 'truncated')) {
                end = 'last';
            } else if (forge === 'github') {
                end = 'cut';
            } else {
                end = maybeNumber(found, 'total_count') ?? 'paged';
            }
        }
        const entries: Entry[] = [];
        for (const [path, sha, type, mode, size] of read) {
            const kind = entryKindOf(type, mode);
            if (kind !== undefined) {
                const blob = kind === 'file' || kind === 'executable' || kind === 'link';
                entries.push(new Entry(path, sha, kind, blob ? size : undefined));
            }
        }
        return [entries, read.length, end];
    }

    /**
     * The listing of the entries below `path` of `repository`, or below its root where it names
     * none, at `reference`, a branch, a tag or a commit: however deep where `deep` says, and of that
     * directory alone where not.
     *
     * @internal
     * @throws {ForgeError} `bad_name` where `reference` is empty, `.` or `..`, or longer than is
     *   read, and `bad_path` where `path` is not a path
     */
    static listing(
        repository: Repository,
        reference: string,
        path: string | undefined,
        deep: boolean,
    ): Listing<Entry> {
        const below = path === undefined ? undefined : checkedPath(path);
        const forge = repository.forge();
        const size = String(repository.api().readWithin().pageOn(forge));
        const tail =
            forge === 'gitlab'
                ? labTree(reference, below, deep, size)
                : hubTree(forge, reference, below, deep, size);
        return new Listing(
            repository.api(),
            repository.url() + tail,
            (on, body) => Entry.page(on, below ?? '', body),
            undefined,
            absentOn(forge),
        );
    }

    /** Its path, from the repository's root. */
    path(): string {
        return this.#path;
    }

    /** The sha of its object: a blob's, a tree's, or a submodule's commit. */
    sha(): string {
        return this.#sha;
    }

    /** What it is. */
    kind(): EntryKind {
        return this.#kind;
    }

    /**
     * How many bytes its blob holds, where the forge says: GitHub and Forgejo say it of a file and a
     * link, and GitLab of none, so a caller that weighs what it reads before it reads it knows
     * where it cannot.
     */
    size(): number | undefined {
        return this.#size;
    }
}
