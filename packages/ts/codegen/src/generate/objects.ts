// The names the types of a language are written by, and the objects a value of a named type is one
// of, for what writes a client beside them, as the crate finds them.

import { append } from '@nightworksio/lunarlight-shared';
import { type Model, plain } from '@nightworksio/lunarlight-schema';

import type { Language } from '../escape.ts';
import { type Item, keyed, Plan, refers } from './plan.ts';

/** How the types are planned for these: as the generator writes them where it is asked nothing. */
const ASKED = { open: false, shapes: false, live: false };

/**
 * The name `language` writes each object a value of the model's type `name` is one of by, each
 * once: a struct or a tagged union, and of a union, each of its options, which are each a type named
 * so or an object written in place that its one member names. `undefined` where a value of it may be
 * something else, or the model has no type of that name.
 *
 * A client's function takes and answers such a value, and in a language that checks a value's
 * class when it runs, as PHP does, it names each.
 */
export function objects(model: Model, language: Language, name: string): string[] | undefined {
    const plan = Plan.of(model, language, '', ASKED);
    const found: string[] = [];
    return reach(model, plan, name, new Set(), found) ? found : undefined;
}

/**
 * The name `language` writes each of the model's types by, by its name in the model, in the order
 * of those names' bytes: as it is where every language writes a type by it, and otherwise made of
 * its words, with a number after it where another type has it, as the generator writes them.
 *
 * A client's function takes and answers a value of a type by the name its language writes, and the
 * contract by the name it was given.
 */
export function names(model: Model, language: Language): ReadonlyMap<string, string> {
    const { named } = Plan.of(model, language, '', ASKED);
    return new Map([...named].map(([given, item]) => [given, item.name]));
}

/**
 * Adds to `found` each object a value of the type `name` is one of, but where `seen` holds it
 * already: a type that is one of its own options adds nothing it did not. False where a value of it
 * may be something else. The calls are as deep as the model has types.
 */
function reach(
    model: Model,
    plan: Plan,
    name: string,
    seen: Set<string>,
    found: string[],
): boolean {
    if (seen.has(name)) {
        return true;
    }
    seen.add(name);
    const shape = model.definition(name)?.shape;
    const item = plan.named.get(name);
    if (shape === undefined || item === undefined) {
        return false;
    }
    switch (shape.kind) {
        case 'struct':
        case 'tagged':
            found.push(item.name);
            return true;
        case 'untagged': {
            const keys = keyed(shape.options);
            if (
                keys === undefined ||
                shape.options.some(
                    (option, at) => keys[at] === undefined && plain(option).kind !== 'named',
                )
            ) {
                return false;
            }
            // Each option is then one item, in its order: a named type's own, or one written in
            // place.
            const items: Item[] = [];
            refers(item.body, items);
            const given = new Map([...plan.named].map(([other, each]) => [each, other]));
            return items.every((each) => {
                const other = given.get(each);
                if (other === undefined) {
                    found.push(each.name);
                    return true;
                }
                return reach(model, plan, other, seen, found);
            });
        }
        case 'alias': {
            const type = plain(shape.type);
            if (type.kind === 'named') {
                return reach(model, plan, type.name, seen, found);
            }
            // A named object marked a secret is written in place, under a name of its own.
            if (type.kind !== 'inline' || type.shape.kind === 'untagged') {
                return false;
            }
            const items: Item[] = [];
            refers(item.body, items);
            append(
                found,
                items.map((each) => each.name),
            );
            return true;
        }
    }
}
