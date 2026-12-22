/**
 * Why a document cannot be read, and where: each reader words it as its package's refusal, so this
 * one is never seen outside them.
 */
export declare class Refusal extends Error {
    readonly name = "Refusal";
    readonly kind: 'doctype' | 'entity' | 'too_deep' | 'no_root' | 'malformed';
    /** The unit of the text where what is refused starts. */
    readonly at: number;
    constructor(kind: Refusal['kind'], at: number);
}
export interface Attribute {
    readonly local: string;
    readonly value: string;
}
/** A run of text or a CDATA section, as it says, and where it starts. */
export interface Text {
    readonly said: string;
    readonly start: number;
}
export interface Element {
    readonly local: string;
    readonly attributes: readonly Attribute[];
    /** Where its start tag starts. */
    readonly start: number;
    readonly content: (Element | Text)[];
}
export type Event = {
    readonly start: Element;
} | {
    readonly end: true;
} | {
    readonly text: Text;
} | {
    readonly eof: true;
} | {
    readonly other: true;
};
/**
 * What each of the five entities XML names stands for, and HTML names too: the one table of them,
 * which a reader asks by `get`, so that no name an object inherits, `constructor` or `toString`,
 * reads as an entity.
 */
export declare const ENTITIES: ReadonlyMap<string, string>;
export declare class Reader {
    #private;
    readonly text: string;
    readonly depth: number;
    constructor(text: string, depth: number);
    /** The next event of the document. */
    read(): Event;
    /** `element`, which was just read, with everything in it, read to its end. */
    complete(element: Element): Element;
}
/** The first element in `element` of the name `name`. */
export declare function child(element: Element, name: string): Element | undefined;
/** The elements in `element` of the name `name`, in order. */
export declare function children(element: Element, name: string): Element[];
/** The element `path` leads to, taking the first child of each name. */
export declare function path(element: Element, names: readonly string[]): Element | undefined;
/** The text `element` holds itself, with its CDATA, and without that of the elements in it. */
export declare function ownText(element: Element): string;
