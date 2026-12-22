import { type Step } from './edit.ts';
import { Edits } from './edits.ts';
import type { NewValue } from './new.ts';
import { Limits } from './parse.ts';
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
export declare class Session {
    #private;
    /**
     * A session on `text`, read and edited within `limits`, what is added laid out as `layout`
     * says where the text shows no layout of its own.
     *
     * @throws {JsonError} as {@link parse} where `text` is not JSON within the limits
     */
    constructor(text: string, limits?: Limits, layout?: Layout);
    /** The text as the edits have left it, put together where one was made since it was last asked for. */
    text(): string;
    /** The text as it was given. */
    original(): string;
    /**
     * Every change the session has made, as the bytes each replaces of the text as it was given:
     * applied to it, they give {@link text}.
     *
     * Bytes no edit touched are in no change, and neither is text an edit added and a later one
     * took out again, nor bytes a later edit wrote back as they were, so the changes are as few and
     * as small as the edits leave them.
     */
    edits(): Edits;
    /** Replaces the value `path` names, as `Document.set` does. */
    set(path: readonly Step[], value: NewValue): void;
    /** Sets the value `path` names, adding the keys on the way, as `Document.put` does. */
    put(path: readonly Step[], value: NewValue): void;
    /** Adds a member to the object `path` names, as `Document.insert` does. */
    insert(path: readonly Step[], key: string, value: NewValue): void;
    /** Adds a member at `index` among those of the object `path` names, as `Document.insertAt` does. */
    insertAt(path: readonly Step[], index: number, key: string, value: NewValue): void;
    /** Takes out the member or element `path` names, as `Document.remove` does. */
    remove(path: readonly Step[]): void;
    /** Gives the member `path` names the key `key`, as `Document.rename` does. */
    rename(path: readonly Step[], key: string): void;
    /** How long the text is, and whether it changed, and not the text. */
    toJSON(): {
        readonly bytes: number;
        readonly changed: boolean;
    };
}
