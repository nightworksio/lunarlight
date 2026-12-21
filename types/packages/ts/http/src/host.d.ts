import { type HostNameFault } from '../../bytes/src/index.ts';
/** The most bytes of a name, its root's dot left out (RFC 1035, section 2.3.4). */
export declare const MOST_BYTES: number;
/** The most bytes of one label (RFC 1035, section 2.3.4). */
export declare const MOST_LABEL_BYTES: number;
export type { HostNameFault };
/** Why a text is no host name: the first fault from the left, and the byte it is at. */
export declare class HostNameError extends Error {
    readonly name = "HostNameError";
    /** The fault's name, the same in every language. */
    readonly kind: HostNameFault;
    /** The byte the fault is at, counted from 0 in the text's UTF-8. */
    readonly at: number;
    /** @internal */
    constructor(kind: HostNameFault, at: number);
}
/**
 * A host name, such as `api.example`, kept as it was written; its case is folded only to compare.
 */
export declare class HostName {
    #private;
    private constructor();
    /**
     * `text`, where it is a host name.
     *
     * @throws {HostNameError} naming the first fault from the left and the byte it is at; a text
     * longer than any name is refused by its length before it is read
     */
    static of(text: string): HostName;
    /** Whether `text` is a host name. */
    static is(text: string): boolean;
    /** The name as it was written, with its root's dot where it has one. */
    toString(): string;
    /** Whether the name is written with the dot of the root after its last label. */
    rooted(): boolean;
    /** The name's labels as written, from the first to the last, the root left out. */
    labels(): string[];
    /** The form the name is compared in: in lower case, without the root's dot. */
    folded(): string;
    /** Whether `other` names the same host: their folded forms are the same. */
    same(other: HostName): boolean;
    /** The special-use name this name is or is under, as `specialUse` answers it. */
    specialUse(): string | undefined;
    /** The customary name of a local network this name is or is under, as `customary` answers it. */
    customary(): string | undefined;
}
/** Whether `label`, the last of a host, is a number as a URL parser reads one. */
export declare const numeric: (label: string) => boolean;
