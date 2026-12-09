// A tree of a repository: every entry below a path, however deep.

import type { End } from './listing.ts';
import type { Forge } from './forge.ts';
import { flag, items, maybe, members, root, text } from './read.ts';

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

/** One entry of a tree. */
export class Entry {
    readonly #path: string;
    readonly #sha: string;
    readonly #kind: EntryKind;

    private constructor(path: string, sha: string, kind: EntryKind) {
        this.#path = path;
        this.#sha = sha;
        this.#kind = kind;
    }

    /**
     * The entries one page of `forge`'s lists of the tree at `below`, how many it lists in all, and
     * where the listing stands after it.
     *
     * GitHub answers a tree in one page, and cuts it short past its own limit, which it says;
     * Forgejo pages it, and says by `truncated` that there are more pages, which are read as any
     * listing's are; GitLab pages it as any listing.
     *
     * @internal
     */
    static page(forge: Forge, below: string, body: string): readonly [Entry[], number, End] {
        const node = root(body);
        let read: (readonly [string, string, string, string])[];
        let end: End = 'paged';
        if (forge === 'gitlab') {
            read = items(node).map((entry) => {
                const found = members(entry, ['id', 'path', 'mode', 'type']);
                return [
                    text(found, 'path'),
                    text(found, 'id'),
                    text(found, 'type'),
                    text(found, 'mode'),
                ] as const;
            });
        } else {
            const found = members(node, ['tree', 'truncated']);
            const tree = maybe(found, 'tree');
            read = (tree === undefined ? [] : items(tree)).map((entry) => {
                const held = members(entry, ['path', 'mode', 'type', 'sha']);
                const path = text(held, 'path');
                return [
                    below === '' ? path : `${below}/${path}`,
                    text(held, 'sha'),
                    text(held, 'type'),
                    text(held, 'mode'),
                ] as const;
            });
            const truncated = flag(found, 'truncated');
            if (forge === 'github') {
                end = truncated ? 'cut' : 'last';
            }
        }
        const entries: Entry[] = [];
        for (const [path, sha, type, mode] of read) {
            const kind = entryKindOf(type, mode);
            if (kind !== undefined) {
                entries.push(new Entry(path, sha, kind));
            }
        }
        return [entries, read.length, end];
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
}
