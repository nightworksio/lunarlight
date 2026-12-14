// A repository's branches: one read with the commit it is at, and one made from a commit.

import { isLowerHex } from '@nightworksio/lunarlight-crypto';

import { ForgeError } from './error.ts';
import type { Forge } from './forge.ts';
import { flag, members, needed, root, text } from './read.ts';

/** What a branch is named under, as a reference. */
export const HEADS = 'refs/heads/';

/**
 * Whether `sha` is written as a commit's full object id: 40 hexadecimal digits for SHA-1, 64 for
 * SHA-256, in lower case as git writes them.
 */
export function fullSha(sha: string): boolean {
    return (sha.length === 40 || sha.length === 64) && isLowerHex(sha);
}

/** A branch, as any of the forges describes it. */
export class Branch {
    readonly #name: string;
    readonly #sha: string;
    readonly #protected: boolean;

    private constructor(name: string, sha: string, isProtected: boolean) {
        this.#name = name;
        this.#sha = sha;
        this.#protected = isProtected;
    }

    /**
     * The branch `forge` answered with.
     *
     * @internal
     */
    static one(forge: Forge, body: string): Branch {
        const found = members(root(body));
        const sha = forge === 'github' ? 'sha' : 'id';
        const commit = members(needed(found, 'commit'));
        return new Branch(text(found, 'name'), text(commit, sha), flag(found, 'protected'));
    }

    /**
     * The branch `forge` answered it made: on GitHub the reference it made, and elsewhere the
     * branch.
     *
     * @internal
     */
    static made(forge: Forge, body: string): Branch {
        if (forge !== 'github') {
            return Branch.one(forge, body);
        }
        const found = members(root(body));
        const name = text(found, 'ref');
        const sha = text(members(needed(found, 'object')), 'sha');
        if (!name.startsWith(HEADS)) {
            throw new ForgeError('malformed');
        }
        return new Branch(name.slice(HEADS.length), sha, false);
    }

    /** Its name. */
    name(): string {
        return this.#name;
    }

    /** The sha of the commit it is at. */
    sha(): string {
        return this.#sha;
    }

    /**
     * Whether a rule of the forge's protects it, as the forge says; a branch just made is said to
     * be unprotected on GitHub, whose answer to making one says nothing of it.
     */
    protected(): boolean {
        return this.#protected;
    }
}
