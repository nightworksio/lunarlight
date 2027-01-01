// Which types of a plan are open, hold a value the schema does not say yet, as the Rust crate
// finds them.
//
// A closed set of strings and a tagged union each say which value they hold, so one they were not
// generated with is told apart from every one they were. So is an untagged union whose every option
// has a key of its own, a string of a closed set or the one member of an object.
//
// Any other untagged union is read by the first of its options that takes a value, so what one of
// them holds stays closed where another could be meant: opened, it would take what the other is
// for. Options no JSON value could be two of are told apart without that.

import { type Item, names, type Planned, refers } from './plan.ts';

/** The items of `items` that are open where the generator is asked for open types. */
export function opened(items: readonly Item[]): Set<Item> {
    const open = new Set(items.filter((item) => opens(item)));
    const closed = new Set<Item>();
    for (const { body } of items) {
        if (body.kind === 'untagged') {
            closedBy(body.options, closed);
        }
    }
    for (const item of closed) {
        open.delete(item);
    }
    return open;
}

/** Adds to `closed` each item an untagged union of `options` keeps from being open. */
function closedBy(options: readonly Planned[], closed: Set<Item>): void {
    if (keys(options) !== undefined) {
        // The union holds the string none of its sets do.
        for (const option of options) {
            const item = aliased(option);
            if (item?.body.kind === 'words') {
                closed.add(item);
            }
        }
        return;
    }
    const every = options.map((option) => ({ option, own: kinds(option) }));
    for (const one of every) {
        if (every.some((other) => other !== one && (other.own & one.own) !== 0)) {
            const named: Item[] = [];
            names(one.option, named);
            close(named, closed);
        }
    }
}

/**
 * Whether `item` says which value it holds, so that any other is told apart: an untagged union only
 * where its options are told apart by their keys. An alias is opened as what it names is, and
 * nothing reads it of the alias itself.
 */
function opens({ body }: Item): boolean {
    return body.kind !== 'untagged' || keys(body.options) !== undefined;
}

/** Adds `items` and every item they reach to `closed`. */
function close(items: Item[], closed: Set<Item>): void {
    const next = items;
    for (let item = next.pop(); item !== undefined; item = next.pop()) {
        if (!closed.has(item)) {
            closed.add(item);
            refers(item.body, next);
        }
    }
}

/**
 * The keys of each of `options`, where each has its own: the strings of a closed set, or the name
 * of an object's one member, which is always there. None where an option is anything else, or two
 * have a key in common.
 */
export function keys(options: readonly Planned[]): string[][] | undefined {
    const seen = new Set<string>();
    const every: string[][] = [];
    for (const option of options) {
        const own = keysOf(option);
        if (own === undefined || own.some((key) => seen.has(key))) {
            return undefined;
        }
        for (const key of own) {
            seen.add(key);
        }
        every.push(own);
    }
    return every;
}

function keysOf(option: Planned): string[] | undefined {
    const body = aliased(option)?.body;
    if (body?.kind === 'words') {
        return body.words.map((word) => word.value);
    }
    if (body?.kind !== 'struct' || body.fields.rest.kind === 'typed') {
        return undefined;
    }
    const [field, ...others] = body.fields.fields;
    return field?.required === true && others.length === 0 ? [field.json] : undefined;
}

/**
 * The item `planned` names, itself or through aliases, where it names one. A model holds no alias
 * that names itself through aliases alone, so every chain of them ends.
 */
function aliased(planned: Planned): Item | undefined {
    if (planned.kind === 'secret') {
        return aliased(planned.inner);
    }
    if (planned.kind !== 'item') {
        return undefined;
    }
    const { item } = planned;
    return item.body.kind === 'alias' ? aliased(item.body.type) : item;
}

const BOOLEAN = 1;
const NUMBER = 2;
const STRING = 4;
const ARRAY = 8;
const OBJECT = 16;
const EVERY = 31;

/**
 * The kinds of JSON value `planned` may be, each a bit. `null` is none of them, since it is `null`
 * whichever option it is read as. A model holds no union that is one of its own options, so every
 * chain of them ends too.
 */
export function kinds(planned: Planned): number {
    switch (planned.kind) {
        case 'any':
        case 'constants':
            return EVERY;
        case 'null':
            return 0;
        case 'boolean':
            return BOOLEAN;
        case 'integer':
        case 'number':
            return NUMBER;
        case 'string':
            return STRING;
        case 'list':
        case 'tuple':
            return ARRAY;
        case 'map':
            return OBJECT;
        case 'nullable':
        case 'secret':
            return kinds(planned.inner);
        case 'item': {
            const { item } = planned;
            switch (item.body.kind) {
                case 'words':
                    return STRING;
                case 'alias':
                    return kinds(item.body.type);
                case 'untagged':
                    return item.body.options.reduce((every, option) => every | kinds(option), 0);
                default:
                    return OBJECT;
            }
        }
    }
}
