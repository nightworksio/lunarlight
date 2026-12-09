// JSON Pointer (RFC 6901), read, written and resolved as the Rust crate's `Pointer` is: the tokens
// on the way to a value, each a key of an object or an index of an array.

import { utf8 } from '@nightworksio/lunarlight-bytes';

import type { Document, Node } from './document.ts';
import { BYTES, DEPTH, type Limits } from './parse.ts';

/** What makes a text no JSON Pointer, by its name in every language. */
export type PointerKind = 'too_long' | 'too_deep' | 'rooted' | 'escape';

const SAYS: Readonly<Record<PointerKind, string>> = {
    too_long: 'the pointer is longer than is read',
    too_deep: 'the pointer is deeper than is read',
    rooted: 'a pointer is empty or starts with `/`',
    escape: 'a `~` in a pointer is written `~0`, and a `/` in a token `~1`',
};

/** Why a text is no JSON Pointer, and where: never the text, as a key may be a credential. */
export class PointerError extends Error {
    override readonly name = 'PointerError';
    /** The kind's name, the same in every language. */
    readonly kind: PointerKind;
    /** The byte of the text the fault is at, counted from 0 in its UTF-8. */
    readonly at: number;

    /** @internal */
    constructor(kind: PointerKind, at: number) {
        super(`${SAYS[kind]}, at byte ${at}`);
        this.kind = kind;
        this.at = at;
    }
}

/**
 * A JSON Pointer: the tokens on the way to a value, held as they read once their escapes are
 * undone. The empty pointer names the whole document.
 */
export class Pointer {
    readonly #tokens: readonly string[];

    private constructor(tokens: readonly string[]) {
        this.#tokens = tokens;
    }

    /** The pointer to the whole document. */
    static root(): Pointer {
        return new Pointer([]);
    }

    /**
     * `text` read as a pointer, within `limits`: a {@link PointerError} where it is longer or deeper
     * than they take, does not start with `/`, or holds a `~` followed by neither `0` nor `1`.
     */
    static parse(text: string, limits: Limits = {}): Pointer {
        const bytes = limits.bytes ?? BYTES;
        if (utf8(text).length > bytes) {
            throw new PointerError('too_long', bytes);
        }
        if (text === '') {
            return Pointer.root();
        }
        if (!text.startsWith('/')) {
            throw new PointerError('rooted', 0);
        }
        const tokens: string[] = [];
        let at = 1;
        for (const written of text.slice(1).split('/')) {
            if (tokens.length === (limits.depth ?? DEPTH)) {
                throw new PointerError('too_deep', at - 1);
            }
            const broken = /~(?![01])/.exec(written);
            if (broken !== null) {
                throw new PointerError('escape', at + utf8(written.slice(0, broken.index)).length);
            }
            tokens.push(written.replaceAll('~1', '/').replaceAll('~0', '~'));
            at += utf8(written).length + 1;
        }
        return new Pointer(tokens);
    }

    /** The pointer one token deeper: `token` is a key or an index, as it reads. */
    child(token: string): Pointer {
        return new Pointer([...this.#tokens, token]);
    }

    /** The tokens, from the outermost, as they read. */
    tokens(): readonly string[] {
        return [...this.#tokens];
    }

    /** Whether it names the whole document. */
    isRoot(): boolean {
        return this.#tokens.length === 0;
    }

    /** The pointer as RFC 6901 writes it, each token escaped. */
    toString(): string {
        return this.#tokens
            .map((token) => `/${token.replaceAll('~', '~0').replaceAll('/', '~1')}`)
            .join('');
    }

    /** How many tokens it has, and not what they say. */
    toJSON(): { readonly tokens: number } {
        return { tokens: this.#tokens.length };
    }
}

/**
 * The value `pointer` names in `document`, where there is one: each token a key of an object, the
 * last member with it, or an index of an array, `0` or digits that do not start with `0`. Nothing
 * where a token names nothing, `-` among them.
 */
export function pointed(document: Document, pointer: Pointer): Node | undefined {
    let node: Node | undefined = document.root();
    for (const token of pointer.tokens()) {
        node =
            node?.kind === 'object'
                ? node.children.findLast((member) => member.key?.name === token)
                : node?.kind === 'array' && /^(?:0|[1-9]\d*)$/.test(token)
                  ? node.children[Number(token)]
                  : undefined;
    }
    return node;
}

/** The pointer that names `node`, from the root of its document, as its path names it. */
export function pointerOf(node: Node): Pointer {
    return node.path.reduce<Pointer>(
        (pointer, step) => pointer.child(String(step)),
        Pointer.root(),
    );
}
