// JSON Pointer (RFC 6901), read, written and resolved as the Rust crate's `Pointer` is: the tokens
// on the way to a value, each a key of an object or an index of an array.

import { isWhole, longerThan, RefusedAt, utf8 } from '@nightworksio/lunarlight-shared';
import { joined, type Message, type Said, type Says } from '@nightworksio/lunarlight-said';

import type { Document, Node } from './document.ts';
import * as messages from './messages.ts';
import { Limits } from './parse.ts';

/** What makes a text no JSON Pointer, by its name in every language. */
export type PointerKind = 'too_long' | 'too_deep' | 'rooted' | 'escape';

/** What each kind means, by the name it has in every language. */
const SAYS: Readonly<Record<PointerKind, () => Message>> = {
    too_long: messages.pointerTooLong,
    too_deep: messages.pointerTooDeep,
    rooted: messages.pointerRooted,
    escape: messages.pointerEscape,
};

/** Why a text is no JSON Pointer, and where: never the text, as a key may be a credential. */
export class PointerError extends RefusedAt<PointerKind> implements Says {
    override readonly name = 'PointerError';
    /** What it says, in no language. */
    readonly said: Said;

    /** @internal */
    constructor(kind: PointerKind, at: number) {
        const fault = SAYS[kind]();
        super(kind, fault.english, at);
        this.said = joined.atByte(fault, at).said;
    }
}

/**
 * A JSON Pointer: the tokens on the way to a value, held as they read once their escapes are
 * undone. The empty pointer names the whole document.
 */
export class Pointer {
    readonly #parts: readonly string[];

    private constructor(tokens: readonly string[]) {
        this.#parts = tokens;
    }

    /** The pointer to the whole document. */
    static root(): Pointer {
        return new Pointer([]);
    }

    /**
     * `text` read as a pointer, within `limits`: a {@link PointerError} where it is longer or deeper
     * than they take, does not start with `/`, or holds a `~` followed by neither `0` nor `1`.
     */
    static parse(text: string, limits: Limits = new Limits()): Pointer {
        const bytes = limits.mostBytes();
        if (longerThan(text, bytes)) {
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
            if (tokens.length === limits.mostDepth()) {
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
        return new Pointer([...this.#parts, token]);
    }

    /** The tokens, from the outermost, as they read. */
    tokens(): readonly string[] {
        return [...this.#parts];
    }

    /** Whether it names the whole document. */
    isRoot(): boolean {
        return this.#parts.length === 0;
    }

    /** The pointer as RFC 6901 writes it, each token escaped. */
    toString(): string {
        return this.#parts
            .map((token) => `/${token.replaceAll('~', '~0').replaceAll('/', '~1')}`)
            .join('');
    }

    /** How many tokens it has, and not what they say. */
    toJSON(): { readonly tokens: number } {
        return { tokens: this.#parts.length };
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
        if (node?.kind === 'object') {
            node = node.children.findLast((member) => member.name() === token);
        } else if (node?.kind === 'array' && isWhole(token)) {
            node = node.children[Number(token)];
        } else {
            return undefined;
        }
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
