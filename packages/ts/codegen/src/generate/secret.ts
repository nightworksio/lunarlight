// Which types of a plan hold a secret, and what a language that prints a value by its fields leaves
// out for one, as the Rust crate finds them.

import { append } from '@nightworksio/lunarlight-shared';

import { type Body, type Item, names, type Plan, type Planned, refers } from './plan.ts';

/** What is printed in a secret's place, in every language. */
export const REDACTED = '[REDACTED]';

/**
 * The types of a schema that hold a secret, where they are asked for as shapes: an array and a dict
 * print whole whatever holds them, so no file is written.
 */
export class Shown extends Error {
    readonly kind = 'shown';
    /** The name of each type that holds one, as the language writes it. */
    readonly types: readonly string[];

    constructor(types: readonly string[]) {
        const named = types.map((name) => `\`${name}\``).join(', ');
        super(`${named} would print a secret as a shape`);
        this.name = 'Shown';
        this.types = types;
    }
}

/** The name of each item of `plan` that holds a secret itself, rather than by another's name. */
export function secretive(plan: Plan): string[] {
    return plan.items
        .filter(({ body, secret }) => secret === true || secretly(body))
        .map(({ name }) => name);
}

/** Whether `body` holds a secret itself, rather than by the name of another type. */
export function secretly(body: Body): boolean {
    return parts(body).some(marked);
}

/** Whether a value of `item` holds a secret, itself or through any type it names. */
export function holds(item: Item): boolean {
    const seen = new Set([item]);
    const next = [item];
    for (let at = next.pop(); at !== undefined; at = next.pop()) {
        if (at.secret === true || secretly(at.body)) {
            return true;
        }
        const named: Item[] = [];
        refers(at.body, named);
        for (const other of named) {
            if (!seen.has(other)) {
                seen.add(other);
                next.push(other);
            }
        }
    }
    return false;
}

/** Whether a value of `planned` is a secret, or holds one, itself or through any type it names. */
export function reaches(planned: Planned): boolean {
    const named: Item[] = [];
    names(planned, named);
    return marked(planned) || named.some(holds);
}

/** Each type `body` holds. */
function parts(body: Body): readonly Planned[] {
    switch (body.kind) {
        case 'struct':
        case 'variant': {
            const { fields, rest } = body.fields;
            const own = fields.map(({ type }) => type);
            return rest.kind === 'typed' ? [...own, rest.type] : own;
        }
        case 'untagged':
            return body.options;
        case 'alias':
            return [body.type];
        default:
            return [];
    }
}

/** Whether `planned` is a secret, or holds one written in place. */
function marked(planned: Planned): boolean {
    switch (planned.kind) {
        case 'secret':
            return true;
        case 'nullable':
            return marked(planned.inner);
        case 'list':
            return marked(planned.item);
        case 'map':
            return marked(planned.value);
        case 'tuple':
            return planned.items.some(marked);
        default:
            return false;
    }
}

/**
 * Whether a field of `planned` is left out of what its class prints: where it holds a secret, or
 * names an alias or a union that does, which has no class of its own to leave it out. A class it
 * names leaves out its own.
 */
export function hides(planned: Planned): boolean {
    const seen = new Set<Item>();
    const next = [planned];
    for (let at = next.pop(); at !== undefined; at = next.pop()) {
        if (marked(at)) {
            return true;
        }
        const named: Item[] = [];
        names(at, named);
        for (const item of named) {
            if (!seen.has(item) && (item.body.kind === 'alias' || item.body.kind === 'untagged')) {
                seen.add(item);
                append(next, parts(item.body));
            }
        }
    }
    return false;
}
