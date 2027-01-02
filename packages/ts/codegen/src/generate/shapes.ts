// The types of a plan in PHP as the arrays `json_decode` makes of their JSON, as the Rust crate
// writes them: a type of phpstan's for each, all of them in the doc of one interface, `Shapes`, for
// a class to import what it names.
//
// phpstan has no type that holds itself, so where types hold one another in a circle, a later one's
// reference to an earlier one, or to itself, is `mixed`. It tells the shapes of a union apart by
// their tag only where each says every member it has, so a shape is written without the ones the
// schema leaves open.

import { append, lower } from '@nightworksio/lunarlight-shared';

import { type File } from './file.ts';
import { lines as linesOf } from '../writer.ts';
import { documented, head, read, union } from './php.ts';
import { type Fields, type Item, type Plan, type Planned, refers } from './plan.ts';

/** The interface that carries the types, and the stem of its file. */
const SHAPES = 'Shapes';

/** The type of what a value holds that the types were not generated with. */
const UNRECOGNISED = '_Unrecognised';

/** What a number is in the JSON: `json_decode` makes an `int` of `1`. */
const NUMBER = 'float|int';

/**
 * The names, in lower case, no type can have beside those PHP keeps: what phpstan reads as a type of
 * its own, and the interface.
 */
const TAKEN = new Set(['boolean', 'double', 'integer', 'noreturn', 'number', 'scalar', 'shapes']);

/**
 * `name` as the name of one of phpstan's types: with `_` after it where it is one that is taken, as
 * a word PHP reserves has.
 */
export function unreserved(name: string): string {
    return TAKEN.has(lower(name)) ? `${name}_` : name;
}

/** The one file of `plan`, in `namespace`. */
export function shapesFiles(plan: Plan, namespace: string): File[] {
    const said = [
        'The types, each as the array `json_decode` makes of its JSON: `@phpstan-import-type` takes one from here.',
    ];
    const say = (doc: string | undefined, name: string, shape: string): void => {
        if (doc !== undefined) {
            said.push(doc);
        }
        said.push(`@phpstan-type ${name} ${shape}`);
    };
    for (const [at, item] of plan.items.entries()) {
        say(item.doc, item.name, new Shape(item, plan.items.slice(0, at + 1)).text());
    }
    if (
        plan.items.some(
            ({ body, open }) =>
                body.kind === 'unrecognised' || (open === true && body.kind === 'words'),
        )
    ) {
        say(
            'A string these types were not generated with. No value is this one: it stands for any that no type\n' +
                'names, so that a comparison with one that is named leaves it out.',
            UNRECOGNISED,
            "'_unrecognised'",
        );
    }
    const writer = head(namespace);
    writer.doc(said.join('\n\n'));
    writer.line(`interface ${SHAPES}`);
    writer.open('{');
    writer.close('}');
    return [{ path: `${SHAPES}.php`, text: writer.text }];
}

/** An item written as a type of phpstan's, among the items `before` it and itself. */
class Shape {
    readonly #item: Item;
    readonly #before: readonly Item[];

    constructor(item: Item, before: readonly Item[]) {
        this.#item = item;
        this.#before = before;
    }

    /** What the item is. */
    text(): string {
        const { body, open } = this.#item;
        switch (body.kind) {
            case 'struct':
                return this.#fields([], body.fields);
            case 'variant':
                return this.#fields([`${key(body.tag)}: ${documented(body.value)},`], body.fields);
            case 'tagged': {
                const variants = body.variants.map((choice) => choice.item);
                const other = body.other === undefined ? [] : [body.other];
                return union([...variants, ...other].flatMap((item) => this.#named(item)));
            }
            case 'untagged':
                return union(body.options.flatMap((option) => this.#parts(option)));
            case 'words': {
                const words = body.words.map((word) => documented(word.value));
                return union(open === true ? [...words, UNRECOGNISED] : words);
            }
            case 'alias':
                return union(this.#parts(body.type));
            case 'unrecognised': {
                const rest = '...<string, mixed>,';
                if (body.tag !== undefined) {
                    return array([`${key(body.tag)}: ${UNRECOGNISED},`, rest]);
                }
                const known = body.known.map((name) => `${key(name)}?: never,`);
                return `${UNRECOGNISED}|${array([...known, rest])}`;
            }
        }
    }

    /** The array of `fields`, each of `lines` before them. */
    #fields(lines: readonly string[], { fields, rest }: Fields): string {
        const all = [...lines];
        for (const field of fields) {
            if (field.doc !== undefined) {
                append(
                    all,
                    linesOf(field.doc).map((line) => `// ${line}`),
                );
            }
            const optional = field.required ? '' : '?';
            all.push(`${key(field.json)}${optional}: ${union(this.#parts(field.type))},`);
        }
        if (rest.kind === 'typed') {
            all.push(`...<string, ${union(this.#parts(rest.type))}>,`);
        }
        return array(all);
    }

    /** The types `type` is, of a union. */
    #parts(type: Planned): string[] {
        return read(type, NUMBER, (item) => this.#named(item));
    }

    /**
     * What this item refers to `item` as: its name, or `mixed` where it is this item or an earlier
     * one that refers back to it.
     */
    #named(item: Item): string[] {
        const back = this.#before.includes(item) && this.#reached(item);
        return [back ? 'mixed' : item.name];
    }

    /** Whether what `from` is refers to this item, through any others. */
    #reached(from: Item): boolean {
        const reached = new Set<Item>([from]);
        // A set is walked in the order it is added to, so each item reached is walked too.
        for (const item of reached) {
            const next: Item[] = [];
            refers(item.body, next);
            for (const found of next) {
                reached.add(found);
            }
        }
        return reached.has(this.#item);
    }
}

/** The shape of an array of `lines`, each on a line of its own. */
function array(lines: readonly string[]): string {
    return lines.length === 0 ? 'array{}' : `array{\n    ${lines.join('\n    ')}\n}`;
}

/**
 * `name` as the key of a shape: as it is where phpstan reads a name, or a whole number, which PHP
 * makes a key's string of digits, and otherwise as a string.
 */
function key(name: string): string {
    return /^[A-Za-z_]\w*$/u.test(name) || whole(name) ? name : documented(name);
}

/** Whether PHP keeps the key `name` as an integer: one of 64 bits, written as PHP writes it. */
function whole(name: string): boolean {
    return /^-?\d{1,19}$/u.test(name) && String(BigInt.asIntN(64, BigInt(name))) === name;
}
