// Looking for many exact texts at once.

import { append } from '@nightworksio/lunarlight-shared';

import type { Range } from './scan.ts';

/** A start of one of the texts. */
interface Node {
    readonly next: Map<number | undefined, Node>;
    /** The longest end of it that is a start of a text too. */
    shorter: Node | undefined;
    /** Which of the texts end here, and how long they are. */
    readonly ended: { readonly which: number; readonly length: number }[];
}

const node = (): Node => ({ next: new Map(), shorter: undefined, ended: [] });

/** Texts, as the automaton of Aho and Corasick: each byte is read once, however many there are. */
export class Exact {
    readonly #root = node();

    constructor(texts: readonly Uint8Array[]) {
        for (const [which, text] of texts.entries()) {
            let at = this.#root;
            for (const byte of text) {
                const next = at.next.get(byte) ?? node();
                at.next.set(byte, next);
                at = next;
            }
            at.ended.push({ which, length: text.length });
        }
        // The shorter ones first, because the longer ones are found by them.
        const nodes = [this.#root];
        for (const at of nodes) {
            for (const [byte, next] of at.next) {
                next.shorter = this.#after(at.shorter, byte);
                append(next.ended, next.shorter.ended);
                nodes.push(next);
            }
        }
    }

    /** Each of the texts that is in `text`, also where they overlap, and which it is. */
    found(text: Uint8Array): { which: number; range: Range }[] {
        const found: { which: number; range: Range }[] = [];
        let at = this.#root;
        for (let end = 1; end <= text.length; end++) {
            at = this.#after(at, text[end - 1]);
            for (const { which, length } of at.ended) {
                found.push({ which, range: [end - length, end] });
            }
        }
        return found;
    }

    /** Where `byte` goes on from `node`. */
    #after(node: Node | undefined, byte: number | undefined): Node {
        for (let at = node; at; at = at.shorter) {
            const next = at.next.get(byte);
            if (next) {
                return next;
            }
        }
        return this.#root;
    }
}
