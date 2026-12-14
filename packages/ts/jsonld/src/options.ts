// What a page is read within, and which vocabularies name a type by a full IRI.

import { Limits } from './limits.ts';

/**
 * The vocabularies a type is named in by a full IRI by default: schema.org's, which the data a
 * page holds for search engines is written in, at both of the addresses its own documents give it.
 */
export const VOCABULARIES: readonly string[] = ['https://schema.org/', 'http://schema.org/'];

/**
 * How a page is read: the {@link Limits} it is read within, and the vocabularies whose full IRIs
 * name a type by its name. Each method that sets one answers new options.
 */
export class Options {
    // Set once, by the constructor or by `#with` on the options it makes.
    #limits: Limits;
    #vocabularies: readonly string[];

    /** The package's own {@link Limits} and {@link VOCABULARIES}. */
    constructor() {
        this.#limits = new Limits();
        this.#vocabularies = VOCABULARIES;
    }

    /** With `limits` in place of the package's own. */
    limits(limits: Limits): Options {
        return this.#with({ limits });
    }

    /**
     * A type named by an IRI that one of `iris` begins, followed by a name, is that name: with
     * `https://schema.org/`, `https://schema.org/Recipe` is `Recipe`. They are tried in order, and
     * none at all leaves every IRI as it is written.
     */
    vocabularies(iris: Iterable<string>): Options {
        return this.#with({ vocabularies: [...iris] });
    }

    /** The limits a page is read within. */
    readWithin(): Limits {
        return this.#limits;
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
        readonly limits?: Limits;
        readonly vocabularies?: readonly string[];
    }): Options {
        const options = new Options();
        options.#limits = changed.limits ?? this.#limits;
        options.#vocabularies = changed.vocabularies ?? this.#vocabularies;
        return options;
    }
}
