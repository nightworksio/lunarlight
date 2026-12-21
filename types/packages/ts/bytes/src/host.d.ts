/** The most bytes of a name, its root's dot left out (RFC 1035, section 2.3.4). */
export declare const MOST_HOST_BYTES = 253;
/** The most bytes of one label (RFC 1035, section 2.3.4). */
export declare const MOST_HOST_LABEL_BYTES = 63;
/** What is wrong with a text that is no host name, by its name in every language. */
export type HostNameFault = 'empty' | 'too_long' | 'empty_label' | 'label_too_long' | 'character' | 'hyphen' | 'numeric';
/**
 * What a name may hold beside the grammar: the dot of the root after its last label, which a
 * resolver reads and which does not count towards the length; and `*` as its first label where
 * another follows, which a certificate is made out to (RFC 6125, section 6.4.3).
 */
export interface HostRules {
    readonly rooted?: boolean;
    readonly wildcard?: boolean;
}
/**
 * The first fault from the left of `text` as a host name by the grammar and `rules`, and the byte
 * it is at; nothing where it is one. A text longer than any name is refused by its length before
 * it is read.
 */
export declare function hostNameFault(text: string, rules?: HostRules): readonly [HostNameFault, number] | undefined;
/** Whether `text` is a host name by the grammar alone: no dot of the root, and no wildcard. */
export declare function isHostName(text: string): boolean;
/** Whether `label`, the last of a host, is a number as a URL parser reads one. */
export declare function isNumberLabel(label: string): boolean;
