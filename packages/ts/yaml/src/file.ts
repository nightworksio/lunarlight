// A YAML file, edited a value at a time with every other byte as it was, as the Rust crate's `Yaml`
// edits one.

import { stepIndex, wellFormed } from '@nightworksio/lunarlight-shared';

import { type Document, type Node, Sequence } from './document.ts';
import { type Adds, edited, refusal } from './edit.ts';
import { YamlError } from './error.ts';
import { addedItem, removedItem } from './items.ts';
import { Options, read } from './read.ts';
import type { Tree } from './tree.ts';

/**
 * The steps of `path` as a text's UTF-8 holds them: half a character, which a string of JavaScript
 * may hold and no UTF-8 can, as U+FFFD.
 */
function sound(path: readonly string[]): string[] {
    return path.map((step) => wellFormed(step));
}

/**
 * A YAML file: its text, and the document it holds, edited one edit after another, each made on the
 * file as the ones before it left it.
 *
 * The file is read once, and the document is kept between edits, so an edit reads only the text it
 * writes, once, to hold it to the bounds and to the old one: an edit that would change any other
 * value is refused as `layout`. A refused edit leaves the file as it was.
 *
 * A path is a list of steps. A step names a key of a mapping, or, where the value is a sequence,
 * the item at an index written in decimal digits, from 0, without a leading zero. The empty path
 * names the document's own value.
 *
 * {@link Yaml.set} writes over a scalar the file has, {@link Yaml.put} does so with the keys on the
 * way that a block mapping does not have added, and {@link Yaml.putAt} adds them before a member it
 * names. {@link Yaml.push} and {@link Yaml.insertAt} add an item to a sequence, and
 * {@link Yaml.removeAt} takes one out. Each writes a scalar, or a {@link Tree} of them.
 *
 * A string of JavaScript may hold half a character, which no UTF-8 can: in a step or a text to
 * write it is U+FFFD, the character the file's UTF-8 holds in its place, as it is in a file read.
 */
export class Yaml {
    readonly #original: string;
    #text: string;
    /** None for a text that holds no document, which only a key put gives one. */
    #document: Document | undefined;
    readonly #options: Options;

    private constructor(text: string, document: Document | undefined, options: Options) {
        this.#original = text;
        this.#text = text;
        this.#document = document;
        this.#options = options;
    }

    /**
     * The YAML file `text`, read within `options` as {@link read} reads it, and edited within them.
     * A text that holds no document, such as one of comments alone, is taken: a key
     * {@link Yaml.put} into it makes its document, and every other edit refuses it as `empty`.
     *
     * @throws {YamlError} whatever {@link read} refuses the text for, but `empty`
     */
    static read(text: string, options: Options = new Options()): Yaml {
        let document: Document | undefined;
        try {
            document = read(text, options);
        } catch (error) {
            if (!(error instanceof YamlError && error.kind === 'empty')) {
                throw error;
            }
        }
        return new Yaml(text, document, options);
    }

    /** The file as it is: as it was read, with every change made since. */
    get text(): string {
        return this.#text;
    }

    /** The file as it was read, before any change. */
    get original(): string {
        return this.#original;
    }

    /** The document the file holds as it is, and none for a file that holds none. */
    get document(): Document | undefined {
        return this.#document;
    }

    /**
     * The value at `path`, through aliases as through any value, and none where the path names
     * nothing or the file holds no document.
     */
    get(path: readonly string[]): Node | undefined {
        let node = this.#document?.root();
        for (const step of sound(path)) {
            if (node === undefined) {
                return undefined;
            }
            if (node.value() instanceof Sequence) {
                const index = stepIndex(step);
                node = index === undefined ? undefined : node.item(index);
            } else {
                node = node.get(step);
            }
        }
        return node;
    }

    /**
     * Writes the scalar `path` names as `value`, in the style the old one was written in where that
     * style holds it, and leaves a value that already says what `value` does as it is.
     *
     * Text keeps the style of the value it replaces where that style holds it, and is quoted
     * wherever a reader that the options' `Quoting` names would take it for anything else. A text
     * written over a block, after `|` or `>`, is a block of the same mark where one can hold it
     * there: its lines at the column the old ones stood at, the comment after its mark kept, and the
     * chomping indicator the one that says how the text ends. A folded block, after `>`, joins its
     * lines with spaces, so each line of the text is one line of it, with an empty line more where it
     * would join two. Where no block can hold the text, it is written as a text over any other
     * scalar is, in double quotes where it holds a line end.
     *
     * A sequence or a mapping is written over it as a block, below its key or after its `-`, or in
     * brackets where the scalar stands in some. A comment beside the scalar stays where it is.
     *
     * @throws {YamlError} `empty` for a file that holds no document; `no_path` where a key or an
     * index on the path is not there, `mismatch` where the path steps into a scalar or names an item
     * by what is no index, `not_scalar` where it names a sequence or a mapping, and `shared` where it
     * reaches its value through an alias or an anchor; at the old value too, `long_key` where a key
     * of `value` would be written in more than 1024 characters, and `tag` where a {@link Tagged} in
     * it has a tag that is none, or the options take no tags; the bounds over the text that would be
     * written, and `duplicate_key` for a mapping with a key twice; and `layout` at the old value where
     * that text says anything else but the new value
     */
    set(path: readonly string[], value: Tree): void {
        this.#held();
        this.#made(edited(this.#text, true, sound(path), value, this.#options, 'nothing'));
    }

    /**
     * Writes the scalar `path` names as `value`, as {@link Yaml.set} writes it, and adds the keys on
     * the way that a block mapping does not have, each in a line of its own after the mapping's last
     * member, at the column of its keys and with the text's own line end. A file that holds no
     * document is an empty mapping, and so is a null the path steps into, as the value of `a:` is
     * where nothing is written after it.
     *
     * @throws {YamlError} as {@link Yaml.set}, but for a key that is not there, and for a file that
     * holds no document, which is refused only for the empty path; `flow` where the key would be
     * added to a flow mapping, `no_path` where an index is not there, and `too_deep` where the path
     * has more steps than the depth of the options, and `long_key` where a key added would be
     * written in more than 1024 characters, its quotes among them, which a reader takes for no key
     * on its line, before anything is written, at the end of the mapping the keys would be added
     * to; and `layout` there where the text that would be written says anything else but the keys
     * added
     */
    put(path: readonly string[], value: Tree): void {
        this.#added(path, value, 'last');
    }

    /**
     * Writes `value` at `path` as {@link Yaml.put} does, but for where the first key it adds goes:
     * before the member at `index`, from 0, of the block mapping that lacks it, and above the
     * comments right above that member. The number of its members is the place {@link Yaml.put}
     * writes at. A key that is there is set where it stands, whatever `index` is.
     *
     * @throws {YamlError} as {@link Yaml.put}, and `no_path` where `index` is no place of the mapping
     */
    putAt(path: readonly string[], index: number, value: Tree): void {
        this.#added(path, value, index);
    }

    /** Writes `value` at `path`, with the keys on the way added as `adds` says. */
    #added(path: readonly string[], value: Tree, adds: Adds): void {
        const held = this.#document !== undefined;
        if (path.length === 0) {
            this.#held();
        }
        this.#made(edited(this.#text, held, sound(path), value, this.#options, adds));
    }

    /**
     * Adds `value` as an item after the last of the sequence at `path`: a line of its own at the
     * column of the others, or in the brackets they stand in. A null there, as the value of `hosts:`
     * is where nothing is written after it, is made a sequence of the one item.
     *
     * @throws {YamlError} `empty` for a file that holds no document; `no_path` where a key or an
     * index on the path is not there, `mismatch` where the path steps into a scalar, names an item by
     * what is no index or names what is no sequence and no null, `shared` where it reaches the
     * sequence through an alias or an anchor, `long_key` and `tag` as {@link Yaml.set} says, and
     * `layout` where the item cannot be written there with every other value as it is; and the bounds
     * over the text that would be written
     */
    push(path: readonly string[], value: Tree): void {
        this.#held();
        this.#made(addedItem(this.#text, sound(path), undefined, value, this.#options));
    }

    /**
     * Adds `value` to the sequence at `path` as its item at `index`, from 0, before the one that has
     * it. The number of its items is the index after its last.
     *
     * @throws {YamlError} as {@link Yaml.push}, and `no_path` where `index` is none of those
     */
    insertAt(path: readonly string[], index: number, value: Tree): void {
        this.#held();
        this.#made(addedItem(this.#text, sound(path), index, value, this.#options));
    }

    /**
     * Takes out the item at `index`, from 0, of the sequence at `path`, whatever the item is.
     *
     * It takes its own lines, and a comment at the end of the last of them. Every other comment and
     * every blank line stays, and `[]` is left of a block sequence whose last item goes.
     *
     * @throws {YamlError} as {@link Yaml.push}, `no_path` where the sequence has no such item, and
     * `shared` where the item holds an anchor, which an alias elsewhere may name
     */
    removeAt(path: readonly string[], index: number): void {
        this.#held();
        this.#made(removedItem(this.#text, sound(path), index, this.#options));
    }

    /**
     * Refuses an edit of a file that holds no document.
     *
     * @throws {YamlError} `empty` at the end of the text, for a file that holds none
     */
    #held(): void {
        if (this.#document === undefined) {
            const chars = Array.from(this.#text);
            throw refusal('empty', chars, chars.length);
        }
    }

    /** Takes the text an edit wrote, and the document it reads as. */
    #made([text, document]: [string, Document]): void {
        this.#text = text;
        this.#document = document;
    }
}
