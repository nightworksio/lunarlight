// A translated message that was read, its arguments and what is wrong with it.
import { utf8 } from '@nightworksio/lunarlight-shared';
import { Tag } from '@nightworksio/lunarlight-locale';

import { MOST_DEPTH } from './bounds.ts';
import { type Finding, check, compare } from './checker.ts';
import { Unreadable } from './error.ts';
import { type Argument, needs } from './needs.ts';
import { type Tree, MOST_BYTES, parseTree } from './tree.ts';

let reach: (message: Message) => Tree;

/** The message as the engine reads it. */
export function treeOf(message: Message): Tree {
    return reach(message);
}

/** How a message is written: ICU's MessageFormat 1, or Unicode's MessageFormat 2. */
export type Syntax = 'mf1' | 'mf2';

/**
 * A translated message that was read, in ICU's MessageFormat 1 (`mf1`) or Unicode's MessageFormat
 * 2 (`mf2`), and has nothing wrong with it.
 *
 * A place is the first byte of the message in UTF-8, and the one after the last.
 */
export class Message {
    /** The longest message that is read, in bytes. */
    static readonly MOST_BYTES: number = MOST_BYTES;
    /** How many messages within each other are read. */
    static readonly MOST_DEPTH: number = MOST_DEPTH;

    readonly #syntax: Syntax;
    readonly #tree: Tree;

    static {
        reach = (message) => message.#tree;
    }

    private constructor(syntax: Syntax, tree: Tree) {
        this.#syntax = syntax;
        this.#tree = tree;
    }

    /**
     * The message `text` writes, in `syntax`.
     *
     * @throws {@link Unreadable} with every error, in the order they are written, where it has one
     * @throws RangeError for another syntax
     */
    static parse(text: string, syntax: Syntax = 'mf2'): Message {
        // A caller in JavaScript may give any text.
        const asked: string = syntax;
        if (asked !== 'mf1' && asked !== 'mf2') {
            throw new RangeError(`${asked} is no syntax; it is mf1 or mf2`);
        }
        const tree = parseTree(utf8(text), syntax === 'mf2');
        if (Array.isArray(tree)) {
            throw new Unreadable(tree);
        }
        return new Message(syntax, tree);
    }

    /** How it is written. */
    get syntax(): Syntax {
        return this.#syntax;
    }

    /**
     * Its arguments, in the order of their names: the kinds of value it takes each for (`text`,
     * `number` and `date_time`), and the first place it needs it.
     */
    arguments(): Argument[] {
        return needs(this.#tree);
    }

    /**
     * What someone should look at in it, written for `locale`: a plural category the language has
     * and there is no variant for (`missing_category`), one it does not have (`unused_category`), a
     * key of a number that is neither a number nor a category (`bad_variant_key`), and markup, or a
     * tag in its text, that is not paired (`unpaired_markup`). Each with the name it is about and
     * its place.
     *
     * @throws TagError where `locale` is no language tag
     */
    check(locale: string): Finding[] {
        return check(this.#tree, Tag.parse(locale));
    }

    /**
     * What someone should look at in it, as a translation of `source`: an argument the source needs
     * and it does not (`missing_argument`), one it needs and the source does not
     * (`unknown_argument`), one it takes for something else (`other_argument_kind`), and the same of
     * markup (`missing_markup`, `unknown_markup`). Each with the name it is about and its place.
     */
    compare(source: Message): Finding[] {
        return compare(this.#tree, treeOf(source));
    }
}
