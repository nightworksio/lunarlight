// Which types of a model the generator opens, asked of the parts of the model, for what reads a
// value by the model rather than by the types, as a client in TypeScript does, which has no type
// when it runs.

import type { Model, Shape, Type } from '@nightworksio/lunarlight-schema';

import { Plan, toldApart } from './plan.ts';

/**
 * Which types of a model {@link Generator} opens where it is asked for open types, as the crate's
 * `Opened` finds them.
 *
 * It is asked of the parts of the model it was made of, and holds no other open, not even one that
 * is equal: a set of strings is open where one field holds it and closed where another union is
 * told apart by it.
 */
export class Opened {
    readonly #words: ReadonlySet<Type>;
    readonly #unions: ReadonlyMap<Shape, readonly string[]>;

    private constructor(words: ReadonlySet<Type>, unions: ReadonlyMap<Shape, readonly string[]>) {
        this.#words = words;
        this.#unions = unions;
    }

    /** Which types of `model` are opened, the same in every language. */
    static of(model: Model): Opened {
        const asked = { open: true, shapes: false, live: false };
        const { sources } = Plan.of(model, 'rust', '', asked);
        const words = sources.words.filter(([item]) => item.open === true).map(([, type]) => type);
        const unions = new Map<Shape, readonly string[]>();
        for (const [item, shape] of sources.unions) {
            const told = item.open === true ? toldApart(item.body) : undefined;
            if (told !== undefined) {
                unions.set(shape, told.known);
            }
        }
        return new Opened(new Set(words), unions);
    }

    /**
     * Whether `type`, a part of the model, is a closed set of strings, `null` among them or not,
     * that is opened, and so holds any string.
     */
    holdsAny(type: Type): boolean {
        return this.#words.has(type);
    }

    /**
     * What the union `shape`, a part of the model, tells its values apart by, where it is opened:
     * the values of its tag, or, where it has none, each string an option is and the name of each
     * object's one member. A value of any other is one the union does not name.
     */
    known(shape: Shape): readonly string[] | undefined {
        return this.#unions.get(shape);
    }
}
