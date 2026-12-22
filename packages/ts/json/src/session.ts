// Several edits made on one text, each seeing the ones before it, as the Rust crate's `Session`
// makes them.
//
// An edit planned on a `Document` is planned on the text it was read from, so a second edit planned
// on the same document knows nothing of the first: a key added and then set, or an object made and
// then filled, is not in it. A session plans each edit on the text as the edits before it left it,
// and makes it at once, so every one is planned, styled and bounded as it would be on its own.
//
// The text is read once, into a tree each edit changes in place, so a run of edits takes time
// about in proportion to the text and the edits together. Each part of the tree is a run of the
// text as it was given or of the text the edits added, so that `edits` answers the changes as byte
// ranges of that first text: a caller that keeps its own positions, as an editor's buffer does,
// replays them there. Every byte no edit touched is kept as it was, and an edit that undoes one
// before it leaves no change behind.

import { joined, lossy, same } from '@nightworksio/lunarlight-bytes';
import { inspectedAs } from '@nightworksio/lunarlight-secret';

import { type Planned, Planner, type Step } from './edit.ts';
import { Edits } from './edits.ts';
import { Live } from './live.ts';
import type { NewValue } from './new.ts';
import { Limits, parse } from './parse.ts';
import type { Layout } from './style.ts';

/**
 * A text edited one edit after another, each planned on the text as the ones before it left it.
 *
 * Each method plans its edit as `Document`'s method of the same name does, on the text as it
 * is now, and makes it. A refused edit leaves the text as it was, and the session may go on: the
 * byte and the line a refusal names are in the text as the edits before it left it. What Node's
 * inspector and its JSON show is how long the text is and whether it changed, never the text: it
 * may hold a value a caller would not see in a log.
 */
export class Session {
    readonly #given: string;
    readonly #original: Uint8Array;
    readonly #live: Live;
    readonly #planner: Planner;
    /** The text as the edits have left it, put together when it is asked for. */
    #text: string | undefined;

    /**
     * A session on `text`, read and edited within `limits`, what is added laid out as `layout`
     * says where the text shows no layout of its own.
     *
     * @throws {JsonError} as {@link parse} where `text` is not JSON within the limits
     */
    constructor(text: string, limits: Limits = new Limits(), layout: Layout = {}) {
        const { source } = parse(text, limits, layout);
        this.#given = text;
        this.#text = text;
        this.#original = source.bytes;
        this.#live = new Live(source);
        this.#planner = new Planner(this.#live);
    }

    /** The text as the edits have left it, put together where one was made since it was last asked for. */
    text(): string {
        this.#text ??= lossy(this.#bytes());
        return this.#text;
    }

    /** The text as it was given. */
    original(): string {
        return this.#given;
    }

    /**
     * Every change the session has made, as the bytes each replaces of the text as it was given:
     * applied to it, they give {@link text}.
     *
     * Bytes no edit touched are in no change, and neither is text an edit added and a later one
     * took out again, nor bytes a later edit wrote back as they were, so the changes are as few and
     * as small as the edits leave them.
     */
    edits(): Edits {
        const edits = new Edits();
        let from = 0;
        let added: Uint8Array[] = [];
        const change = (to: number): void => {
            const text = joined(added);
            if (!same(this.#original.subarray(from, to), text)) {
                edits.replace(from, to, lossy(text));
            }
        };
        for (const span of this.#live.spans()) {
            if (span.source === this.#original) {
                change(span.start);
                added = [];
                from = span.end;
            } else {
                added.push(span.slice());
            }
        }
        change(this.#original.length);
        return edits;
    }

    /** Replaces the value `path` names, as `Document.set` does. */
    set(path: readonly Step[], value: NewValue): void {
        this.#edit(this.#planner.set(path, value));
    }

    /** Sets the value `path` names, adding the keys on the way, as `Document.put` does. */
    put(path: readonly Step[], value: NewValue): void {
        this.#edit(this.#planner.put(path, value));
    }

    /** Adds a member to the object `path` names, as `Document.insert` does. */
    insert(path: readonly Step[], key: string, value: NewValue): void {
        this.#edit(this.#planner.insert(path, key, value));
    }

    /** Adds a member at `index` among those of the object `path` names, as `Document.insertAt` does. */
    insertAt(path: readonly Step[], index: number, key: string, value: NewValue): void {
        this.#edit(this.#planner.insertAt(path, index, key, value));
    }

    /** Takes out the member or element `path` names, as `Document.remove` does. */
    remove(path: readonly Step[]): void {
        this.#edit(this.#planner.remove(path));
    }

    /** Gives the member `path` names the key `key`, as `Document.rename` does. */
    rename(path: readonly Step[], key: string): void {
        this.#edit(this.#planner.rename(path, key));
    }

    /** How long the text is, and whether it changed, and not the text. */
    toJSON(): { readonly bytes: number; readonly changed: boolean } {
        const bytes = this.#bytes();
        return { bytes: bytes.length, changed: !same(bytes, this.#original) };
    }

    #bytes(): Uint8Array {
        return joined(this.#live.spans().map((span) => span.slice()));
    }

    /** Makes the edit that is planned. */
    #edit({ make }: Planned): void {
        make();
        this.#text = undefined;
    }
}

inspectedAs(Session, 'Session', (session) => session.toJSON());
