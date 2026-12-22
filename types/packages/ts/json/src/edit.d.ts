import { Edits } from './edits.ts';
import { type Live } from './live.ts';
import { NewValue } from './new.ts';
/** A step of a path: a member's key, or an element's index. */
export type Step = string | number;
/** An edit: the bytes it replaces of the text it is planned on, and what makes it in that text. */
export interface Planned {
    readonly edits: Edits;
    readonly make: () => void;
}
/** What plans each edit of a text that is edited in place, and makes none until it is asked to. */
export declare class Planner {
    #private;
    constructor(live: Live);
    /** As `Document.set`. */
    set(path: readonly Step[], value: NewValue): Planned;
    /** As `Document.put`. */
    put(path: readonly Step[], value: NewValue): Planned;
    /** As `Document.insert`. */
    insert(path: readonly Step[], key: string, value: NewValue): Planned;
    /** As `Document.insertAt`. */
    insertAt(path: readonly Step[], index: number, key: string, value: NewValue): Planned;
    /** As `Document.remove`. */
    remove(path: readonly Step[]): Planned;
    /** As `Document.rename`. */
    rename(path: readonly Step[], key: string): Planned;
}
