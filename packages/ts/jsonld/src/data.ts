// Each block read as JSON, and the things the blocks describe, as the Rust crate reads them.

import { thrownAs } from '@nightworksio/lunarlight-shared';
import {
    type Document,
    JsonError,
    type Node as JsonNode,
    parse,
} from '@nightworksio/lunarlight-json';
import { inspectedAs } from '@nightworksio/lunarlight-secret';

import type { Options } from './options.ts';
import type { Page } from './page.ts';

/** The member whose array of nodes stands for the block's own value. */
const GRAPH = '@graph';

/** The member that says how the block's terms expand, which describes nothing. */
const CONTEXT = '@context';

/** The member that names a node's types. */
const TYPE = '@type';

/**
 * The children of `value`, which is `depth` deep, that a walk for nodes to `most` deep goes on to,
 * each with how deep it is: an array's at its own depth, as are the nodes of `@graph`, and any other
 * member's a step deeper. What `@context` holds is no node, and a member a later one of its key
 * hides is passed over. A value that is neither an object nor an array has no children, and an
 * array's have no key.
 */
function below(value: JsonNode, depth: number, most: number): [JsonNode, number][] {
    const children: [JsonNode, number][] = [];
    for (const child of value.children) {
        const key = child.key?.name;
        if (child.shadowed || key === CONTEXT) {
            continue;
        }
        const deep = key !== undefined && key !== GRAPH ? depth + 1 : depth;
        if (deep <= most) {
            children.push([child, deep]);
        }
    }
    return children;
}

/** A thing a block describes: an object of its JSON, the block it is in and how deep. */
export class Node {
    /** The index of its block among the page's blocks. */
    readonly block: number;
    /**
     * How many members below its block's own value it is, arrays and `@graph` not counted: 0 for
     * what a block states at its top.
     */
    readonly depth: number;
    /** Its object, as `json` reads it: where it is in its block's text, its path, its members. */
    readonly json: JsonNode;
    readonly #options: Options;

    /** @internal */
    constructor(block: number, depth: number, json: JsonNode, options: Options) {
        this.block = block;
        this.depth = depth;
        this.json = json;
        this.#options = options;
    }

    /**
     * The types its `@type` names, in order: the string it is, or each string of the array it is,
     * the last `@type` where it is written twice. A type named by a full IRI in one of the options'
     * vocabularies is its name. Anything else `@type` holds names none.
     */
    types(): readonly string[] {
        const written = this.json.children.findLast((member) => member.key?.name === TYPE);
        const listed = written?.kind === 'array' ? written.children : [written];
        const names: string[] = [];
        for (const item of listed) {
            if (typeof item?.said === 'string' && item.kind === 'string') {
                names.push(this.#options.term(item.said));
            }
        }
        return names;
    }

    /**
     * Whether it is of the type `name`, written as its name or as its full IRI in one of the
     * options' vocabularies: `Recipe` and `https://schema.org/Recipe` are each a recipe. Case
     * counts, as it does in JSON-LD.
     */
    is(name: string): boolean {
        const wanted = this.#options.term(name);
        return this.types().includes(wanted);
    }

    /** Its block, its depth and where it is, and not what it says. */
    toJSON(): {
        readonly block: number;
        readonly depth: number;
        readonly span: readonly [number, number];
    } {
        return { block: this.block, depth: this.depth, span: this.json.span };
    }
}

inspectedAs(Node, 'Node', (one) => one.toJSON());

/** A page's blocks read as JSON. */
export class Data {
    readonly #read: readonly (Document | JsonError)[];
    readonly #options: Options;

    /** @internal */
    constructor(page: Page) {
        const limits = page.options.readWithin().jsonLimits();
        this.#read = page.blocks.map((block) => {
            try {
                return parse(block.text, limits);
            } catch (error) {
                // Reading a text throws nothing but why it is no JSON.
                return thrownAs(error, JsonError);
            }
        });
        this.#options = page.options;
    }

    /** The block at `index` read as JSON, or nothing where it is not JSON, or there is none. */
    document(index: number): Document | undefined {
        const read = this.#read[index];
        return read instanceof JsonError ? undefined : read;
    }

    /**
     * Each block that is not JSON, or is past the limits, by its index among the page's blocks,
     * with why it is refused: where in its text, by `json`'s kinds.
     */
    skipped(): readonly (readonly [number, JsonError])[] {
        const skipped: (readonly [number, JsonError])[] = [];
        this.#read.forEach((read, index) => {
            if (read instanceof JsonError) {
                skipped.push([index, read]);
            }
        });
        return skipped;
    }

    /**
     * The things the blocks describe, in the order they are written: every object reached from a
     * block's own value through arrays and `@graph`, at the same depth, and through any other
     * member's value, a step deeper, to the options' depth. What `@context` holds is no node, and a
     * member a later one of its key hides is passed over.
     */
    nodes(): readonly Node[] {
        const nodes: Node[] = [];
        const most = this.#options.readWithin().mostDepth();
        this.#read.forEach((read, block) => {
            if (read instanceof JsonError) {
                return;
            }
            const waiting: [JsonNode, number][] = [[read.root(), 0]];
            for (let next = waiting.pop(); next !== undefined; next = waiting.pop()) {
                const [value, depth] = next;
                if (value.kind === 'object') {
                    nodes.push(new Node(block, depth, value, this.#options));
                }
                // The children wait in reverse, so the first is taken first and the order is the
                // order they are written in. One at a time, as an object may have more members
                // than a call takes arguments.
                for (const child of below(value, depth, most).toReversed()) {
                    waiting.push(child);
                }
            }
        });
        return nodes;
    }

    /** How many blocks there are and which are skipped, and not what they say. */
    toJSON(): {
        readonly blocks: number;
        readonly skipped: readonly (readonly [number, string, number])[];
    } {
        return {
            blocks: this.#read.length,
            skipped: this.skipped().map(([index, error]) => [index, error.kind, error.at] as const),
        };
    }
}

inspectedAs(Data, 'Data', (one) => one.toJSON());
