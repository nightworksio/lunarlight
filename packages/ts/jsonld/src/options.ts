// How deep a page is read, how far its data is walked, and which vocabularies name a type by a
// full IRI.

import { counted } from '@nightworksio/lunarlight-bytes';
import { Limits } from '@nightworksio/lunarlight-json';

/**
 * How deep the elements of a page are read by default: 512. A page built by a tool nests a few
 * dozen elements, and one whose tags a template left open a few hundred; reading costs time in the
 * text times this, so a page nested deeper on purpose stops there.
 */
export const HTML_DEPTH = 512;

/**
 * How many members deep a node is taken by default: 6. A page names the thing it is about at the
 * top of a block or of its `@graph`, and the parts of that thing a step or two below it, as a
 * recipe under a web page's `mainEntity` and its rating under the recipe; past a few steps an
 * object is a detail of a detail.
 */
export const DEPTH = 6;

/**
 * The vocabularies a type is named in by a full IRI by default: schema.org's, which the data a
 * page holds for search engines is written in, at both of the addresses its own documents give it.
 */
export const VOCABULARIES: readonly string[] = ['https://schema.org/', 'http://schema.org/'];

/**
 * How a page is read: how deep its elements, how far into each block a node is taken, the limits
 * each block's JSON is read within, and the vocabularies whose full IRIs name a type by its name.
 * Each method that sets one answers new options.
 */
export class Options {
    // Set once, by the constructor or by `#with` on the options it makes.
    #htmlDepth: number;
    #depth: number;
    #json: Limits;
    #vocabularies: readonly string[];

    /**
     * {@link HTML_DEPTH}, {@link DEPTH}, `json`'s own limits, a megabyte and 128 deep for each
     * block, and {@link VOCABULARIES}.
     */
    constructor() {
        this.#htmlDepth = HTML_DEPTH;
        this.#depth = DEPTH;
        this.#json = new Limits();
        this.#vocabularies = VOCABULARIES;
    }

    /**
     * The elements of the page are read at most `depth` deep. A page nested deeper stops being
     * read at the element past it, and keeps every block before it.
     *
     * @throws {RangeError} where `depth` is not a whole number, or is negative
     */
    htmlDepth(depth: number): Options {
        return this.#with({ htmlDepth: counted(depth, 'a depth') });
    }

    /**
     * A node is taken at most `depth` members below a block's own value: 0 takes only what a block
     * states at its top, its arrays and its `@graph` flattened.
     *
     * @throws {RangeError} where `depth` is not a whole number, or is negative
     */
    depth(depth: number): Options {
        return this.#with({ depth: counted(depth, 'a depth') });
    }

    /** Each block is read as JSON within `limits`, and one past them is skipped. */
    json(limits: Limits): Options {
        return this.#with({ json: limits });
    }

    /**
     * A type named by an IRI that one of `iris` begins, followed by a name, is that name: with
     * `https://schema.org/`, `https://schema.org/Recipe` is `Recipe`. They are tried in order, and
     * none at all leaves every IRI as it is written.
     */
    vocabularies(iris: Iterable<string>): Options {
        return this.#with({ vocabularies: [...iris] });
    }

    /** How deep the elements of a page are read. */
    mostHtmlDepth(): number {
        return this.#htmlDepth;
    }

    /** How many members below a block's own value a node is taken. */
    mostDepth(): number {
        return this.#depth;
    }

    /** The limits each block's JSON is read within. */
    jsonLimits(): Limits {
        return this.#json;
    }

    /** The vocabularies whose IRIs name a type by its name, in the order they are tried. */
    vocabularyIris(): readonly string[] {
        return this.#vocabularies;
    }

    /**
     * The name a type written `written` stands for: what follows the first vocabulary that begins
     * it, where something does, and otherwise itself. A node's `types()` names each type so, and
     * its `is()` the name it is asked, so a caller that keeps a node's types matches a name as they
     * do.
     */
    term(written: string): string {
        for (const iri of this.#vocabularies) {
            if (written.startsWith(iri) && written.length > iri.length) {
                return written.slice(iri.length);
            }
        }
        return written;
    }

    /** These options with `changed` set. */
    #with(changed: {
        readonly htmlDepth?: number;
        readonly depth?: number;
        readonly json?: Limits;
        readonly vocabularies?: readonly string[];
    }): Options {
        const options = new Options();
        options.#htmlDepth = changed.htmlDepth ?? this.#htmlDepth;
        options.#depth = changed.depth ?? this.#depth;
        options.#json = changed.json ?? this.#json;
        options.#vocabularies = changed.vocabularies ?? this.#vocabularies;
        return options;
    }
}
