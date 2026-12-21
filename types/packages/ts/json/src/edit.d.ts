import type { Source } from './document.ts';
import { Edits } from './edits.ts';
import { NewValue } from './new.ts';
import { Style } from './style.ts';
/** A step of a path: a member's key, or an element's index. */
export type Step = string | number;
/** What an edit is planned on: a document's source, and the style read from it. */
export declare class Planner {
    #private;
    constructor(source: Source, style: Style);
    /** As `Document.set`. */
    set(path: readonly Step[], value: NewValue): Edits;
    /** As `Document.put`. */
    put(path: readonly Step[], value: NewValue): Edits;
    /** As `Document.insert`. */
    insert(path: readonly Step[], key: string, value: NewValue): Edits;
    /** As `Document.insertAt`. */
    insertAt(path: readonly Step[], index: number, key: string, value: NewValue): Edits;
    /** As `Document.remove`. */
    remove(path: readonly Step[]): Edits;
    /** As `Document.rename`. */
    rename(path: readonly Step[], key: string): Edits;
}
