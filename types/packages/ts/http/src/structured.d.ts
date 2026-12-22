/**
 * One bare item: a value without its parameters. A decimal is held in thousandths, so that it is
 * exact; a date is the seconds since 1970 began.
 */
export type Bare = {
    readonly kind: 'integer';
    readonly value: number;
} | {
    readonly kind: 'decimal';
    readonly thousandths: number;
} | {
    readonly kind: 'string';
    readonly value: string;
} | {
    readonly kind: 'token';
    readonly value: string;
} | {
    readonly kind: 'bytes';
    readonly value: Uint8Array;
} | {
    readonly kind: 'boolean';
    readonly value: boolean;
} | {
    readonly kind: 'date';
    readonly value: number;
} | {
    readonly kind: 'display';
    readonly value: string;
};
/** The parameters of an item or an inner list, by their keys in the order each was first written. */
export type Parameters = ReadonlyMap<string, Bare>;
/** An item: a bare item with its parameters. */
export interface Item {
    readonly bare: Bare;
    readonly parameters: Parameters;
}
/** An inner list: items within parentheses, with the list's own parameters. */
export interface InnerList {
    readonly items: readonly Item[];
    readonly parameters: Parameters;
}
/** A member of a dictionary: an item or an inner list. */
export type Member = Item | InnerList;
/** A dictionary's members, by their keys in the order each was first written. */
export type Dictionary = ReadonlyMap<string, Member>;
/**
 * That a field is not written as RFC 9651 writes one. `at` is the byte of its UTF-8 where reading
 * stopped. It never quotes the field: a field may carry a credential.
 */
export declare class StructuredError extends Error {
    readonly name = "StructuredError";
    /** The reason's name, the same in every language. */
    readonly kind = "malformed";
    readonly at: number;
    /** @internal */
    constructor(at: number);
}
/**
 * The field `text` as a dictionary (RFC 9651, section 4.2.2). A key written again replaces the
 * value it had where it first stood. A key alone is the boolean `true`, with the parameters
 * written after it. It throws a {@link StructuredError} where the text is no dictionary.
 */
export declare function dictionary(text: string): Dictionary;
